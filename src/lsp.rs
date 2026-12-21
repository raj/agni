//! Serveur LSP `agnic lsp` (P2 vague 11, `docs/PLAN_P2R.md`) : JSON-RPC 2.0
//! sur stdio, branché sur le vrai frontend — `publishDiagnostics` calculé
//! par [`crate::frontend_str`], hover/définition/complétion sur le texte
//! du document. Remplace les réponses codées en dur du prototype
//! `lsp/mukhyam.ag` (qui reste comme témoin de dogfooding).
//!
//! Vague 1 : synchronisation complète des documents, hover par mot
//! (mot-clé bilingue ou déclaration du document), définition par motif
//! de déclaration, complétion mots-clés + déclarations (+ méthodes
//! après `.`). Rien d'autre ne s'écrit sur stdout que le framing LSP.

use crate::ast::{Program, Type};
use crate::diag::Span;
use crate::ty::{FloatKind, IntKind};
use crate::typechecker::{SymbolInfo, SymbolRoot};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write, stderr, stdin, stdout};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

/// Taille maximale cumulée des en-têtes d'un message LSP (64 Kio).
/// Les en-têtes usuels (`Content-Length`, `Content-Type`) tiennent sur quelques
/// dizaines d'octets ; cette borne empêche une ligne géante sans `\n` de
/// provoquer une lecture ou une allocation non bornée.
const MAX_LSP_HEADER_BYTES: usize = 64 * 1024;

/// Taille maximale du corps d'un message JSON-RPC LSP (4 Mio).
/// Abaissée depuis l'ancien plafond de 64 Mio : les documents Agni réels sont
/// très inférieurs au Mio (quelques Kio à quelques dizaines de Kio) et 4 Mio
/// laissent une large marge pour l'échappement JSON d'un `didOpen` volumineux.
/// Le corps est lu par morceaux ([`LSP_READ_CHUNK_BYTES`]) avec allocation
/// croissante, sans réserver d'emblée la taille annoncée par `Content-Length`.
const MAX_LSP_MESSAGE_BYTES: usize = 4 * 1024 * 1024;

/// Taille d'un morceau de lecture du corps d'un message LSP (8 Kio).
const LSP_READ_CHUNK_BYTES: usize = 8 * 1024;

/// Plafond de fichiers traversés lors du calcul des dépendances d'import
/// transitives d'un document (cohérent avec `compiler::collect_run_imports`).
const MAX_IMPORT_WALK_FILES: usize = 512;

/// Capacité du canal borné entre le thread lecteur de `stdin` et la boucle
/// principale (permet la coalescence des `didChange` en attente sans tampon
/// mémoire non borné).
const LSP_QUEUE_CAPACITY: usize = 32;

/// Dépendances d'import (transitives) connues pour un document ouvert.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct DocDeps {
    /// Chemins cibles (canonisés et normalisés lexicalement) atteignables par
    /// `aayaata` depuis ce document (directement ou transitivement).
    targets: HashSet<PathBuf>,
    /// `true` si l'extraction des imports n'a pas pu prouver l'exhaustivité
    /// (erreur lexicale dans le document ou un import, ou dépassement du
    /// plafond de traversée) : le document est alors recalculé par prudence.
    unknown: bool,
}

/// État du serveur : textes ouverts par URI, drapeau `shutdown`, caches
/// par document et graphe d'imports pour l'invalidation sélective.
#[derive(Default)]
pub struct LspState {
    docs: HashMap<String, String>,
    /// Dernier programme complet vérifié par document (imports compris,
    /// overlays inclus) : sert à la complétion sur du texte incomplet
    /// (`p.`, `ns::`) que `parse_only` ne peut pas analyser.
    programs: HashMap<String, Program>,
    /// Registre de sources figé juste après la vérification de chaque
    /// document : reste appairé avec [`Self::symbols`] afin que les spans
    /// inter-fichiers en cache demeurent toujours résolubles.
    doc_sources: HashMap<String, Vec<(String, String)>>,
    /// Derniers diagnostics calculés par document (conservés pour les
    /// documents indépendants non recompilés).
    diagnostics: HashMap<String, Vec<Value>>,
    /// Dépendances d'import transitives de chaque document ouvert : limite
    /// les recalculs aux documents réellement impactés.
    doc_deps: HashMap<String, DocDeps>,
    initialized: bool,
    /// Symboles du typeur par document (types inférés / racines exportés,
    /// vague P2) : remplis à chaque diagnostic calculé, consommés par
    /// hover/définition/références/rename/complétion.
    symbols: HashMap<String, Vec<SymbolInfo>>,
    shutdown: bool,
    /// Compteur de recompilations par URI (tests unitaires uniquement).
    #[cfg(test)]
    compile_counts: HashMap<String, usize>,
}

/// Résultat de la lecture d'une trame JSON-RPC sur le flux d'entrée.
#[derive(Debug, PartialEq, Eq)]
enum ReadOutcome {
    /// Fin de flux propre entre deux messages (0 octet lu avant en-tête).
    Eof,
    /// Corps UTF-8 complet prêt à être désérialisé en JSON.
    Message(String),
    /// Corps de longueur connue mais invalide (ex. UTF-8 invalide) : le flux
    /// reste synchronisé sur la trame suivante ; répondre `-32700` et continuer.
    RecoverableError(String),
    /// Erreur de cadrage irrécupérable (en-tête trop long, `Content-Length`
    /// absent/invalide/au-delà du plafond, trame tronquée, erreur d'E/S) :
    /// resynchronisation impossible ; émettre `-32700` si possible, écrire
    /// sur stderr et terminer avec un code non nul.
    Fatal(String),
}

/// Source de trames JSON-RPC pour [`serve_loop`] (canal asynchrone permettant
/// la coalescence des `didChange`, ou lecture synchrone en repli).
trait FrameSource {
    fn recv(&mut self) -> ReadOutcome;
    fn try_recv(&mut self) -> Option<ReadOutcome>;
}

impl FrameSource for Receiver<ReadOutcome> {
    fn recv(&mut self) -> ReadOutcome {
        Receiver::recv(self).unwrap_or(ReadOutcome::Eof)
    }

    fn try_recv(&mut self) -> Option<ReadOutcome> {
        Receiver::try_recv(self).ok()
    }
}

struct SyncFrameSource<R>(R);

impl<R: BufRead> FrameSource for SyncFrameSource<R> {
    fn recv(&mut self) -> ReadOutcome {
        read_message(&mut self.0)
    }

    fn try_recv(&mut self) -> Option<ReadOutcome> {
        None
    }
}

/// Message pré-lu lors de la coalescence des `didChange`, à traiter au tour suivant.
enum PendingInput {
    Outcome(ReadOutcome),
    Parsed(Value),
}

fn parse_error_response(message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": null,
        "error": {"code": -32700, "message": message}
    })
}

fn invalid_request_response(id: Value, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": -32600, "message": message}
    })
}

fn is_valid_jsonrpc_id(v: &Value) -> bool {
    matches!(v, Value::Null | Value::Number(_) | Value::String(_))
}

fn is_valid_jsonrpc_version(msg: &Value) -> bool {
    msg.get("jsonrpc").is_none_or(|v| v.as_str() == Some("2.0"))
}

fn is_valid_exit_message(msg: &Value) -> bool {
    msg.is_object()
        && is_valid_jsonrpc_version(msg)
        && msg.get("id").is_none_or(is_valid_jsonrpc_id)
        && msg.get("method").and_then(Value::as_str) == Some("exit")
}

fn is_did_change_notification(msg: &Value) -> bool {
    msg.is_object()
        && is_valid_jsonrpc_version(msg)
        && msg.get("id").is_none()
        && msg.get("method").and_then(Value::as_str) == Some("textDocument/didChange")
}

/// Boucle principale : lit les messages framés jusqu'à `exit` ou EOF.
/// Renvoie le code de sortie (0 si `shutdown` a précédé `exit`/EOF).
pub fn serve() -> i32 {
    let mut output = stdout().lock();
    let mut err = stderr().lock();
    // Un thread lecteur dédié alimente un canal borné afin de pouvoir
    // coalescer les `didChange` déjà arrivés sur `stdin` pendant une
    // compilation, sans jamais bloquer la lecture ni dépasser le plafond.
    let (tx, rx) = mpsc::sync_channel::<ReadOutcome>(LSP_QUEUE_CAPACITY);
    let spawned = std::thread::Builder::new()
        .name("agnic-lsp-reader".to_string())
        .spawn(move || {
            let stdin = stdin();
            let mut input = BufReader::new(stdin.lock());
            loop {
                let outcome = read_message(&mut input);
                let stop = matches!(outcome, ReadOutcome::Eof | ReadOutcome::Fatal(_));
                if tx.send(outcome).is_err() || stop {
                    break;
                }
            }
        });
    if spawned.is_ok() {
        serve_loop(rx, &mut output, &mut err)
    } else {
        // Repli synchrone si l'OS refuse la création du thread lecteur.
        let stdin = stdin();
        let input = BufReader::new(stdin.lock());
        serve_loop(SyncFrameSource(input), &mut output, &mut err)
    }
}

/// Cœur de la boucle LSP, injectable sur n'importe quelle source de trames
/// et flux de sortie/erreur (testable déterministiquement).
fn serve_loop<S: FrameSource, W: Write, E: Write>(
    mut source: S,
    output: &mut W,
    err: &mut E,
) -> i32 {
    let mut state = LspState::default();
    let mut pending: Option<PendingInput> = None;

    loop {
        let next_input = match pending.take() {
            Some(PendingInput::Parsed(v)) => Ok(v),
            Some(PendingInput::Outcome(o)) => Err(o),
            None => Err(source.recv()),
        };
        let msg: Value = match next_input {
            Ok(v) => v,
            Err(outcome) => {
                let raw = match outcome {
                    ReadOutcome::Eof => {
                        if state.shutdown {
                            return 0;
                        }
                        let _ = writeln!(err, "agnic lsp : fin d'entrée avant shutdown");
                        return 1;
                    }
                    ReadOutcome::RecoverableError(reason) => {
                        if let Err(e) = write_message(output, &parse_error_response(&reason)) {
                            let _ = writeln!(err, "agnic lsp : erreur d'écriture sur stdout : {e}");
                            return 1;
                        }
                        continue;
                    }
                    ReadOutcome::Fatal(reason) => {
                        // Resynchronisation impossible : tenter d'émettre `-32700`
                        // avant de sortir avec un message explicite sur stderr.
                        let _ = write_message(output, &parse_error_response(&reason));
                        let _ = writeln!(err, "agnic lsp : erreur fatale de cadrage : {reason}");
                        return 1;
                    }
                    ReadOutcome::Message(raw) => raw,
                };
                match serde_json::from_str(&raw) {
                    Ok(v) => v,
                    Err(_) => {
                        if let Err(e) =
                            write_message(output, &parse_error_response("JSON invalide"))
                        {
                            let _ = writeln!(err, "agnic lsp : erreur d'écriture sur stdout : {e}");
                            return 1;
                        }
                        continue;
                    }
                }
            }
        };

        if is_valid_exit_message(&msg) {
            if state.shutdown {
                return 0;
            }
            let _ = writeln!(err, "agnic lsp : notification exit reçue avant shutdown");
            return 1;
        }

        // Coalescence des `didChange` consécutifs déjà en attente : applique
        // toutes les éditions puis ne recompile qu'une seule fois l'ensemble
        // des documents réellement impactés. Avant `initialize`, les
        // notifications sont ignorées (spécification LSP) : ne pas les
        // appliquer ici, `handle` les rejettera sans effet.
        if state.initialized && !state.shutdown && is_did_change_notification(&msg) {
            let mut dirty: Vec<String> = Vec::new();
            if let Some(uri) = state.apply_did_change(msg.get("params")) {
                dirty.push(uri);
            }
            while let Some(next) = source.try_recv() {
                match next {
                    ReadOutcome::Message(next_raw) => {
                        match serde_json::from_str::<Value>(&next_raw) {
                            Ok(next_msg) if is_did_change_notification(&next_msg) => {
                                if let Some(uri) = state.apply_did_change(next_msg.get("params"))
                                    && !dirty.contains(&uri)
                                {
                                    dirty.push(uri);
                                }
                            }
                            Ok(next_msg) => {
                                pending = Some(PendingInput::Parsed(next_msg));
                                break;
                            }
                            Err(_) => {
                                pending =
                                    Some(PendingInput::Outcome(ReadOutcome::Message(next_raw)));
                                break;
                            }
                        }
                    }
                    other => {
                        pending = Some(PendingInput::Outcome(other));
                        break;
                    }
                }
            }
            for response in state.refresh_diagnostics_for(&dirty) {
                if let Err(e) = write_message(output, &response) {
                    let _ = writeln!(err, "agnic lsp : erreur d'écriture sur stdout : {e}");
                    return 1;
                }
            }
            continue;
        }

        for response in state.handle(&msg) {
            if let Err(e) = write_message(output, &response) {
                let _ = writeln!(err, "agnic lsp : erreur d'écriture sur stdout : {e}");
                return 1;
            }
        }
    }
}

/// Lit au plus `max_bytes` octets jusqu'au prochain `\n` inclus.
/// Empêche toute allocation non bornée sur une ligne d'en-tête malformée.
fn read_line_bounded<R: BufRead>(
    input: &mut R,
    buf: &mut Vec<u8>,
    max_bytes: usize,
) -> std::io::Result<usize> {
    input.by_ref().take(max_bytes as u64).read_until(b'\n', buf)
}

/// Lit un message framé (`Content-Length`) avec en-tête borné et lecture du
/// corps par morceaux. Distingue EOF propre, erreur récupérable (longueur
/// connue, corps non UTF-8) et erreur fatale (resynchronisation impossible).
fn read_message<R: BufRead>(input: &mut R) -> ReadOutcome {
    let mut len: Option<usize> = None;
    let mut header_bytes = 0usize;
    let mut line_buf: Vec<u8> = Vec::new();
    loop {
        line_buf.clear();
        let remaining = MAX_LSP_HEADER_BYTES.saturating_sub(header_bytes);
        let n = match read_line_bounded(input, &mut line_buf, remaining.saturating_add(1)) {
            Ok(n) => n,
            Err(e) => {
                return ReadOutcome::Fatal(format!(
                    "erreur d'entrée lors de la lecture des en-têtes LSP : {e}"
                ));
            }
        };
        if n == 0 {
            if header_bytes == 0 {
                return ReadOutcome::Eof;
            }
            return ReadOutcome::Fatal(
                "en-tête LSP tronqué (fin de flux avant la ligne vide)".to_string(),
            );
        }
        header_bytes += n;
        if header_bytes > MAX_LSP_HEADER_BYTES {
            return ReadOutcome::Fatal(format!(
                "en-tête LSP dépassant la limite de {MAX_LSP_HEADER_BYTES} octets"
            ));
        }
        if line_buf.last() != Some(&b'\n') {
            return ReadOutcome::Fatal(
                "en-tête LSP tronqué (fin de flux avant fin de ligne)".to_string(),
            );
        }
        let Ok(line) = std::str::from_utf8(&line_buf) else {
            return ReadOutcome::Fatal("en-tête LSP non UTF-8".to_string());
        };
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        let Some((name, value)) = trimmed.split_once(':') else {
            return ReadOutcome::Fatal(format!(
                "ligne d'en-tête LSP invalide (':' absent) : '{trimmed}'"
            ));
        };
        if name.trim().eq_ignore_ascii_case("Content-Length") {
            let val = value.trim();
            if val.is_empty() || !val.bytes().all(|b| b.is_ascii_digit()) {
                return ReadOutcome::Fatal(format!("en-tête Content-Length invalide : '{val}'"));
            }
            let Ok(parsed) = val.parse::<usize>() else {
                return ReadOutcome::Fatal(format!("en-tête Content-Length hors plage : '{val}'"));
            };
            if len.is_some() {
                return ReadOutcome::Fatal("en-tête Content-Length dupliqué".to_string());
            }
            if parsed > MAX_LSP_MESSAGE_BYTES {
                return ReadOutcome::Fatal(format!(
                    "corps LSP trop volumineux : {parsed} octets (maximum {MAX_LSP_MESSAGE_BYTES})"
                ));
            }
            len = Some(parsed);
        }
    }
    let Some(len) = len else {
        return ReadOutcome::Fatal("en-tête Content-Length absent".to_string());
    };
    // Lecture par morceaux sans allouer d'emblée `vec![0u8; len]` : un
    // `Content-Length` surestimé suivi d'un EOF n'alloue que les octets reçus.
    let mut buf = Vec::with_capacity(len.min(LSP_READ_CHUNK_BYTES));
    let mut chunk = [0u8; LSP_READ_CHUNK_BYTES];
    while buf.len() < len {
        let want = (len - buf.len()).min(chunk.len());
        match input.read(&mut chunk[..want]) {
            Ok(0) => {
                return ReadOutcome::Fatal(format!(
                    "corps LSP tronqué : {}/{len} octets reçus avant EOF",
                    buf.len()
                ));
            }
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                return ReadOutcome::Fatal(format!(
                    "erreur d'entrée lors de la lecture du corps LSP : {e}"
                ));
            }
        }
    }
    match String::from_utf8(buf) {
        Ok(s) => ReadOutcome::Message(s),
        Err(_) => ReadOutcome::RecoverableError("corps du message LSP non UTF-8".to_string()),
    }
}

/// Écrit un message framé sur la sortie.
fn write_message<W: Write>(output: &mut W, msg: &Value) -> std::io::Result<()> {
    let body = msg.to_string();
    write!(output, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    output.flush()
}

impl LspState {
    /// Traite un message JSON-RPC et rend les réponses/notifications à émettre.
    pub fn handle(&mut self, msg: &Value) -> Vec<Value> {
        if !msg.is_object() {
            return vec![invalid_request_response(
                Value::Null,
                "requête JSON-RPC invalide : objet JSON attendu",
            )];
        }
        let id = match msg.get("id") {
            None => None,
            Some(v) if is_valid_jsonrpc_id(v) => Some(v.clone()),
            Some(_) => {
                return vec![invalid_request_response(
                    Value::Null,
                    "requête JSON-RPC invalide : 'id' doit être une chaîne, un nombre ou null",
                )];
            }
        };
        if !is_valid_jsonrpc_version(msg) {
            return vec![invalid_request_response(
                id.unwrap_or(Value::Null),
                "version JSON-RPC invalide : \"2.0\" attendu",
            )];
        }
        let Some(method) = msg.get("method").and_then(Value::as_str) else {
            // Réponse envoyée par le client (sans `method`, avec `result` ou
            // `error`) : ignorée ; sinon requête JSON-RPC invalide (-32600).
            if id.is_some() && (msg.get("result").is_some() || msg.get("error").is_some()) {
                return Vec::new();
            }
            return vec![invalid_request_response(
                id.unwrap_or(Value::Null),
                "requête JSON-RPC invalide : champ 'method' chaîne attendu",
            )];
        };
        let params = msg.get("params");
        let respond = |result: Value| -> Vec<Value> {
            match &id {
                Some(id) => vec![json!({"jsonrpc": "2.0", "id": id, "result": result})],
                None => Vec::new(),
            }
        };
        if self.shutdown && id.is_some() {
            return vec![invalid_request_response(
                id.unwrap_or(Value::Null),
                "requête après shutdown",
            )];
        }
        if !self.initialized && method != "initialize" && method != "exit" {
            // Avant `initialize`, la spécification LSP exige que le serveur
            // rejette toute autre activité : les requêtes reçoivent
            // -32002 (ServerNotInitialized), les notifications sont ignorées
            // sans effet (et sans publication de diagnostics). `exit` reste
            // géré par la boucle de service.
            if id.is_some() {
                return vec![
                    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32002, "message": "serveur non initialisé"}}),
                ];
            }
            return Vec::new();
        }
        match method {
            "initialize" => {
                // Un second `initialize` est une requête invalide : la
                // session est déjà établie (-32600, l'état est préservé).
                // JSON-RPC interdit de répondre à une NOTIFICATION (sans
                // `id`) : un second initialize sans id est simplement ignoré.
                if self.initialized {
                    return match id {
                        Some(id) => vec![invalid_request_response(
                            id,
                            "requête invalide : le serveur est déjà initialisé",
                        )],
                        None => Vec::new(),
                    };
                }
                self.initialized = true;
                respond(json!({
                    "capabilities": {
                        "textDocumentSync": 2,
                        "completionProvider": {"triggerCharacters": [".", ":"]},
                        "hoverProvider": true,
                        "definitionProvider": true,
                        "referencesProvider": true,
                        "renameProvider": true
                    }
                }))
            }
            "shutdown" => {
                self.shutdown = true;
                respond(Value::Null)
            }
            "textDocument/didOpen" => {
                if let Some((uri, text)) = doc_opened(params) {
                    self.docs.insert(uri.clone(), text);
                    // Recalcule uniquement ce document et les documents ouverts
                    // qui l'importent (transitivement).
                    return self.refresh_diagnostics_for(&[uri]);
                }
                Vec::new()
            }
            "textDocument/didChange" => {
                if let Some(uri) = self.apply_did_change(params) {
                    // Rafraîchit ce document et ses importeurs transitifs.
                    self.refresh_diagnostics_for(&[uri])
                } else {
                    Vec::new()
                }
            }
            "textDocument/didClose" => {
                let uri = params
                    .and_then(|p| p.get("textDocument"))
                    .and_then(|t| t.get("uri"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                match uri {
                    Some(uri) => {
                        let closed_keys = uri_path_keys(&uri);
                        let was_open = self.docs.remove(&uri).is_some();
                        self.symbols.remove(&uri);
                        self.programs.remove(&uri);
                        self.doc_sources.remove(&uri);
                        self.doc_deps.remove(&uri);
                        self.diagnostics.remove(&uri);
                        let mut out = vec![publish_diagnostics_notification(&uri, Vec::new())];
                        if was_open {
                            // Seuls les importeurs ouverts de ce fichier relisent le disque.
                            out.extend(self.refresh_affected(&[], &closed_keys));
                        }
                        out
                    }
                    None => Vec::new(),
                }
            }
            "textDocument/hover" => {
                let result = self.hover(params);
                respond(result)
            }
            "textDocument/definition" => {
                let result = self.definition(params);
                respond(result)
            }
            "textDocument/references" => {
                let result = self.references(params);
                respond(result)
            }
            "textDocument/rename" => {
                let result = self.rename(params);
                respond(result)
            }
            "textDocument/completion" => {
                let result = self.completion(params);
                respond(result)
            }
            _ => match &id {
                Some(id) => vec![json!({
                    "jsonrpc": "2.0", "id": id,
                    "error": {"code": -32601,
                              "message": format!("méthode non supportée : {method}")}
                })],
                None => Vec::new(),
            },
        }
    }

    /// Applique les `contentChanges` d'un `didChange` au buffer en mémoire
    /// sans déclencher immédiatement la recompilation (partagé entre
    /// [`Self::handle`] et la coalescence dans [`serve_loop`]).
    fn apply_did_change(&mut self, params: Option<&Value>) -> Option<String> {
        let uri = params
            .and_then(|p| p.get("textDocument"))
            .and_then(|t| t.get("uri"))
            .and_then(Value::as_str)
            .map(str::to_string)?;
        // Changements appliqués séquentiellement (les positions de chaque
        // changement visent le texte produit par le précédent) ; sans `range`,
        // remplacement complet.
        let mut text = self.docs.get(&uri).cloned().unwrap_or_default();
        let mut known = self.docs.contains_key(&uri);
        if let Some(changes) = params
            .and_then(|p| p.get("contentChanges"))
            .and_then(Value::as_array)
        {
            for change in changes {
                if !known && change.get("range").is_some_and(|r| !r.is_null()) {
                    continue;
                }
                text = apply_change(&text, change);
                known = true;
            }
        }
        if known {
            self.docs.insert(uri.clone(), text);
            Some(uri)
        } else {
            None
        }
    }

    fn doc_at(&self, params: Option<&Value>) -> Option<(String, String, usize)> {
        // (uri, texte, offset curseur) d'une demande portant une position.
        let td = params?.get("textDocument")?;
        let uri = td.get("uri")?.as_str()?.to_string();
        let text = self.docs.get(&uri)?.clone();
        let pos = params?.get("position")?;
        let line = usize::try_from(pos.get("line")?.as_u64()?).unwrap_or(usize::MAX);
        let character = usize::try_from(pos.get("character")?.as_u64()?).unwrap_or(usize::MAX);
        let offset = offset_at(&text, line, character);
        Some((uri, text, offset))
    }

    /// Buffers ouverts présentés au parseur comme fichiers importés
    /// (LSP multi-documents : un import édité non enregistré prime sur le disque).
    fn virtual_files(&self) -> HashMap<PathBuf, String> {
        let mut map = HashMap::new();
        for (uri, text) in &self.docs {
            let (rest, _) = uri_path(uri);
            let path = PathBuf::from(&rest);
            map.insert(canonical_or_raw(&path), text.clone());
        }
        map
    }

    /// Overlays restreints aux seuls documents ouverts atteignables par `deps`
    /// (évite de cloner tous les buffers indépendants lors d'une compilation).
    fn overlays_for(&self, deps: &DocDeps) -> HashMap<PathBuf, String> {
        if deps.unknown {
            return self.virtual_files();
        }
        if deps.targets.is_empty() {
            return HashMap::new();
        }
        let mut map = HashMap::new();
        for (uri, text) in &self.docs {
            let (rest, _) = uri_path(uri);
            let path = PathBuf::from(&rest);
            let canon = canonical_or_raw(&path);
            let clean = lexical_clean(&path);
            if deps.targets.contains(&canon) || deps.targets.contains(&clean) {
                map.insert(canon, text.clone());
            }
        }
        map
    }

    /// Calcule les dépendances d'import transitives d'un document ouvert en
    /// traversant les buffers ouverts (prioritaires) et les fichiers sur disque.
    fn compute_doc_deps(&self, uri: &str) -> DocDeps {
        let Some(root_text) = self.docs.get(uri) else {
            return DocDeps::default();
        };
        let mut open_by_key: HashMap<PathBuf, (&str, Option<PathBuf>)> =
            HashMap::with_capacity(self.docs.len() * 2);
        for (doc_uri, text) in &self.docs {
            let (rest, base) = uri_path(doc_uri);
            let path = PathBuf::from(&rest);
            let canon = canonical_or_raw(&path);
            let clean = lexical_clean(&path);
            open_by_key.insert(canon, (text.as_str(), base.clone()));
            open_by_key.entry(clean).or_insert((text.as_str(), base));
        }

        let (_, root_base) = uri_path(uri);
        let mut deps = DocDeps::default();
        let mut visited: HashSet<PathBuf> = uri_path_keys(uri);
        let mut visited_files = 0usize;
        let Some(mut stack) = extract_direct_imports(root_text, root_base.as_deref()) else {
            deps.unknown = true;
            return deps;
        };

        while let Some(cand) = stack.pop() {
            insert_path_keys(&mut deps.targets, &cand);
            let canon = canonical_or_raw(&cand);
            let clean = lexical_clean(&cand);
            if visited.contains(&canon) || visited.contains(&clean) {
                continue;
            }
            visited_files += 1;
            if visited_files > MAX_IMPORT_WALK_FILES {
                deps.unknown = true;
                break;
            }
            visited.insert(canon.clone());
            visited.insert(clean.clone());

            let next_imports = if let Some((open_src, open_base)) =
                open_by_key.get(&canon).or_else(|| open_by_key.get(&clean))
            {
                extract_direct_imports(open_src, open_base.as_deref())
            } else if let Ok(disk_src) = std::fs::read_to_string(&cand) {
                let disk_base = cand.parent();
                extract_direct_imports(&disk_src, disk_base)
            } else {
                // Fichier absent (pas encore ouvert ni écrit sur disque) : sa
                // cible reste dans `deps.targets` pour déclencher un recalcul
                // dès son ouverture.
                continue;
            };
            match next_imports {
                Some(sub) => stack.extend(sub),
                None => deps.unknown = true,
            }
        }
        deps
    }

    /// Recalcule uniquement les documents de `direct_dirty` et les documents
    /// ouverts qui les importent (transitivement). Les diagnostics, symboles
    /// et programmes des documents indépendants sont conservés tels quels.
    fn refresh_diagnostics_for(&mut self, direct_dirty: &[String]) -> Vec<Value> {
        if direct_dirty.is_empty() {
            return Vec::new();
        }
        let mut changed_keys: HashSet<PathBuf> = HashSet::new();
        for uri in direct_dirty {
            changed_keys.extend(uri_path_keys(uri));
        }
        self.refresh_affected(direct_dirty, &changed_keys)
    }

    fn refresh_affected(
        &mut self,
        direct_dirty: &[String],
        changed_keys: &HashSet<PathBuf>,
    ) -> Vec<Value> {
        let direct_set: HashSet<&str> = direct_dirty.iter().map(String::as_str).collect();

        // 1. Documents impactés : documents directement modifiés encore ouverts,
        //    puis importeurs transitifs (triés pour un ordre déterministe).
        let mut affected: Vec<String> = Vec::new();
        for uri in direct_dirty {
            if self.docs.contains_key(uri) && !affected.contains(uri) {
                affected.push(uri.clone());
            }
        }
        let mut importers: Vec<String> = self
            .docs
            .keys()
            .filter(|uri| !direct_set.contains(uri.as_str()))
            .filter(|uri| match self.doc_deps.get(uri.as_str()) {
                None => true,
                Some(deps) => deps.unknown || deps.targets.iter().any(|k| changed_keys.contains(k)),
            })
            .cloned()
            .collect();
        importers.sort();
        affected.extend(importers);

        // 2. Mise à jour du graphe d'imports des documents impactés avant les
        //    compilations (`extract_direct_imports` appelle `diag::reset()`).
        let mut deps_changed: HashMap<String, bool> = HashMap::with_capacity(affected.len());
        for uri in &affected {
            let new_deps = self.compute_doc_deps(uri);
            let changed = self.doc_deps.get(uri).is_none_or(|old| old != &new_deps);
            deps_changed.insert(uri.clone(), changed);
            self.doc_deps.insert(uri.clone(), new_deps);
        }

        // 3. Compilation sélective des seuls documents impactés.
        let mut out = Vec::with_capacity(affected.len());
        for uri in affected {
            let Some(text) = self.docs.get(&uri).cloned() else {
                continue;
            };
            let (overlays, dep_in_changed) = match self.doc_deps.get(&uri) {
                Some(deps) => (
                    self.overlays_for(deps),
                    deps.unknown || deps.targets.iter().any(|k| changed_keys.contains(k)),
                ),
                None => (self.virtual_files(), true),
            };
            #[cfg(test)]
            {
                *self.compile_counts.entry(uri.clone()).or_insert(0) += 1;
            }
            let (diags, syms, program) = diagnostics_with_symbols(&uri, &text, overlays);
            let snapshot = crate::diag::sources_snapshot();
            self.diagnostics.insert(uri.clone(), diags.clone());

            let is_direct = direct_set.contains(uri.as_str());
            let imports_changed = deps_changed.get(&uri).copied().unwrap_or(true);
            if let Some(program) = program {
                // Compilation réussie : remplacer systématiquement programme,
                // symboles (même vides) et registre de sources.
                self.programs.insert(uri.clone(), program);
                self.symbols.insert(uri.clone(), syms);
                self.doc_sources.insert(uri.clone(), snapshot);
            } else if !is_direct
                || imports_changed
                || dep_in_changed
                || !self.symbols.contains_key(&uri)
            {
                // Échec provoqué par une dépendance modifiée/fermée, par un
                // changement d'imports, ou première compilation en erreur :
                // purger le cache afin d'éviter des spans inter-fichiers
                // périmés ou non résolubles.
                self.programs.remove(&uri);
                self.symbols.insert(uri.clone(), Vec::new());
                self.doc_sources.insert(uri.clone(), snapshot);
            } else {
                // Échec temporaire en cours de saisie sur le document lui-même
                // à imports inchangés (ex. `p.`, `ns::`) : conserver ensemble
                // le trio cohérent (programs, symbols, doc_sources) pour la
                // complétion sans écraser `doc_sources`.
            }
            out.push(publish_diagnostics_notification(&uri, diags));
        }
        out
    }

    fn symbols_for(&mut self, uri: &str, text: &str) -> Vec<SymbolInfo> {
        if let Some(syms) = self.symbols.get(uri) {
            return syms.clone();
        }
        let (diags, syms, program) = diagnostics_with_symbols(uri, text, self.virtual_files());
        self.doc_sources
            .insert(uri.to_string(), crate::diag::sources_snapshot());
        self.diagnostics.insert(uri.to_string(), diags);
        if let Some(program) = program {
            self.programs.insert(uri.to_string(), program);
        }
        self.symbols.insert(uri.to_string(), syms.clone());
        syms
    }

    fn hover(&mut self, params: Option<&Value>) -> Value {
        let Some((uri, text, offset)) = self.doc_at(params) else {
            return Value::Null;
        };
        let Some(word) = word_at(&text, offset) else {
            return Value::Null;
        };
        let symbols = self.symbols_for(&uri, &text);
        let typed = symbol_at(&symbols, &text, offset).filter(|s| s.name == word);
        let md = if let Some(doc) = keyword_doc(word) {
            format!("### **{word}**\n\n{doc}")
        } else if let Some(sym) = typed {
            let mut md = format!("variable `{}` : {}", sym.name, short_ty(&sym.ty));
            match &sym.root {
                Some(SymbolRoot::Var(v)) => md.push_str(&format!(", racine `{v}`")),
                Some(SymbolRoot::Idam) => {
                    md.push_str(", racine इदम् (objet de l'appelant)");
                }
                None => {}
            }
            md
        } else if let Some(program) = parse_only(&text)
            && let Some(sig) = declaration_signature(&program, word)
        {
            format!("```agni\n{sig}\n```")
        } else if let Some(var_md) = variable_hover(&text, word) {
            var_md
        } else {
            return Value::Null;
        };
        json!({"contents": {"kind": "markdown", "value": md}})
    }

    fn definition(&mut self, params: Option<&Value>) -> Value {
        let Some((uri, text, offset)) = self.doc_at(params) else {
            return Value::Null;
        };
        let Some(word) = word_at(&text, offset) else {
            return Value::Null;
        };
        let symbols = self.symbols_for(&uri, &text);
        if let Some(sym) =
            symbol_at(&symbols, &text, offset).filter(|s| s.name == word && s.decl_span.file != 0)
            && let Some((u, t, start, end)) = span_name_range_any(
                sym.decl_span,
                &sym.name,
                &text,
                &uri,
                self.doc_sources.get(&uri).map(|v| v.as_slice()),
            )
        {
            return loc_json(&u, &t, start, end);
        }
        let typed_decl = symbol_at(&symbols, &text, offset).and_then(|sym| {
            (sym.decl_span != Span::NONE)
                .then(|| name_range(&text, sym.decl_span, &sym.name))
                .flatten()
        });
        let Some((start, end)) = typed_decl.or_else(|| find_declaration(&text, word)) else {
            return Value::Null;
        };
        loc_json(&uri, &text, start, end)
    }

    fn references(&mut self, params: Option<&Value>) -> Value {
        let Some((uri, text, offset)) = self.doc_at(params) else {
            return Value::Null;
        };
        let Some(word) = word_at(&text, offset) else {
            return Value::Null;
        };
        let include_decl = params
            .and_then(|p| p.get("context"))
            .and_then(|c| c.get("includeDeclaration"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let symbols = self.symbols_for(&uri, &text);
        if let Some(sym) = symbol_at(&symbols, &text, offset)
            .filter(|s| s.name == word && s.decl_span != Span::NONE)
        {
            let decl_id = span_name_range_any(
                sym.decl_span,
                &sym.name,
                &text,
                &uri,
                self.doc_sources.get(&uri).map(|v| v.as_slice()),
            )
            .map(|(u, _, start, end)| (u, start, end));
            let mut seen: std::collections::HashSet<(String, usize, usize)> =
                std::collections::HashSet::new();
            let mut locations = Vec::new();
            for s in symbols.iter().filter(|s| {
                s.name == sym.name && s.scope == sym.scope && s.decl_span == sym.decl_span
            }) {
                for raw in [s.span, s.decl_span] {
                    if let Some((u, t, start, end)) = span_name_range_any(
                        raw,
                        &s.name,
                        &text,
                        &uri,
                        self.doc_sources.get(&uri).map(|v| v.as_slice()),
                    ) && seen.insert((u.clone(), start, end))
                    {
                        if !include_decl && decl_id.as_ref() == Some(&(u.clone(), start, end)) {
                            continue;
                        }
                        locations.push(loc_json(&u, &t, start, end));
                    }
                }
            }
            return Value::Array(locations);
        }
        let decl = find_declaration(&text, word);
        let mut locations = Vec::new();
        for (start, end) in word_occurrences(&text, word) {
            if !include_decl && decl == Some((start, end)) {
                continue;
            }
            let (sl, sc) = byte_to_pos(&text, start);
            let (el, ec) = byte_to_pos(&text, end);
            locations.push(json!({
                "uri": uri,
                "range": {
                    "start": {"line": sl, "character": sc},
                    "end": {"line": el, "character": ec}
                }
            }));
        }
        Value::Array(locations)
    }

    /// Renommage exact (refactoring) : ne renomme que les occurrences du
    /// groupe du typeur (même déclaration, même portée) : locales et
    /// paramètres, déclaration comprise. Refusé (null) pour les déclarations
    /// sans span source exploitable (liaisons de motif `परीक्ष`, `इदम्`,
    /// poignée de tâche…) et pour celles déclarées dans un autre fichier
    /// (globales importées), plutôt que de renommer textuellement au risque
    /// de toucher une homonyme.
    fn rename(&mut self, params: Option<&Value>) -> Value {
        let Some((uri, text, offset)) = self.doc_at(params) else {
            return Value::Null;
        };
        let Some(word) = word_at(&text, offset) else {
            return Value::Null;
        };
        let Some(new_name) = params
            .and_then(|p| p.get("newName"))
            .and_then(Value::as_str)
            .filter(|n| {
                let mut chars = n.chars();
                matches!(chars.next(), Some(c) if is_word_char(c) && !c.is_numeric())
                    && chars.all(is_word_char)
                    && matches!(
                        crate::lexer::Lexer::new(n).tokenize(),
                        Ok(toks) if toks.len() == 2
                            && matches!(toks[0].kind, crate::token::TokenKind::Ident(_))
                    )
            })
        else {
            return Value::Null;
        };
        let symbols = self.symbols_for(&uri, &text);
        let Some(sym) = symbol_at(&symbols, &text, offset)
            .filter(|s| s.name == word && s.decl_span != Span::NONE && s.decl_span.file == 0)
        else {
            return Value::Null;
        };
        let edits: Vec<Value> = symbol_locations(&symbols, &text, sym)
            .into_iter()
            .map(|(start, end)| {
                let (sl, sc) = byte_to_pos(&text, start);
                let (el, ec) = byte_to_pos(&text, end);
                json!({
                    "range": {
                        "start": {"line": sl, "character": sc},
                        "end": {"line": el, "character": ec}
                    },
                    "newText": new_name
                })
            })
            .collect();
        json!({"changes": {uri: edits}})
    }

    fn completion(&mut self, params: Option<&Value>) -> Value {
        let Some((uri, text, offset)) = self.doc_at(params) else {
            return json!([]);
        };
        let before = &text[..offset.min(text.len())];
        let mut items: Vec<Value> = Vec::new();
        let symbols = self.symbols_for(&uri, &text);
        // Programme de référence pour les déclarations : dernier vérifié,
        // sinon parse tolérant du préfixe (texte en cours de frappe).
        let fallback_program = if self.programs.contains_key(&uri) {
            None
        } else {
            parse_truncated(&text, offset)
        };
        let program_ref = self.programs.get(&uri).or(fallback_program.as_ref());
        if before.trim_end().ends_with('.') {
            // Receveur typé par une structure du document : champs et
            // méthodes de la structure priment sur le repli tableau.
            let receiver = prev_token(
                before.trim_end().trim_end_matches('.'),
                before.trim_end().trim_end_matches('.').len(),
            );
            // Type inféré du receveur (symboles du typeur), repli texte.
            let typed_name = symbols
                .iter()
                .filter(|s| s.name == receiver)
                .filter_map(|s| {
                    let end = [s.span, s.decl_span]
                        .into_iter()
                        .filter_map(|raw| name_range(&text, raw, &s.name))
                        .map(|(_, e)| e)
                        .max()?;
                    (end <= offset).then_some((end, s))
                })
                .max_by_key(|(end, _)| *end)
                .and_then(|(_, s)| match &s.ty {
                    Type::Custom(name) => {
                        Some(name.rsplit("::").next().unwrap_or(name).to_string())
                    }
                    Type::Ref { pointee, .. } => match &**pointee {
                        Type::Custom(name) => {
                            Some(name.rsplit("::").next().unwrap_or(name).to_string())
                        }
                        _ => None,
                    },
                    _ => None,
                });
            // Programme mémorisé de la dernière vérification complète
            // (imports et overlays compris) : le texte courant `p.` est
            // incomplet et ne se parse pas seul.
            if let Some(program) = program_ref
                && let Some(fields) =
                    struct_member_completions(&text, &receiver, program, typed_name)
            {
                return Value::Array(fields);
            }
            for (label, detail) in ARRAY_METHODS {
                items.push(json!({"label": label, "kind": 2, "detail": detail}));
            }
            return Value::Array(items);
        }
        // Complétion qualifiée `ns::` : symboles des modules importés (P3),
        // filtrés par le préfixe déjà tapé ; l'étiquette est le nom nu (le
        // curseur est déjà derrière `ns::`).
        if before.trim_end().ends_with("::") {
            let trimmed = before.trim_end();
            let typed_ns = prev_token(before, trimmed.len() - 2);
            if let Some(program) = program_ref {
                let in_ns = |ns: &String| typed_ns.is_empty() || ns == &typed_ns;
                for f in &program.functions {
                    if let Some(ns) = &f.namespace
                        && in_ns(ns)
                    {
                        let sig = declaration_signature(program, &f.name).unwrap_or_default();
                        items.push(json!({"label": f.name, "kind": 3, "detail": sig}));
                    }
                }
                for st in &program.structs {
                    if let Some(ns) = &st.namespace
                        && in_ns(ns)
                    {
                        items.push(json!({"label": st.name, "kind": 7, "detail": format!("rupam {}", st.name)}));
                    }
                }
                for e in &program.enums {
                    if let Some(ns) = &e.namespace
                        && in_ns(ns)
                    {
                        items.push(json!({"label": e.name, "kind": 7, "detail": format!("jati {}", e.name)}));
                    }
                }
                for c in &program.consts {
                    if let Some(ns) = &c.namespace
                        && in_ns(ns)
                    {
                        items.push(json!({"label": c.name, "kind": 21, "detail": "const"}));
                    }
                }
            }
            return Value::Array(items);
        }
        for (label, detail) in KEYWORDS {
            items.push(json!({"label": label, "kind": 14, "detail": detail}));
        }
        if let Some(program) = program_ref {
            for f in &program.functions {
                let sig = declaration_signature(program, &f.name).unwrap_or_default();
                items.push(json!({"label": f.name, "kind": 3, "detail": sig}));
            }
            for s in &program.structs {
                items.push(json!({"label": s.name, "kind": 7,
                    "detail": format!("rupam {}", s.name)}));
            }
            for e in &program.enums {
                items.push(json!({"label": e.name, "kind": 7,
                    "detail": format!("jati {}", e.name)}));
            }
            for c in &program.consts {
                items.push(json!({"label": c.name, "kind": 21,
                    "detail": "const"}));
            }
        }
        // Variables locales déjà déclarées (types inférés du typeur), dans
        // la portée englobante du curseur seulement.
        let current_scope = symbol_at(&symbols, &text, offset)
            .map(|s| s.scope.clone())
            .or_else(|| {
                symbols
                    .iter()
                    .filter(|s| s.decl_span != Span::NONE && s.decl_span.start < offset)
                    .max_by_key(|s| s.decl_span.start)
                    .map(|s| s.scope.clone())
            })
            .unwrap_or_default();
        let mut seen_locals: Vec<String> = Vec::new();
        for sym in symbols.iter().filter(|s| {
            s.decl_span != Span::NONE
                && s.decl_span.file == 0
                && s.decl_span.start < offset
                && (current_scope.is_empty() || s.scope == current_scope)
        }) {
            if seen_locals.contains(&sym.name) {
                continue;
            }
            seen_locals.push(sym.name.clone());
            items.push(json!({"label": sym.name, "kind": 6, "detail": short_ty(&sym.ty)}));
        }
        Value::Array(items)
    }
}

/// Applique un changement `didChange` (range UTF-16 clampé, ou
/// remplacement complet sans range) au texte courant.
fn apply_change(text: &str, change: &Value) -> String {
    let Some(new_text) = change.get("text").and_then(Value::as_str) else {
        return text.to_string();
    };
    // `range` absent ou `null` : remplacement complet du document.
    let Some(range) = change.get("range").filter(|r| !r.is_null()) else {
        return new_text.to_string();
    };
    let pos = |v: Option<&Value>| -> (usize, usize) {
        match v {
            Some(p) => (
                usize::try_from(p.get("line").and_then(Value::as_u64).unwrap_or(0))
                    .unwrap_or(usize::MAX),
                usize::try_from(p.get("character").and_then(Value::as_u64).unwrap_or(0))
                    .unwrap_or(usize::MAX),
            ),
            None => (0, 0),
        }
    };
    let (sl, sc) = pos(range.get("start"));
    let (el, ec) = pos(range.get("end"));
    let start = offset_at(text, sl, sc);
    let end = offset_at(text, el, ec);
    let (start, end) = if end < start {
        (end, start)
    } else {
        (start, end)
    };
    let mut out = String::with_capacity(text.len().saturating_add(new_text.len()));
    out.push_str(&text[..start]);
    out.push_str(new_text);
    out.push_str(&text[end..]);
    out
}

/// Toutes les occurrences complètes (plages octet) d'un mot dans le texte.
fn word_occurrences(text: &str, word: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut prev_word = false;
    for (start, ch) in text.char_indices() {
        let cur_word = is_word_char(ch);
        // Frontière gauche : un mot ne commence pas au milieu d'un autre
        // (`a` dans `mana` ne doit pas valoir pour la variable `a`).
        if cur_word && !prev_word {
            let mut end = text.len();
            for (idx, ch) in text[start..].char_indices() {
                if !is_word_char(ch) {
                    end = start + idx;
                    break;
                }
            }
            if &text[start..end] == word {
                out.push((start, end));
            }
        }
        prev_word = cur_word;
    }
    out
}

/// Plage du nom `name` dans un span brut du typeur (usage exact ou
/// instruction entière) : garde de validité puis première occurrence du mot.
fn name_range(text: &str, raw: Span, name: &str) -> Option<(usize, usize)> {
    if raw.file != 0
        || raw.end <= raw.start
        || raw.end > text.len()
        || !text.is_char_boundary(raw.start)
        || !text.is_char_boundary(raw.end)
    {
        return None;
    }
    let slice = &text[raw.start..raw.end];
    word_occurrences(slice, name)
        .first()
        .map(|(s, e)| (raw.start + s, raw.start + e))
}

/// Symbole du typeur touchant `offset` (usage exact ou déclaration), la
/// plage la plus courte gagnant (un usage exact prime sur sa déclaration).
fn symbol_at<'a>(symbols: &'a [SymbolInfo], text: &str, offset: usize) -> Option<&'a SymbolInfo> {
    let mut best: Option<(&SymbolInfo, usize)> = None;
    for sym in symbols {
        for raw in [sym.span, sym.decl_span] {
            if let Some((s, e)) = name_range(text, raw, &sym.name)
                && (s..=e).contains(&offset)
                && best.is_none_or(|(_, len)| e - s < len)
            {
                best = Some((sym, e - s));
            }
        }
    }
    best.map(|(sym, _)| sym)
}

/// Toutes les occurrences (déclaration comprise) du groupe de `sym` :
/// même portée, même nom, même déclaration — le shadow-exact du typeur.
fn symbol_locations(symbols: &[SymbolInfo], text: &str, sym: &SymbolInfo) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    for s in symbols {
        if s.name == sym.name && s.scope == sym.scope && s.decl_span == sym.decl_span {
            for raw in [s.span, s.decl_span] {
                if let Some(r) = name_range(text, raw, &s.name)
                    && !ranges.contains(&r)
                {
                    ranges.push(r);
                }
            }
        }
    }
    ranges.sort_unstable();
    ranges
}

fn loc_json(uri: &str, text: &str, start: usize, end: usize) -> Value {
    let (sl, sc) = byte_to_pos(text, start);
    let (el, ec) = byte_to_pos(text, end);
    json!({
        "uri": uri,
        "range": {
            "start": {"line": sl, "character": sc},
            "end": {"line": el, "character": ec}
        }
    })
}

fn uri_for_source(name: &str, current_uri: &str) -> String {
    if name.contains("://") {
        return name.to_string();
    }
    let path = PathBuf::from(name);
    let abs = if path.is_absolute() {
        path
    } else {
        match uri_path(current_uri).1 {
            Some(base) => base.join(&path),
            // Pas de base résoluble (document non `file://`, ex. `untitled:`) :
            // renvoyer le nom brut plutôt qu'un `file://` invalide dont le
            // premier segment du chemin relatif deviendrait un hôte
            // (`file://lib.ag`).
            None => return name.to_string(),
        }
    };
    let abs = std::fs::canonicalize(&abs).unwrap_or(abs);
    format!("file://{}", percent_encode_path(&abs.display().to_string()))
}

/// Plage nommée d'un span éventuellement inter-fichiers (P3) :
/// `(uri, texte, début, fin)` dans le fichier propriétaire du span.
fn span_name_range_any(
    raw: Span,
    name: &str,
    current_text: &str,
    current_uri: &str,
    sources: Option<&[(String, String)]>,
) -> Option<(String, String, usize, usize)> {
    let (src_name, src_text) = if raw.file == 0 {
        (current_uri.to_string(), current_text.to_string())
    } else {
        // Registre figé pour ce document : le registre thread-local courant
        // appartient à la dernière compilation, pas nécessairement celle-ci.
        sources?.get(raw.file)?.clone()
    };
    let local = Span { file: 0, ..raw };
    let (start, end) = name_range(&src_text, local, name)?;
    let uri = if raw.file == 0 {
        current_uri.to_string()
    } else {
        uri_for_source(&src_name, current_uri)
    };
    Some((uri, src_text, start, end))
}

/// Nom de type court pour le hover (le `Display` de `Type` est verbeux :
/// « पूर्णाङ्कः (purnanka / entier) »).
fn short_ty(ty: &Type) -> String {
    match ty {
        Type::Int(IntKind::I64) => "purnanka".to_string(),
        Type::Int(k) => k.name().to_string(),
        Type::Float(FloatKind::F64) => "dashamsha".to_string(),
        Type::Float(k) => k.name().to_string(),
        Type::Satyam => "satyam".to_string(),
        Type::Shunyam => "shunyam".to_string(),
        Type::Custom(name) | Type::TypeParam(name) => {
            name.rsplit("::").next().unwrap_or(name).to_string()
        }
        Type::Generic { name, args } => format!(
            "{}<{}>",
            name.rsplit("::").next().unwrap_or(name),
            args.iter().map(short_ty).collect::<Vec<_>>().join(", ")
        ),
        Type::Shreni(e) => format!("shreni[{}]", short_ty(e)),
        Type::FixedArray(e, k) => format!("{}[{}]", short_ty(e), k),
        Type::BoundedArray(e, k) => format!("{}[..{}]", short_ty(e), k),
        Type::FrozenArray(e) => format!("{}[]", short_ty(e)),
        Type::DynBoundedArray(e) => format!("{}[..]", short_ty(e)),
        Type::VarintArray(e) => format!("{}[varint]", short_ty(e)),
        Type::GrowShrinkArray(e) => format!("{}[>..<]", short_ty(e)),
        Type::Queue(e) => format!("nadi[{}]", short_ty(e)),
        Type::Ref {
            pointee,
            is_const,
            optional,
        } => format!(
            "{}{}{}",
            if *is_const { "const " } else { "" },
            short_ty(pointee),
            if *optional { "?" } else { "&" }
        ),
        Type::Vidhi { params, ret } => format!(
            "vidhi[{}] -> {}",
            params.iter().map(short_ty).collect::<Vec<_>>().join(", "),
            short_ty(ret)
        ),
        Type::Slice(e) => format!("{}[:]", short_ty(e)),
        Type::Nadi => "nadi".to_string(),
        Type::Index { container, base } => format!("{} in {}", short_ty(base), container),
        Type::RelRef {
            pointee,
            bits,
            signed,
            pool,
            is_const,
        } => format!(
            "{}{}&<{}{} in {}>",
            if *is_const { "const " } else { "" },
            short_ty(pointee),
            if *signed { "i" } else { "u" },
            bits,
            pool
        ),
        Type::Pratijna(elem) => {
            if **elem == Type::Int(IntKind::I64) {
                "pratijna".to_string()
            } else {
                format!("pratijna<{}>", short_ty(elem))
            }
        }
        Type::Tuple(ts) => format!(
            "({})",
            ts.iter().map(short_ty).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// Mot précédant immédiatement `start` dans le texte (avant les blancs).
fn prev_token(text: &str, start: usize) -> String {
    let pre = text[..start.min(text.len())].trim_end();
    let tok: String = pre.chars().rev().take_while(|c| is_word_char(*c)).collect();
    tok.chars().rev().collect()
}

/// Hover d'une variable déclarée dans le document (`mana`/`parivartya`),
/// avec son annotation de type si elle est écrite.
fn variable_hover(text: &str, word: &str) -> Option<String> {
    for (start, end) in word_occurrences(text, word) {
        let prev = prev_token(text, start);
        if !matches!(
            prev.as_str(),
            "mana" | "मान" | "parivartya" | "परिवर्त्य" | "global"
        ) {
            continue;
        }
        let rest = &text[end..];
        let segment: String = rest
            .chars()
            .take_while(|c| *c != '\n' && *c != ';' && *c != '=')
            .collect();
        let segment = segment.trim();
        if let Some((_, ty)) = segment.split_once(':') {
            let ty = ty.trim();
            if !ty.is_empty() {
                return Some(format!("variable `{word}` : {ty}"));
            }
        }
        return Some(format!("variable `{word}`"));
    }
    None
}

/// Nom du type d'une variable déclarée dans le document (`mana r: Nom`
/// ou `mana r = Nom { … }`), si `receiver` en est une.
fn receiver_struct_name(text: &str, receiver: &str) -> Option<String> {
    let capture_name = |rest: &str| -> String {
        let mut name: String = rest
            .trim_start()
            .chars()
            .take_while(|c| is_word_char(*c) || *c == ':')
            .collect();
        if let Some(idx) = name.rfind("::") {
            name = name[idx + 2..].to_string();
        }
        name.trim_start_matches(':').to_string()
    };
    for (start, end) in word_occurrences(text, receiver) {
        let prev = prev_token(text, start);
        if !matches!(prev.as_str(), "mana" | "मान" | "parivartya" | "परिवर्त्य")
        {
            continue;
        }
        let rest = text[end..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let name = capture_name(after_colon);
            if !name.is_empty() {
                return Some(name);
            }
        } else if let Some(after_eq) = rest.strip_prefix('=') {
            let after_eq = after_eq.trim_start();
            let consumed: usize = after_eq
                .char_indices()
                .take_while(|(_, c)| is_word_char(*c) || *c == ':')
                .last()
                .map(|(i, c)| i + c.len_utf8())
                .unwrap_or(0);
            let name = capture_name(after_eq);
            let tail = after_eq[consumed..].trim_start();
            if !name.is_empty() && tail.starts_with('{') {
                return Some(name);
            }
        }
    }
    None
}

/// Complétions (champs + méthodes) de la structure du receveur, si le
/// receveur est une variable typée par une structure du document.
fn struct_member_completions(
    text: &str,
    receiver: &str,
    program: &Program,
    typed_name: Option<String>,
) -> Option<Vec<Value>> {
    if receiver.is_empty() {
        return None;
    }
    let type_name = typed_name.or_else(|| receiver_struct_name(text, receiver))?;
    let strukt = program
        .structs
        .iter()
        .find(|s| s.name == type_name || s.name.ends_with(&format!("::{type_name}")))?;
    let mut items = Vec::new();
    for field in &strukt.fields {
        items.push(json!({
            "label": field.name,
            "kind": 5,
            "detail": format!("{}: {}", field.name, field.ty)
        }));
    }
    for imp in &program.impls {
        if imp.struct_name == strukt.name || imp.struct_name.ends_with(&format!("::{type_name}")) {
            for m in &imp.methods {
                let detail = declaration_signature(program, &m.name).unwrap_or_default();
                items.push(json!({"label": m.name, "kind": 2, "detail": detail}));
            }
        }
    }
    Some(items)
}

/// `(uri, texte)` d'un `didOpen`.
fn doc_opened(params: Option<&Value>) -> Option<(String, String)> {
    let td = params?.get("textDocument")?;
    Some((
        td.get("uri")?.as_str()?.to_string(),
        td.get("text")?.as_str()?.to_string(),
    ))
}

/// Construit une notification `textDocument/publishDiagnostics`.
fn publish_diagnostics_notification(uri: &str, diagnostics: Vec<Value>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/publishDiagnostics",
        "params": {"uri": uri, "diagnostics": diagnostics}
    })
}

/// Chemin canonisé sur disque, ou chemin brut si le fichier n'existe pas encore.
fn canonical_or_raw(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Normalisation purement lexicale (`.` / `..`) sans accès disque : permet
/// d'apparier `aayaata "./lib.ag"` ou `aayaata "sub/../lib.ag"` avec un buffer
/// ouvert non encore enregistré sur disque.
fn lexical_clean(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else if !out.has_root() {
                    out.push(comp);
                }
            }
            other => out.push(other),
        }
    }
    out
}

fn insert_path_keys(set: &mut HashSet<PathBuf>, path: &Path) {
    set.insert(canonical_or_raw(path));
    set.insert(lexical_clean(path));
}

fn uri_path_keys(uri: &str) -> HashSet<PathBuf> {
    let (rest, _) = uri_path(uri);
    let path = PathBuf::from(&rest);
    let mut keys = HashSet::with_capacity(2);
    insert_path_keys(&mut keys, &path);
    keys
}

/// Résolution d'un chemin d'import simple (`aayaata "chemin.ag"`), miroir
/// exact de `parser::resolve_import_path_in`.
fn resolve_import_path_lsp(path_str: &str, base_dir: Option<&Path>, std_dir: &Path) -> PathBuf {
    crate::parser::resolve_import_path_in(path_str, base_dir, std_dir)
}

/// Candidats possibles d'un import versionné `aayaata <nom> from "<source>@<v>"`,
/// fournis par le parseur (chemin direct, puis `.agni-packages` des ancêtres) :
/// le LSP doit désigner exactement les fichiers que `agnic` compile.
fn resolve_versioned_candidates_lsp(
    source: &str,
    nom: &str,
    base_dir: Option<&Path>,
    std_dir: &Path,
) -> Vec<PathBuf> {
    crate::parser::versioned_import_candidates_in(source, nom, base_dir, std_dir)
        .unwrap_or_default()
}

/// Extrait les chemins cibles directs des directives `aayaata` d'un source via
/// le vrai lexer (ignore commentaires et chaînes). Renvoie `None` si le source
/// échoue au lexing (l'appelant marque alors les dépendances comme inconnues).
fn extract_direct_imports(source: &str, base_dir: Option<&Path>) -> Option<Vec<PathBuf>> {
    use crate::token::TokenKind;
    crate::diag::reset();
    let tokens = crate::lexer::Lexer::new(source).tokenize().ok()?;
    let std_dir = crate::parser::std_dir();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < tokens.len() {
        if matches!(tokens[i].kind, TokenKind::Ayaata) {
            if let Some(TokenKind::StringLit(path_str)) = tokens.get(i + 1).map(|t| &t.kind) {
                out.push(resolve_import_path_lsp(path_str, base_dir, &std_dir));
                i += 2;
                continue;
            }
            if let (
                Some(TokenKind::Ident(nom)),
                Some(TokenKind::Ident(from_kw)),
                Some(TokenKind::StringLit(source_str)),
            ) = (
                tokens.get(i + 1).map(|t| &t.kind),
                tokens.get(i + 2).map(|t| &t.kind),
                tokens.get(i + 3).map(|t| &t.kind),
            ) && from_kw == "from"
            {
                out.extend(resolve_versioned_candidates_lsp(
                    source_str, nom, base_dir, &std_dir,
                ));
                i += 4;
                continue;
            }
        }
        i += 1;
    }
    Some(out)
}

/// Diagnostics calculés par le vrai frontend, avec les symboles du typeur
/// (types inférés / racines) et le programme vérifié pour les requêtes LSP.
/// Sur document en erreur, les symboles sont vides (repli textuel).
fn diagnostics_with_symbols(
    uri: &str,
    text: &str,
    overlays: HashMap<PathBuf, String>,
) -> (Vec<Value>, Vec<SymbolInfo>, Option<Program>) {
    let (name, base_dir) = uri_path(uri);
    let mut first =
        crate::compiler::frontend_with_info(text, &name, base_dir.clone(), false, overlays.clone());
    // Document bibliothèque (sans `main`) : pas une erreur dans l'éditeur,
    // seuls les programmes exécutables l'exigent.
    if let Err(diag) = &first
        && diag.message.contains("est absente")
        && let Ok(ok) = crate::compiler::frontend_with_info(text, &name, base_dir, true, overlays)
    {
        first = Ok(ok);
    }
    let (mut diagnostics, symbols, program) = match first {
        Ok(info) => (Vec::new(), info.symbols, Some(info.program)),
        Err(diag) => {
            let message = crate::diag::strip_trailing_position(&diag.message);
            // Premier label exploitable du document principal (fichier 0) :
            // ses offsets sont ceux du texte vérifié.
            let usable = diag.labels.first().filter(|(span, _)| {
                span.file == 0
                    && span.end > span.start
                    && span.end <= text.len()
                    && text.is_char_boundary(span.start)
                    && text.is_char_boundary(span.end)
            });
            let (range, message) = match usable {
                Some((span, _)) => {
                    let (sl, sc) = byte_to_pos(text, span.start);
                    let (el, ec) = byte_to_pos(text, span.end.max(span.start.saturating_add(1)));
                    (
                        json!({"start": {"line": sl, "character": sc},
                               "end": {"line": el, "character": ec}}),
                        message,
                    )
                }
                None => (
                    json!({"start": {"line": 0, "character": 0},
                           "end": {"line": 0, "character": 1}}),
                    diag.message.clone(),
                ),
            };
            (
                vec![json!({
                    "range": range, "severity": 1, "source": "agnic",
                    "message": message
                })],
                Vec::new(),
                None,
            )
        }
    };
    // Avertissements du typeur (code mort…) en sévérité 2, document principal.
    for (span, msg) in crate::diag::take_warning_spans() {
        if span.file == 0
            && span.end > span.start
            && span.end <= text.len()
            && text.is_char_boundary(span.start)
            && text.is_char_boundary(span.end)
        {
            let (sl, sc) = byte_to_pos(text, span.start);
            let (el, ec) = byte_to_pos(text, span.end);
            diagnostics.push(json!({
                "range": {"start": {"line": sl, "character": sc},
                          "end": {"line": el, "character": ec}},
                "severity": 2, "source": "agnic", "message": msg
            }));
        }
    }
    (diagnostics, symbols, program)
}

/// Décodage `%XX` d'un chemin d'URI.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(v) =
                u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Encodage `%XX` d'un chemin pour un URI `file://` (le séparateur `/` et le
/// `:` d'un lecteur Windows en tête sont conservés).
fn percent_encode_path(p: &str) -> String {
    let mut out = String::new();
    for (i, b) in p.bytes().enumerate() {
        let keep = b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/')
            || (b == b':' && i == 1);
        if keep {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `(nom de fichier, répertoire de base)` d'un URI `file://…` (décodage
/// `%XX`, lecteur Windows `file:///C:/…` normalisé) ; tout autre URI garde
/// le répertoire courant.
fn uri_path(uri: &str) -> (String, Option<PathBuf>) {
    match uri.strip_prefix("file://") {
        Some(rest) => {
            let decoded = percent_decode(rest);
            let bytes = decoded.as_bytes();
            let normalized = if bytes.len() >= 3
                && bytes[0] == b'/'
                && bytes[1].is_ascii_alphabetic()
                && bytes[2] == b':'
            {
                decoded[1..].to_string()
            } else {
                decoded
            };
            let path = PathBuf::from(&normalized);
            let base = path.parent().map(PathBuf::from);
            (normalized, base)
        }
        None => (uri.to_string(), None),
    }
}

/// Parse seul (sans typage) : hover/complétion tolèrent un document en erreur.
/// Parse tolérant pour la complétion sur texte incomplet (`p.`, `ns::`) :
/// tronque au curseur, referme l'instruction et les accolades ouvertes, puis
/// parse. Sert de repli quand aucun programme complet n'a encore été vérifié.
///
/// Limite connue : la profondeur est comptée en octets `{`/`}` hors contexte —
/// une accolade à l'intérieur d'une chaîne ou d'un commentaire (ouvert au
/// moment du curseur) est comptée comme une accolade de code. Le parseur
/// (vrai lexer) écarte ensuite le préfixe invalide ; le repli peut alors
/// échouer et `None` est rendu, comme pour un texte réellement incomplet.
fn parse_truncated(text: &str, offset: usize) -> Option<Program> {
    let prefix = &text[..offset.min(text.len())];
    let trimmed = prefix.trim_end().trim_end_matches(['.', ':']);
    let depth = trimmed
        .matches('{')
        .count()
        .saturating_sub(trimmed.matches('}').count());
    let mut cand = String::from(trimmed);
    cand.push_str(";\n");
    for _ in 0..depth {
        cand.push_str("}\n");
    }
    parse_only(&cand)
}

fn parse_only(text: &str) -> Option<Program> {
    // Borne l'accumulation du registre de sources à chaque appel.
    crate::diag::reset();
    let tokens = crate::lexer::Lexer::named("document.ag", text)
        .tokenize()
        .ok()?;
    crate::parser::Parser::new(tokens).parse_program().ok()
}

/// Signature lisible d'une déclaration du document portant `word`
/// (fonction, méthode d'implémentation, structure, `जाति`).
fn declaration_signature(program: &Program, word: &str) -> Option<String> {
    fn params_text(params: &[crate::ast::Param]) -> String {
        params
            .iter()
            .map(|p| match &p.ty {
                Type::Shunyam => p.name.clone(),
                t => format!("{}: {t}", p.name),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
    fn ret_text(ret: &Type) -> String {
        if matches!(ret, Type::Shunyam) {
            String::new()
        } else {
            format!(" -> {ret}")
        }
    }
    for f in &program.functions {
        if f.name == word || f.name.ends_with(&format!("::{word}")) {
            return Some(format!(
                "karyam {}({}){}",
                f.name,
                params_text(&f.params),
                ret_text(&f.return_type)
            ));
        }
    }
    for imp in &program.impls {
        for f in &imp.methods {
            if f.name == word {
                return Some(format!(
                    "karyam {}.{}({}){}",
                    imp.struct_name,
                    f.name,
                    params_text(&f.params),
                    ret_text(&f.return_type)
                ));
            }
        }
    }
    for s in &program.structs {
        if s.name == word || s.name.ends_with(&format!("::{word}")) {
            let fields: Vec<String> = s
                .fields
                .iter()
                .map(|f| format!("{}: {}", f.name, f.ty))
                .collect();
            return Some(format!("rupam {} {{ {} }}", s.name, fields.join(", ")));
        }
    }
    for e in &program.enums {
        if e.name == word || e.name.ends_with(&format!("::{word}")) {
            let variants: Vec<String> = e
                .variants
                .iter()
                .map(|v| match &v.payload_ty {
                    Some(t) => format!("{}({t})", v.name),
                    None => v.name.clone(),
                })
                .collect();
            return Some(format!("jati {} {{ {} }}", e.name, variants.join(", ")));
        }
    }
    None
}

/// Offset octet d'une position LSP (ligne, colonne en unités UTF-16).
fn offset_at(text: &str, line: usize, character: usize) -> usize {
    let mut cur_line = 0usize;
    let mut line_start = 0usize;
    for (idx, ch) in text.char_indices() {
        if cur_line == line {
            break;
        }
        if ch == '\n' {
            cur_line += 1;
            line_start = idx + 1;
        }
    }
    if cur_line < line {
        return text.len();
    }
    let mut units = 0usize;
    for (idx, ch) in text[line_start..].char_indices() {
        // `\r` avant `\n` fait partie de la fin de ligne : on clampe avant.
        if units >= character || ch == '\n' || ch == '\r' {
            return line_start + idx;
        }
        units += ch.len_utf16();
    }
    text.len()
}

/// Position LSP `(ligne, colonne UTF-16)` d'un offset octet.
fn byte_to_pos(text: &str, offset: usize) -> (usize, usize) {
    let mut off = offset.min(text.len());
    while off > 0 && !text.is_char_boundary(off) {
        off -= 1;
    }
    let upto = &text[..off];
    let line = upto.matches('\n').count();
    let line_start = upto.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let character = upto[line_start..].chars().map(|c| c.len_utf16()).sum();
    (line, character)
}

fn is_word_char(c: char) -> bool {
    // Les dandas `।`/`॥` (U+0964/U+0965) terminent une instruction : ce sont
    // des séparateurs, jamais des caractères d'identifiant.
    if matches!(c, '\u{0964}' | '\u{0965}') {
        return false;
    }
    c.is_alphanumeric()
        || c == '_'
        || matches!(
            c,
            '\u{0900}'..='\u{097F}'
                | '\u{0980}'..='\u{09FF}'
                | '\u{0B80}'..='\u{0BFF}'
                | '\u{0300}'..='\u{036F}'
                | '\u{1AB0}'..='\u{1AFF}'
                | '\u{1DC0}'..='\u{1DFF}'
                | '\u{20D0}'..='\u{20FF}'
                | '\u{FE20}'..='\u{FE2F}'
                | '\u{A8E0}'..='\u{A8FF}'
        )
}

/// Mot (identifiant bilingue) touchant `offset`, s'il y en a un.
fn word_at(text: &str, offset: usize) -> Option<&str> {
    let mut offset = offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let expand = |center: usize| -> Option<&str> {
        let start = text[..center]
            .char_indices()
            .rev()
            .take_while(|(_, c)| is_word_char(*c))
            .last()
            .map(|(i, _)| i)
            .unwrap_or(center);
        let end = text[center..]
            .char_indices()
            .find(|(_, c)| !is_word_char(*c))
            .map(|(i, _)| center + i)
            .unwrap_or(text.len());
        let word = &text[start..end];
        (!word.is_empty()).then_some(word)
    };
    expand(offset).or_else(|| {
        // Curseur juste après le mot : replier sur le caractère précédent.
        let prev = text[..offset].char_indices().last().map(|(i, _)| i)?;
        expand(prev)
    })
}

/// Plage octet `(début, fin)` de la déclaration de `word` dans le texte :
/// occurrence complète précédée d'un mot-clé de déclaration, ou suivie de
/// `(`, `{` ou `:` sur la même ligne. `None` si rien ne ressemble.
fn find_declaration(text: &str, word: &str) -> Option<(usize, usize)> {
    const DECL_KW: &[&str] = &[
        "karyam",
        "कार्यम्",
        "rupam",
        "रूपम्",
        "sanrachana",
        "संरचना",
        "jati",
        "जाति",
        "const",
        "नित्यम्",
        "type",
        "प्रकार",
        "global",
        "mana",
        "मान",
        "parivartya",
        "परिवर्त्य",
    ];
    let mut best: Option<(usize, usize)> = None;
    for (start, end) in word_occurrences(text, word) {
        let before_ok = text.is_char_boundary(start) && {
            let pre = text[..start].trim_end();
            let pre_word: String = pre.chars().rev().take_while(|c| is_word_char(*c)).collect();
            let pre_word: String = pre_word.chars().rev().collect();
            DECL_KW.contains(&pre_word.as_str())
        };
        let after: String = text[end..].chars().take_while(|c| *c != '\n').collect();
        let after_trim = after.trim_start();
        let sig_ok = after_trim.starts_with('(')
            || after_trim.starts_with('{')
            || after_trim.starts_with(':');
        if before_ok || sig_ok {
            best = Some((start, end));
            break;
        }
    }
    best
}

/// Mots-clés complétés hors contexte `.` : `(étiquette, détail)`.
const KEYWORDS: &[(&str, &str)] = &[
    ("karyam", "fonction"),
    ("कार्यम्", "fonction"),
    ("mana", "variable immuable (मान)"),
    ("मान", "variable immuable"),
    ("parivartya", "variable mutable (परिवर्त्य)"),
    ("परिवर्त्य", "variable mutable"),
    ("pratigaccha", "return (प्रतिगच्छ)"),
    ("प्रतिगच्छ", "return"),
    ("yadi", "if (यदि)"),
    ("यदि", "if"),
    ("anyatha", "else (अन्यथा)"),
    ("अन्यथा", "else"),
    ("prati", "for … in … (प्रति)"),
    ("प्रति", "for … in …"),
    ("yavat", "while (यावत्)"),
    ("यावत्", "while"),
    ("pariksha", "match (परीक्ष)"),
    ("परीक्ष", "match"),
    ("rupam", "structure (रूपम्)"),
    ("रूपम्", "structure"),
    ("jati", "enum (जाति)"),
    ("जाति", "enum"),
    ("shreni", "tableau croissant (श्रेणी)"),
    ("श्रेणी", "tableau croissant"),
    ("kshetram", "scope (क्षेत्रम्)"),
    ("क्षेत्रम्", "scope"),
    ("guard", "garde à sortie abrupte"),
    ("defer", "nettoyage en fin de portée"),
    ("asamakalika", "tâche async (असमकालिक)"),
    ("असमकालिक", "tâche async"),
    ("nadi_new", "canal CSP (नाडी_नवीन)"),
    ("नाडी_नवीन", "canal CSP"),
    ("mudraya", "printf (मुद्रय)"),
    ("मुद्रय", "printf"),
    ("print", "affichage typé multi-arguments"),
    ("format", "formatage vers une chaîne"),
    ("copy", "copie profonde explicite"),
    ("sizeof", "taille d'un type en octets"),
];

/// Méthodes proposées après `.` sur un tableau.
const ARRAY_METHODS: &[(&str, &str)] = &[
    ("dairghyam", "longueur courante"),
    ("cap", "capacité"),
    ("yojaya", "ajouter un élément en fin"),
    ("pop", "retirer et rendre le dernier élément"),
    ("clear", "vider le tableau"),
    ("resize", "fixer la longueur (zéro-remplissage)"),
];

/// Documentation hover des mots-clés bilingues (héritée du prototype).
fn keyword_doc(word: &str) -> Option<&'static str> {
    Some(match word {
        "karyam" | "कार्यम्" => {
            "Déclare une fonction bilingue typée en Agni.\n\n```agni\nkaryam double(x: purnanka) -> purnanka { pratigaccha x * 2; }\n```"
        }
        "mana" | "मान" => {
            "Déclare une variable immuable (`मान`) ; `परिवर्त्य`/`parivartya` pour une variable mutable."
        }
        "parivartya" | "परिवर्त्य" => {
            "Déclare une variable mutable, réassignable (`परिवर्त्य`)."
        }
        "pratigaccha" | "प्रतिगच्छ" => {
            "Retourne une valeur depuis une fonction (`प्रतिगच्छ`)."
        }
        "yadi" | "यदि" => {
            "Conditionnelle : `यदि (cond) { … } अन्यथा { … }` ; le langage est orienté expressions."
        }
        "anyatha" | "अन्यथा" => "Branche sinon d'une conditionnelle ou d'une garde.",
        "prati" | "प्रति" => {
            "Boucle `for` : `प्रति x अनu tableau { … }` ou sur un intervalle `a..b`."
        }
        "yavat" | "यावत्" => "Boucle `while` : `यावत् (cond) { … }`.",
        "pariksha" | "परीक्ष" => {
            "Filtrage par motifs sur scalaires, variantes de `जाति` et déconstruction de champs."
        }
        "rupam" | "रूपम्" => {
            "Déclare une structure (`रूपम्`) à disposition plate en ligne."
        }
        "jati" | "जाति" => "Déclare un enum algébrique (`जाति`) à taille fixe, tagué.",
        "shreni" | "श्रेणी" => {
            "Tableau croissant `श्रेणी[T]` ≡ `T[>..]` : `योजय` en O(1) sur pile propre."
        }
        "kshetram" | "क्षेत्रम्" => {
            "Scope de Data Stack : les allocations de la pile commune y sont libérées à la sortie."
        }
        "guard" | "रक्षा" => {
            "`guard (cond) anyatha { … }` : exige une sortie abrupte dans `else`, déballe la suite."
        }
        "defer" => "Nettoyage déterministe exécuté à toute sortie de portée (LIFO).",
        "asamakalika" | "असमकालिक" => {
            "Lance une tâche concurrente jointe à la sortie du scope."
        }
        "nadi" | "नाडी" => "Canal CSP : `नाडी_नवीन(cap)`, `प्रेषय`, `स्वीकुरु`.",
        "purnanka" | "पूर्णाङ्कः" => "Entier signé 64 bits.",
        "satyam" | "सत्यम्" => {
            "Booléen strict (`true`/`false`), court-circuit `&&`/`||`."
        }
        "vakyam" | "वाक्यम्" => "Chaîne UTF-8 : `श्रेणी[u8]` (`u8[>..]`).",
        "mudraya" | "मुद्रय" => "`printf` typé : format C et arguments.",
        "print" => "Affichage typé multi-arguments, spécifications inférées des types.",
        "format" => "`format(fmt, …)` : résultat dans un builder `u8[>..]`.",
        "copy" | "प्रतिलिपि" => {
            "Copie profonde explicite (seule copie autorisée des conteneurs)."
        }
        "sizeof" | "मात्रा" => {
            "`sizeof(T)` : taille en octets d'un type (disposition réelle)."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with(uri: &str, text: &str) -> LspState {
        let mut st = LspState::default();
        st.docs.insert(uri.to_string(), text.to_string());
        st
    }

    /// État déjà passé par `initialize` : les notifications `didOpen` /
    /// `didChange` ne sont traitées qu'après l'établissement de session
    /// (spécification LSP).
    fn initialized_state() -> LspState {
        LspState {
            initialized: true,
            ..Default::default()
        }
    }

    fn pos_of(text: &str, needle: &str, occurrence: usize) -> Value {
        let mut start = 0usize;
        for _ in 0..=occurrence {
            start = text[start..].find(needle).unwrap() + start;
        }
        let offset = start + needle.len() / 2;
        let (line, character) = byte_to_pos(text, offset);
        json!({"line": line, "character": character})
    }

    #[test]
    fn framing_round_trip() {
        let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"});
        let mut buf: Vec<u8> = Vec::new();
        write_message(&mut buf, &msg).unwrap();
        let mut reader = BufReader::new(std::io::Cursor::new(buf));
        let ReadOutcome::Message(raw) = read_message(&mut reader) else {
            panic!("message attendu");
        };
        assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), msg);
        assert_eq!(read_message(&mut reader), ReadOutcome::Eof);
    }

    #[test]
    fn diagnostics_follow_open_and_change() {
        let uri = "file:///tmp/opencode/lsp_diag.ag";
        let bad = "karyam mukhyam() -> purnanka { mana x: purnanka = \"hi\"; pratigaccha 0; }\n";
        let mut st = initialized_state();
        let out = st.handle(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didOpen",
            "params": {"textDocument": {"uri": uri, "text": bad}}
        }));
        assert_eq!(out.len(), 1);
        let diags = &out[0]["params"]["diagnostics"];
        assert_eq!(diags.as_array().unwrap().len(), 1, "{out:?}");
        assert!(
            diags[0]["message"]
                .as_str()
                .unwrap()
                .contains("Incohérence"),
            "{out:?}"
        );
        // Correction : les diagnostics se vident.
        let good = "karyam mukhyam() -> purnanka { mana x: purnanka = 1; pratigaccha x; }\n";
        let out = st.handle(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didChange",
            "params": {"textDocument": {"uri": uri},
                       "contentChanges": [{"text": good}]}
        }));
        assert_eq!(out[0]["params"]["diagnostics"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn multi_document_open_refreshes_importer() {
        // `main` importe `lib` (absent du disque) : diagnostics en erreur.
        // L'ouverture de `lib` (buffer non enregistré) rafraîchit `main`.
        let main_uri = "file:///tmp/opencode/lspmulti/main.ag";
        let lib_uri = "file:///tmp/opencode/lspmulti/lib.ag";
        let main_text =
            "aayaata \"lib.ag\";\nkaryam mukhyam() -> purnanka { pratigaccha valeur(); }\n";
        let mut st = initialized_state();
        let out = st.handle(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didOpen",
            "params": {"textDocument": {"uri": main_uri, "text": main_text}}
        }));
        assert_eq!(out.len(), 1);
        assert!(
            !out[0]["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty(),
            "{out:?}"
        );
        let lib_text = "karyam valeur() -> purnanka { pratigaccha 41; }\n";
        let out = st.handle(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didOpen",
            "params": {"textDocument": {"uri": lib_uri, "text": lib_text}}
        }));
        assert_eq!(out.len(), 2, "{out:?}");
        let main_notif = out
            .iter()
            .find(|n| n["params"]["uri"] == main_uri)
            .expect("notification pour main");
        assert!(
            main_notif["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty(),
            "{main_notif:?}"
        );
    }

    #[test]
    fn hover_keyword_and_declaration() {
        let text = "karyam double(x: purnanka) -> purnanka { pratigaccha x; }\n\
                    karyam mukhyam() -> purnanka { pratigaccha double(1); }\n";
        let uri = "file:///tmp/opencode/lsp_hover.ag";
        let mut st = state_with(uri, text);
        let hover = st.hover(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "karyam", 0)
        })));
        assert!(
            hover["contents"]["value"]
                .as_str()
                .unwrap()
                .contains("fonction"),
            "{hover}"
        );
        let hover = st.hover(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "double", 1)
        })));
        let value = hover["contents"]["value"].as_str().unwrap();
        assert!(value.contains("karyam double(x:"), "{value}");
        assert!(value.contains("purnanka"), "{value}");
    }

    #[test]
    fn definition_points_at_declaration() {
        let text = "karyam double(x: purnanka) -> purnanka { pratigaccha x; }\n\
                    karyam mukhyam() -> purnanka { pratigaccha double(1); }\n";
        let uri = "file:///tmp/opencode/lsp_def.ag";
        let mut st = state_with(uri, text);
        let def = st.definition(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "double", 1)
        })));
        assert_eq!(def["uri"], uri);
        assert_eq!(def["range"]["start"], json!({"line": 0, "character": 7}));
    }

    #[test]
    fn completion_after_dot_lists_array_methods() {
        let text = "karyam mukhyam() -> purnanka { mana b: purnanka[] = [1]; b. pratigaccha 0; }\n";
        let uri = "file:///tmp/opencode/lsp_comp.ag";
        let mut st = state_with(uri, text);
        let dot = text.find("b.").unwrap() + 2;
        let (line, character) = byte_to_pos(text, dot);
        let items = st.completion(Some(&json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": character}
        })));
        let labels: Vec<&str> = items
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|i| i["label"].as_str())
            .collect();
        assert!(labels.contains(&"dairghyam"), "{labels:?}");
        assert!(labels.contains(&"yojaya"), "{labels:?}");
    }

    #[test]
    fn lifecycle_and_unknown_method() {
        let mut st = LspState::default();
        let out = st.handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"}));
        assert_eq!(out[0]["id"], 1);
        assert_eq!(
            out[0]["result"]["capabilities"]["textDocumentSync"], 2,
            "{out:?}"
        );
        let out = st.handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "workspace/symbol"}));
        assert_eq!(out[0]["error"]["code"], -32601);
        let out = st.handle(&json!({"jsonrpc": "2.0", "id": 3, "method": "shutdown"}));
        assert!(out[0]["result"].is_null());
        assert!(st.shutdown);
    }

    #[test]
    fn initialize_lifecycle_is_enforced() {
        let mut st = LspState::default();
        // Requête avant `initialize` : -32002 (ServerNotInitialized).
        let out = st.handle(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "textDocument/hover",
            "params": {"textDocument": {"uri": "file:///tmp/opencode/lsp_life.ag"},
                       "position": {"line": 0, "character": 0}}
        }));
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0]["error"]["code"], -32002, "{out:?}");

        // Notification avant `initialize` : ignorée, sans aucun effet d'état.
        let out = st.handle(&did_open_msg(
            "file:///tmp/opencode/lsp_life.ag",
            "karyam mukhyam() -> purnanka { mana x: purnanka = \"err\"; pratigaccha 0; }\n",
        ));
        assert!(out.is_empty(), "aucune notification attendue : {out:?}");
        assert!(
            st.docs.is_empty(),
            "le didOpen doit être ignoré avant initialize"
        );

        // `initialize` établit la session.
        let out = st.handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "initialize"}));
        assert_eq!(out[0]["id"], 2);
        assert_eq!(out[0]["result"]["capabilities"]["textDocumentSync"], 2);

        // Un second `initialize` est invalide : -32600, état inchangé.
        let out = st.handle(&json!({"jsonrpc": "2.0", "id": 3, "method": "initialize"}));
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0]["id"], 3, "{out:?}");
        assert_eq!(out[0]["error"]["code"], -32600, "{out:?}");

        // Le serveur reste fonctionnel après le second `initialize` refusé.
        let out = st.handle(&did_open_msg(
            "file:///tmp/opencode/lsp_life.ag",
            "karyam mukhyam() -> purnanka { pratigaccha 0; }\n",
        ));
        assert_eq!(out.len(), 1, "{out:?}");
        assert!(
            out[0]["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn word_and_position_conversions() {
        let text = "मान x = १;\n";
        // x commence à l'octet 10 (मान = 3 caractères, 9 octets, plus l'espace).
        assert_eq!(word_at(text, 10), Some("x"));
        assert_eq!(byte_to_pos(text, 10), (0, 4));
        assert_eq!(
            offset_at(text, 0, 4),
            10,
            "la colonne UTF-16 mappe l'offset octet"
        );
    }
    #[test]
    fn incremental_changes_apply_sequentially() {
        let uri = "file:///tmp/opencode/lsp_incr.ag";
        let text0 = "karyam mukhyam() -> purnanka { pratigaccha 0; }\n";
        let mut st = initialized_state();
        st.docs.insert(uri.to_string(), text0.to_string());
        // Remplacement de `0` par `42`, puis insertion d'une ligne après.
        let p0 = pos_of(text0, "0", 0);
        let start0 = p0["line"].as_u64().unwrap();
        let char0 = p0["character"].as_u64().unwrap();
        let p1 = json!({"line": start0, "character": char0 + 1});
        let out = st.handle(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didChange",
            "params": {"textDocument": {"uri": uri},
                "contentChanges": [
                    {"range": {"start": {"line": start0, "character": char0},
                               "end": {"line": p1["line"].as_u64().unwrap(),
                                       "character": p1["character"].as_u64().unwrap()}},
                     "text": "42"},
                    {"range": {"start": {"line": 0, "character": 0},
                               "end": {"line": 0, "character": 0}},
                     "text": "// entete\n"}
                ]}
        }));
        assert_eq!(
            out[0]["params"]["diagnostics"].as_array().unwrap().len(),
            0,
            "{out:?}"
        );
        assert_eq!(
            st.docs[uri],
            "// entete\nkaryam mukhyam() -> purnanka { pratigaccha 42; }\n"
        );
        // Texte complet sans range : toujours accepté.
        let out = st.handle(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didChange",
            "params": {"textDocument": {"uri": uri},
                "contentChanges": [{"text": "karyam mukhyam() -> purnanka { pratigaccha 1; }\n"}]}
        }));
        assert_eq!(out[0]["params"]["diagnostics"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn references_include_and_exclude_declaration() {
        let text = "karyam double(x: purnanka) -> purnanka { pratigaccha x; }\n\
                    karyam mukhyam() -> purnanka { pratigaccha double(1) + double(2); }\n";
        let uri = "file:///tmp/opencode/lsp_refs.ag";
        let mut st = state_with(uri, text);
        let pos = pos_of(text, "double", 2);
        let with_decl = st.references(Some(&json!({
            "textDocument": {"uri": uri}, "position": pos,
            "context": {"includeDeclaration": true}
        })));
        assert_eq!(with_decl.as_array().unwrap().len(), 3, "{with_decl}");
        let without_decl = st.references(Some(&json!({
            "textDocument": {"uri": uri}, "position": pos,
            "context": {"includeDeclaration": false}
        })));
        assert_eq!(without_decl.as_array().unwrap().len(), 2, "{without_decl}");
        assert_eq!(without_decl[0]["range"]["start"]["line"], 1);
    }

    #[test]
    fn hover_declared_variable_with_type() {
        let text =
            "karyam mukhyam() -> purnanka { mana total: purnanka = 1; pratigaccha total; }\n";
        let uri = "file:///tmp/opencode/lsp_varhover.ag";
        let mut st = state_with(uri, text);
        let hover = st.hover(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "total", 1)
        })));
        let value = hover["contents"]["value"].as_str().unwrap();
        assert!(value.contains("variable `total` : purnanka"), "{value}");
    }

    #[test]
    fn completion_struct_fields_for_typed_receiver() {
        let text = "rupam Pt { x: purnanka, y: purnanka }\n\
                    karyam mukhyam() -> purnanka { mana p: Pt = Pt { x: 1, y: 2 }; pratigaccha p.x; }\n";
        let uri = "file:///tmp/opencode/lsp_fields.ag";
        let mut st = state_with(uri, text);
        let dot = text.rfind("p.").unwrap() + 2;
        let (line, character) = byte_to_pos(text, dot);
        let items = st.completion(Some(&json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": character}
        })));
        let labels: Vec<&str> = items
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|i| i["label"].as_str())
            .collect();
        assert!(labels.contains(&"x"), "{labels:?}");
        assert!(labels.contains(&"y"), "{labels:?}");
    }

    #[test]
    fn hover_inferred_variable_type() {
        let text = "karyam mukhyam() -> purnanka { mana total = 1; pratigaccha total; }\n";
        let uri = "file:///tmp/opencode/lsp_hover_inferred.ag";
        let mut st = state_with(uri, text);
        let hover = st.hover(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "total", 1)
        })));
        let value = hover["contents"]["value"].as_str().unwrap();
        assert!(value.contains("variable `total` : purnanka"), "{value}");
    }

    #[test]
    fn hover_reference_root() {
        let text = "rupam Boite { v: purnanka }\n\
                    karyam mukhyam() -> purnanka { mana b: Boite = Boite { v: 1 }; mana r: purnanka& = &b.v; mana s = r; pratigaccha s + 0; }\n";
        let uri = "file:///tmp/opencode/lsp_hover_root.ag";
        let mut st = state_with(uri, text);
        let hover = st.hover(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "s +", 0)
        })));
        let value = hover["contents"]["value"].as_str().unwrap_or("");
        assert!(value.contains("racine `b`"), "{value}");
    }

    #[test]
    fn definition_and_rename_inferred_variable() {
        let text = "karyam mukhyam() -> purnanka { mana total = 1; pratigaccha total; }\n";
        let uri = "file:///tmp/opencode/lsp_def_rename.ag";
        let mut st = state_with(uri, text);
        let (line, character) = byte_to_pos(text, text.find("total").unwrap());
        let def = st.definition(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "total", 1)
        })));
        assert_eq!(
            def["range"]["start"],
            json!({"line": line, "character": character}),
            "{def}"
        );

        let renamed = st.rename(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "total", 1),
            "newName": "z"
        })));
        let edits = renamed["changes"][uri].as_array().unwrap();
        assert_eq!(edits.len(), 2, "{renamed}");
        assert!(edits.iter().all(|e| e["newText"] == "z"), "{renamed}");
    }

    #[test]
    fn references_exact_with_shadowing() {
        let text = "karyam f() -> purnanka { mana x = 1; pratigaccha x; }\n\
                    karyam g() -> purnanka { mana x = 2; pratigaccha x; }\n\
                    karyam mukhyam() -> purnanka { pratigaccha f() + g(); }\n";
        let uri = "file:///tmp/opencode/lsp_refs_shadow.ag";
        let mut st = state_with(uri, text);
        let refs = st.references(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "x", 1),
            "context": {"includeDeclaration": true}
        })));
        assert_eq!(refs.as_array().unwrap().len(), 2, "{refs}");
    }

    #[test]
    fn completion_inferred_receiver() {
        let text = "rupam Pt { x: purnanka, y: purnanka }\n\
                    karyam make() -> Pt { pratigaccha Pt { x: 1, y: 2 }; }\n\
                    karyam mukhyam() -> purnanka { mana p = make(); pratigaccha p.x; }\n";
        let uri = "file:///tmp/opencode/lsp_comp_inferred.ag";
        let mut st = state_with(uri, text);
        let dot = text.rfind("p.").unwrap() + 2;
        let (line, character) = byte_to_pos(text, dot);
        let items = st.completion(Some(&json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": character}
        })));
        let labels: Vec<&str> = items
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|i| i["label"].as_str())
            .collect();
        assert!(labels.contains(&"x"), "{labels:?}");
        assert!(labels.contains(&"y"), "{labels:?}");
    }

    #[test]
    fn definition_and_rename_parameter() {
        let text = "karyam double(x: purnanka) -> purnanka { pratigaccha x * 2; }\n\
                    karyam mukhyam() -> purnanka { pratigaccha double(21); }\n";
        let uri = "file:///tmp/opencode/lsp_param.ag";
        let mut st = state_with(uri, text);
        let (line, character) = byte_to_pos(text, text.find("(x").unwrap() + 1);
        let def = st.definition(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "x *", 0)
        })));
        assert_eq!(
            def["range"]["start"],
            json!({"line": line, "character": character}),
            "{def}"
        );
        let renamed = st.rename(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "x *", 0),
            "newName": "z"
        })));
        let edits = renamed["changes"][uri].as_array().unwrap();
        assert_eq!(edits.len(), 2, "paramètre + usage : {renamed}");
    }

    #[test]
    fn definition_and_references_cross_file_global() {
        let dir = std::env::temp_dir().join("agni_lsp_cross_file");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lib_text = "global mana compteur: purnanka = 0;\n";
        std::fs::write(dir.join("lib.ag"), lib_text).unwrap();
        let text = "aayaata \"lib.ag\";\n\
                    karyam mukhyam() -> purnanka { pratigaccha compteur + 1; }\n";
        std::fs::write(dir.join("main.ag"), text).unwrap();
        let uri = format!("file://{}/main.ag", dir.display());
        let mut st = state_with(&uri, text);
        let def = st.definition(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "compteur", 0)
        })));
        let def_uri = def["uri"].as_str().unwrap_or("");
        assert!(
            def_uri.ends_with("lib.ag"),
            "définition inter-fichiers : {def}"
        );
        let (line, character) = byte_to_pos(lib_text, lib_text.find("compteur").unwrap());
        assert_eq!(
            def["range"]["start"],
            json!({"line": line, "character": character}),
            "{def}"
        );
        let refs = st.references(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "compteur", 0),
            "context": {"includeDeclaration": true}
        })));
        let arr = refs.as_array().unwrap();
        assert_eq!(arr.len(), 2, "déclaration lib + usage main : {refs}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn definition_uses_open_buffer_overlay() {
        // Multi-documents (P3) : le buffer ouvert de lib.ag (non enregistré,
        // une ligne de commentaire en plus) prime sur le disque.
        let dir = std::env::temp_dir().join("agni_lsp_overlay");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("lib.ag"), "global mana compteur: purnanka = 0;\n").unwrap();
        let text = "aayaata \"lib.ag\";\n\
                    karyam mukhyam() -> purnanka { pratigaccha compteur + 1; }\n";
        std::fs::write(dir.join("main.ag"), text).unwrap();
        let uri = format!("file://{}/main.ag", dir.display());
        let mut st = state_with(&uri, text);
        let lib_uri = format!("file://{}/lib.ag", dir.display());
        st.docs.insert(
            lib_uri.clone(),
            "// commentaire ajouté dans l'éditeur\n\
             global mana compteur: purnanka = 0;\n"
                .to_string(),
        );
        let def = st.definition(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos_of(text, "compteur", 0)
        })));
        assert_eq!(
            def["range"]["start"]["line"], 1,
            "la globale est à la ligne 2 du buffer ouvert : {def}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_stays_on_the_variable_not_the_keyword() {
        // Revue §6 : `a` est le suffixe de `mana` — le renommage ne doit
        // toucher ni le mot-clé de déclaration, ni d'autres mots finissant
        // par le nom.
        let text = "karyam mukhyam() -> purnanka {\n    mana a = 1;\n    pratigaccha a;\n}\n";
        let uri = "file:///tmp/opencode/lspkw.ag";
        let mut st = state_with(uri, text);
        let pos = json!({"line": 2, "character": 16});
        let ren = st.rename(Some(&json!({
            "textDocument": {"uri": uri},
            "position": pos,
            "newName": "val"
        })));
        let edits = ren["changes"][uri]
            .as_array()
            .expect("éditions de renommage");
        assert_eq!(edits.len(), 2, "déclaration + usage : {ren}");
        let ranges: Vec<(u64, u64)> = edits
            .iter()
            .map(|e| {
                (
                    e["range"]["start"]["character"].as_u64().unwrap(),
                    e["range"]["end"]["character"].as_u64().unwrap(),
                )
            })
            .collect();
        assert_eq!(ranges, vec![(9, 10), (16, 17)], "{ren}");
        // Un mot-clé comme nouveau nom est refusé.
        let bad = st.rename(Some(&json!({
            "textDocument": {"uri": uri},
            "position": json!({"line": 2, "character": 16}),
            "newName": "karyam"
        })));
        assert!(bad.is_null(), "mot-clé accepté comme renommage : {bad}");
    }

    #[test]
    fn didchange_with_null_range_replaces_document() {
        // Revue §6 : `"range": null` (client qui sérialise le champ optionnel)
        // signifie remplacement complet, pas une plage (0,0)..(0,0).
        let uri = "file:///tmp/opencode/lspnull.ag";
        let text = "karyam mukhyam() -> purnanka { pratigaccha 0; }\n";
        let mut st = initialized_state();
        st.handle(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didOpen",
            "params": {"textDocument": {"uri": uri, "text": text}}
        }));
        let out = st.handle(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didChange",
            "params": {"textDocument": {"uri": uri, "version": 2},
                       "contentChanges": [{"range": null, "text": text}]}
        }));
        for notif in &out {
            assert!(
                notif["params"]["diagnostics"]
                    .as_array()
                    .unwrap()
                    .is_empty(),
                "document dupliqué ? {notif}"
            );
        }
    }

    #[test]
    fn definition_of_imported_const_across_documents() {
        // Revue §6 : l'usage d'une constante importée enregistre un symbole
        // dont la déclaration pointe dans l'autre document ouvert.
        let dir = std::env::temp_dir().join(format!("agnic-lsp-const-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // macOS : /var/folders est un lien vers /private/var — le LSP
        // publie des URI canoniques (cf. `uri_for_source`), le test doit
        // construire son attente sur le chemin réel.
        let dir = std::fs::canonicalize(&dir).unwrap_or(dir);
        let lib_uri = format!("file://{}/lib.ag", dir.display());
        std::fs::write(dir.join("lib.ag"), "nityam compteur: purnanka = 41;\n").unwrap();
        let main_uri = format!("file://{}/main.ag", dir.display());
        let text = "aayaata \"lib.ag\";\nkaryam mukhyam() -> purnanka { pratigaccha compteur; }\n";
        let mut st = state_with(&main_uri, text);
        st.docs.insert(
            lib_uri.clone(),
            "nityam compteur: purnanka = 41;\n".to_string(),
        );
        let def = st.definition(Some(&json!({
            "textDocument": {"uri": main_uri},
            "position": pos_of(text, "compteur", 0)
        })));
        assert_eq!(def["uri"], lib_uri, "definition inter-fichiers : {def}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_message_bounded_header_never_overreads() {
        /// Lecteur `BufRead` comptabilisant exactement les octets consommés,
        /// livrés par petits blocs sans jamais produire de `\n`.
        struct GiantNoNewlineReader {
            remaining: usize,
            consumed: usize,
            chunk: [u8; 64],
        }
        impl Read for GiantNoNewlineReader {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                let n = out.len().min(self.remaining).min(self.chunk.len());
                out[..n].fill(b'A');
                self.remaining -= n;
                self.consumed += n;
                Ok(n)
            }
        }
        impl BufRead for GiantNoNewlineReader {
            fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
                let n = self.remaining.min(self.chunk.len());
                Ok(&self.chunk[..n])
            }
            fn consume(&mut self, amt: usize) {
                let amt = amt.min(self.remaining);
                self.remaining -= amt;
                self.consumed += amt;
            }
        }

        let mut reader = GiantNoNewlineReader {
            remaining: 256 * 1024,
            consumed: 0,
            chunk: [b'A'; 64],
        };
        let outcome = read_message(&mut reader);
        assert!(
            matches!(outcome, ReadOutcome::Fatal(ref m) if m.contains("limite")),
            "en-tête géant attendu Fatal : {outcome:?}"
        );
        assert!(
            reader.consumed <= MAX_LSP_HEADER_BYTES + 1,
            "lecture non bornée : {} octets consommés (max {})",
            reader.consumed,
            MAX_LSP_HEADER_BYTES + 1
        );
    }

    #[test]
    fn read_message_chunked_body_and_error_classification() {
        // 1. Corps tronqué avec grand Content-Length annoncé : Fatal sans
        //    pré-allocation de 4 Mio.
        let truncated = b"Content-Length: 4000000\r\n\r\nhello";
        let mut r = BufReader::new(std::io::Cursor::new(truncated));
        let outcome = read_message(&mut r);
        assert!(
            matches!(outcome, ReadOutcome::Fatal(ref m) if m.contains("5/4000000")),
            "{outcome:?}"
        );

        // 2. Corps valide > LSP_READ_CHUNK_BYTES lu par petits morceaux (137 o).
        struct SlowChunkReader<'a> {
            data: &'a [u8],
            pos: usize,
        }
        impl Read for SlowChunkReader<'_> {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                let n = out.len().min(137).min(self.data.len() - self.pos);
                out[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
                self.pos += n;
                Ok(n)
            }
        }
        let payload = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {"pad": "x".repeat(LSP_READ_CHUNK_BYTES * 3 + 500)}
        })
        .to_string();
        let framed = format!("Content-Length: {}\r\n\r\n{payload}", payload.len()).into_bytes();
        let mut slow = BufReader::new(SlowChunkReader {
            data: &framed,
            pos: 0,
        });
        assert_eq!(read_message(&mut slow), ReadOutcome::Message(payload));
        assert_eq!(read_message(&mut slow), ReadOutcome::Eof);

        // 3. UTF-8 invalide de longueur connue → RecoverableError puis poursuite.
        let mut stream = Vec::new();
        stream.extend_from_slice(b"Content-Length: 4\r\n\r\n\xff\xfe\xfd\x80");
        stream.extend_from_slice(b"Content-Length: 2\r\n\r\n{}");
        let mut r = BufReader::new(std::io::Cursor::new(stream));
        assert!(matches!(
            read_message(&mut r),
            ReadOutcome::RecoverableError(_)
        ));
        assert_eq!(read_message(&mut r), ReadOutcome::Message("{}".to_string()));
        assert_eq!(read_message(&mut r), ReadOutcome::Eof);

        // 4. Trames irrécupérables : toutes classées Fatal.
        let oversized = format!("Content-Length: {}\r\n\r\n", MAX_LSP_MESSAGE_BYTES + 1);
        for raw in [
            "X-Other: 1\r\n\r\n{}".as_bytes(),
            b"Content-Length: abc\r\n\r\n{}",
            b"Content-Length: -1\r\n\r\n{}",
            b"Content-Length: +2\r\n\r\n{}",
            b"Content-Length: 2\r\nContent-Length: 2\r\n\r\n{}",
            b"pas-de-deux-points\r\n\r\n{}",
            b"Content-Length: 2\r\n",
            oversized.as_bytes(),
        ] {
            let mut r = BufReader::new(std::io::Cursor::new(raw));
            assert!(
                matches!(read_message(&mut r), ReadOutcome::Fatal(_)),
                "trame invalide aurait dû être Fatal : {:?}",
                String::from_utf8_lossy(raw)
            );
        }
    }

    #[test]
    fn handle_rejects_malformed_json_values_and_weird_ids_without_panic() {
        let mut st = LspState::default();
        for (payload, expected_id) in [
            (Value::Null, Value::Null),
            (json!([]), Value::Null),
            (json!([1, 2, 3]), Value::Null),
            (json!(42), Value::Null),
            (json!("texte"), Value::Null),
            (json!(true), Value::Null),
            (json!({}), Value::Null),
            (json!({"jsonrpc": "2.0", "id": 5, "method": 99}), json!(5)),
            (
                json!({"jsonrpc": "1.0", "id": "s", "method": "initialize"}),
                json!("s"),
            ),
            (
                json!({"jsonrpc": "2.0", "id": true, "method": "initialize"}),
                Value::Null,
            ),
            (
                json!({"jsonrpc": "2.0", "id": [1, 2], "method": "initialize"}),
                Value::Null,
            ),
            (
                json!({"jsonrpc": "2.0", "id": {"k": 1}, "method": "initialize"}),
                Value::Null,
            ),
        ] {
            let out = st.handle(&payload);
            assert_eq!(out.len(), 1, "{payload} -> {out:?}");
            assert_eq!(out[0]["error"]["code"], -32600, "{payload} -> {out:?}");
            assert_eq!(out[0]["id"], expected_id, "{payload} -> {out:?}");
        }
    }

    fn did_open_msg(uri: &str, text: &str) -> Value {
        json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {"textDocument": {"uri": uri, "text": text}}
        })
    }

    fn did_change_msg(uri: &str, text: &str) -> Value {
        json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didChange",
            "params": {"textDocument": {"uri": uri}, "contentChanges": [{"text": text}]}
        })
    }

    fn did_close_msg(uri: &str) -> Value {
        json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didClose",
            "params": {"textDocument": {"uri": uri}}
        })
    }

    /// Vérifie que `st.diagnostics` coïncide exactement avec une recompilation
    /// complète de tous les documents ouverts (oracle de référence).
    fn assert_diagnostics_match_oracle(st: &LspState, step: &str) {
        let overlays = st.virtual_files();
        assert_eq!(
            st.diagnostics.len(),
            st.docs.len(),
            "{step}: clés diagnostics != docs ouverts"
        );
        for (uri, text) in &st.docs {
            let (expected, _, _) = diagnostics_with_symbols(uri, text, overlays.clone());
            let actual = st
                .diagnostics
                .get(uri)
                .expect("diagnostics en cache pour document ouvert");
            assert_eq!(actual, &expected, "{step}: divergence pour {uri}");
        }
    }

    #[test]
    fn selective_refresh_skips_independent_documents_and_preserves_diagnostics() {
        let dir = format!("/tmp/opencode/lsp_sel_{}", std::process::id());
        let indep_uri = format!("file://{dir}/indep.ag");
        let lib_uri = format!("file://{dir}/lib.ag");
        let main_uri = format!("file://{dir}/main.ag");

        let mut st = initialized_state();
        // 1. Ouvre un document indépendant en erreur : 1 diagnostic conservé.
        let out = st.handle(&did_open_msg(
            &indep_uri,
            "karyam mukhyam() -> purnanka { mana x: purnanka = \"err\"; pratigaccha 0; }\n",
        ));
        assert_eq!(out.len(), 1);
        assert_eq!(st.compile_counts[&indep_uri], 1);
        assert_eq!(st.diagnostics[&indep_uri].len(), 1);

        // 2. Ouvre `lib.ag` et `main.ag` (qui importe `lib.ag`).
        let out = st.handle(&did_open_msg(
            &lib_uri,
            "karyam valeur() -> purnanka { pratigaccha 1; }\n",
        ));
        assert_eq!(out.len(), 1, "indep ne doit pas être recalculé : {out:?}");
        assert_eq!(st.compile_counts[&indep_uri], 1);

        let out = st.handle(&did_open_msg(
            &main_uri,
            "aayaata \"lib.ag\";\nkaryam mukhyam() -> purnanka { pratigaccha valeur(); }\n",
        ));
        assert_eq!(
            out.len(),
            1,
            "seul main est calculé à son ouverture : {out:?}"
        );
        assert_eq!(st.compile_counts[&indep_uri], 1);
        assert_eq!(st.compile_counts[&lib_uri], 1);
        assert_eq!(st.compile_counts[&main_uri], 1);
        assert_diagnostics_match_oracle(&st, "après ouverture initiale");

        // 3. Modifie `lib.ag` (casse le type de retour) : seuls `lib` et `main`
        //    sont recalculés ; `indep` garde son diagnostic sans être recompilé.
        let out = st.handle(&did_change_msg(
            &lib_uri,
            "karyam valeur() -> satyam { pratigaccha satyam; }\n",
        ));
        let uris: Vec<&str> = out
            .iter()
            .filter_map(|n| n["params"]["uri"].as_str())
            .collect();
        assert_eq!(uris, vec![lib_uri.as_str(), main_uri.as_str()]);
        assert_eq!(st.compile_counts[&indep_uri], 1);
        assert_eq!(st.compile_counts[&lib_uri], 2);
        assert_eq!(st.compile_counts[&main_uri], 2);
        assert_eq!(st.diagnostics[&indep_uri].len(), 1);
        assert!(!st.diagnostics[&main_uri].is_empty());
        assert_diagnostics_match_oracle(&st, "après édition de lib");

        // 4. Modifie `indep.ag` : ni `lib` ni `main` ne sont recalculés.
        let out = st.handle(&did_change_msg(
            &indep_uri,
            "karyam mukhyam() -> purnanka { pratigaccha 7; }\n",
        ));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0]["params"]["uri"], indep_uri);
        assert_eq!(st.compile_counts[&indep_uri], 2);
        assert_eq!(st.compile_counts[&lib_uri], 2);
        assert_eq!(st.compile_counts[&main_uri], 2);
        assert!(st.diagnostics[&indep_uri].is_empty());
        assert_diagnostics_match_oracle(&st, "après correction de indep");
    }

    #[test]
    fn selective_refresh_handles_transitive_imports_and_on_disk_intermediate() {
        let dir = std::env::temp_dir().join(format!("agnic-lsp-trans-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // `mid.ag` existe UNIQUEMENT sur disque (pas ouvert dans le LSP) et
        // importe `leaf.ag` ; `top.ag` importe `mid.ag` ; `other.ag` est indépendant.
        std::fs::write(
            dir.join("mid.ag"),
            "aayaata \"leaf.ag\";\nkaryam relai() -> purnanka { pratigaccha base(); }\n",
        )
        .unwrap();

        let top_uri = format!("file://{}/top.ag", dir.display());
        let leaf_uri = format!("file://{}/leaf.ag", dir.display());
        let other_uri = format!("file://{}/other.ag", dir.display());

        let mut st = initialized_state();
        st.handle(&did_open_msg(
            &other_uri,
            "karyam mukhyam() -> purnanka { pratigaccha 0; }\n",
        ));
        st.handle(&did_open_msg(
            &top_uri,
            "aayaata \"mid.ag\";\nkaryam mukhyam() -> purnanka { pratigaccha relai(); }\n",
        ));
        assert!(
            !st.diagnostics[&top_uri].is_empty(),
            "leaf absent -> top en erreur"
        );
        assert_eq!(st.compile_counts[&other_uri], 1);

        // L'ouverture de `leaf.ag` doit rafraîchir `top.ag` transitivement via
        // `mid.ag` sur disque, sans toucher `other.ag`.
        let out = st.handle(&did_open_msg(
            &leaf_uri,
            "karyam base() -> purnanka { pratigaccha 42; }\n",
        ));
        let uris: Vec<&str> = out
            .iter()
            .filter_map(|n| n["params"]["uri"].as_str())
            .collect();
        assert_eq!(uris, vec![leaf_uri.as_str(), top_uri.as_str()]);
        assert!(st.diagnostics[&top_uri].is_empty());
        assert_eq!(st.compile_counts[&other_uri], 1);
        assert_diagnostics_match_oracle(&st, "import transitif via disque");

        // Chaîne 3 niveaux entièrement ouverte : `a -> b -> c` + `other`.
        let a_uri = format!("file://{}/a.ag", dir.display());
        let b_uri = format!("file://{}/b.ag", dir.display());
        let c_uri = format!("file://{}/c.ag", dir.display());
        st.handle(&did_open_msg(
            &a_uri,
            "aayaata \"b.ag\";\nkaryam mukhyam() -> purnanka { pratigaccha fb(); }\n",
        ));
        st.handle(&did_open_msg(
            &b_uri,
            "aayaata \"c.ag\";\nkaryam fb() -> purnanka { pratigaccha fc(); }\n",
        ));
        let out = st.handle(&did_open_msg(
            &c_uri,
            "karyam fc() -> purnanka { pratigaccha 9; }\n",
        ));
        let uris: Vec<&str> = out
            .iter()
            .filter_map(|n| n["params"]["uri"].as_str())
            .collect();
        assert_eq!(uris, vec![c_uri.as_str(), a_uri.as_str(), b_uri.as_str()]);
        assert!(st.diagnostics[&a_uri].is_empty());
        assert_eq!(st.compile_counts[&other_uri], 1);
        assert_diagnostics_match_oracle(&st, "chaîne 3 niveaux ouverte");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn selective_refresh_document_ceases_to_import_another() {
        let dir = format!("/tmp/opencode/lsp_unimp_{}", std::process::id());
        let lib_uri = format!("file://{dir}/lib.ag");
        let main_uri = format!("file://{dir}/main.ag");

        let mut st = initialized_state();
        st.handle(&did_open_msg(
            &lib_uri,
            "global mana compteur: purnanka = 41;\n",
        ));
        st.handle(&did_open_msg(
            &main_uri,
            "aayaata \"lib.ag\";\nkaryam mukhyam() -> purnanka { pratigaccha compteur; }\n",
        ));
        assert!(st.diagnostics[&main_uri].is_empty());
        let before_main = st.compile_counts[&main_uri];

        // 1. `main` retire `aayaata "lib.ag";` mais garde `compteur` (erreur) :
        //    ses symboles/sources inter-fichiers obsolètes doivent être purgés.
        st.handle(&did_change_msg(
            &main_uri,
            "karyam mukhyam() -> purnanka { pratigaccha compteur; }\n",
        ));
        assert!(!st.diagnostics[&main_uri].is_empty());
        let def = st.definition(Some(&json!({
            "textDocument": {"uri": main_uri},
            "position": pos_of(
                "karyam mukhyam() -> purnanka { pratigaccha compteur; }\n",
                "compteur",
                0
            )
        })));
        assert!(
            def.is_null(),
            "après suppression de l'import, definition ne doit plus pointer dans lib : {def}"
        );
        assert_eq!(st.compile_counts[&main_uri], before_main + 1);

        // 2. `main` redevient valide sans import.
        st.handle(&did_change_msg(
            &main_uri,
            "karyam mukhyam() -> purnanka { pratigaccha 0; }\n",
        ));
        let main_after_unlink = st.compile_counts[&main_uri];

        // 3. Modifier `lib.ag` ne doit PLUS recompiler `main.ag`.
        let out = st.handle(&did_change_msg(
            &lib_uri,
            "global mana compteur: purnanka = 99;\n",
        ));
        assert_eq!(out.len(), 1, "seul lib doit être recalculé : {out:?}");
        assert_eq!(out[0]["params"]["uri"], lib_uri);
        assert_eq!(st.compile_counts[&main_uri], main_after_unlink);
        assert_diagnostics_match_oracle(&st, "après suppression d'import");
    }

    #[test]
    fn selective_refresh_did_close_refreshes_importers_only() {
        let dir = format!("/tmp/opencode/lsp_close_{}", std::process::id());
        let lib_uri = format!("file://{dir}/lib.ag");
        let main_uri = format!("file://{dir}/main.ag");
        let indep_uri = format!("file://{dir}/indep.ag");

        let mut st = initialized_state();
        st.handle(&did_open_msg(
            &indep_uri,
            "karyam mukhyam() -> purnanka { pratigaccha 1; }\n",
        ));
        st.handle(&did_open_msg(
            &lib_uri,
            "global mana compteur: purnanka = 5;\n",
        ));
        st.handle(&did_open_msg(
            &main_uri,
            "aayaata \"lib.ag\";\nkaryam mukhyam() -> purnanka { pratigaccha compteur; }\n",
        ));
        assert!(st.diagnostics[&main_uri].is_empty());
        assert_eq!(st.compile_counts[&indep_uri], 1);

        // Fermeture de `lib.ag` (absent du disque) : vide les diagnostics de
        // `lib.ag`, recalcule `main.ag` (qui passe en erreur et purge son cache
        // inter-fichiers), et ne touche pas `indep.ag`.
        let out = st.handle(&did_close_msg(&lib_uri));
        let uris: Vec<&str> = out
            .iter()
            .filter_map(|n| n["params"]["uri"].as_str())
            .collect();
        assert_eq!(uris, vec![lib_uri.as_str(), main_uri.as_str()]);
        assert!(
            out[0]["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(!st.diagnostics[&main_uri].is_empty());
        assert_eq!(st.compile_counts[&indep_uri], 1);
        assert!(
            st.symbols[&main_uri].is_empty(),
            "cache de symboles périmés non purgé après didClose"
        );
        assert_diagnostics_match_oracle(&st, "après didClose");
    }

    #[test]
    fn zero_symbol_compile_clears_stale_symbols_and_temp_edit_keeps_sources() {
        let dir = format!("/tmp/opencode/lsp_zero_{}", std::process::id());
        let lib_uri = format!("file://{dir}/lib.ag");
        let main_uri = format!("file://{dir}/main.ag");

        let mut st = initialized_state();
        // 1. Document valide avec symboles puis remplacé par un document valide
        //    ne produisant aucun symbole (uniquement une déclaration de struct).
        st.handle(&did_open_msg(
            &main_uri,
            "karyam mukhyam() -> purnanka { mana ancien = 1; pratigaccha ancien; }\n",
        ));
        assert!(!st.symbols[&main_uri].is_empty());
        st.handle(&did_change_msg(&main_uri, "rupam Vide { x: purnanka }\n"));
        assert!(st.diagnostics[&main_uri].is_empty());
        assert!(
            st.symbols[&main_uri].is_empty(),
            "symboles obsolètes conservés après compilation valide sans symbole : {:?}",
            st.symbols[&main_uri]
        );

        // 2. Import inter-fichiers suivi d'une erreur temporaire de saisie à
        //    imports inchangés : `doc_sources` ne doit pas être écrasé tant que
        //    les symboles précédents sont conservés, sinon les spans inter-fichiers
        //    deviennent non résolubles.
        st.handle(&did_open_msg(
            &lib_uri,
            "global mana compteur: purnanka = 7;\n",
        ));
        let valid_main = "aayaata \"lib.ag\";\n\
                          karyam mukhyam() -> purnanka {\n\
                              mana v = compteur;\n\
                              pratigaccha v;\n\
                          }\n";
        st.handle(&did_change_msg(&main_uri, valid_main));
        assert!(st.diagnostics[&main_uri].is_empty());

        let broken_main = "aayaata \"lib.ag\";\n\
                           karyam mukhyam() -> purnanka {\n\
                               mana v = compteur;\n\
                               mana incomplete =\n\
                           }\n";
        st.handle(&did_change_msg(&main_uri, broken_main));
        assert!(
            !st.diagnostics[&main_uri].is_empty(),
            "les diagnostics d'erreur de saisie doivent être mis à jour"
        );
        let def = st.definition(Some(&json!({
            "textDocument": {"uri": main_uri},
            "position": pos_of(broken_main, "compteur", 0)
        })));
        assert_eq!(
            def["uri"], lib_uri,
            "span inter-fichiers doit rester résoluble pendant une erreur temporaire : {def}"
        );
    }

    #[test]
    fn multi_document_session_matches_full_recompute_oracle() {
        let dir = format!("/tmp/opencode/lsp_oracle_{}", std::process::id());
        let a_uri = format!("file://{dir}/a.ag");
        let b_uri = format!("file://{dir}/b.ag");
        let c_uri = format!("file://{dir}/c.ag");
        let d_uri = format!("file://{dir}/d.ag");

        let mut st = initialized_state();
        st.handle(&did_open_msg(
            &d_uri,
            "karyam mukhyam() -> purnanka { pratigaccha 10; }\n",
        ));
        assert_diagnostics_match_oracle(&st, "step 1");

        st.handle(&did_open_msg(
            &a_uri,
            "aayaata \"b.ag\";\nkaryam mukhyam() -> purnanka { pratigaccha fb(); }\n",
        ));
        assert_diagnostics_match_oracle(&st, "step 2");

        // Erreur lexicale dans `b.ag` (chaîne non fermée) : dépendances inconnues.
        st.handle(&did_open_msg(
            &b_uri,
            "aayaata \"c.ag\";\nkaryam fb() -> purnanka { mana s = \"non fermee; pratigaccha fc(); }\n",
        ));
        assert_diagnostics_match_oracle(&st, "step 3");

        st.handle(&did_open_msg(
            &c_uri,
            "karyam fc() -> purnanka { pratigaccha 3; }\n",
        ));
        assert_diagnostics_match_oracle(&st, "step 4");

        // Correction de l'erreur lexicale dans `b.ag`.
        st.handle(&did_change_msg(
            &b_uri,
            "aayaata \"c.ag\";\nkaryam fb() -> purnanka { pratigaccha fc(); }\n",
        ));
        assert_diagnostics_match_oracle(&st, "step 5");

        // Modification de `c.ag` qui propage une erreur de type jusqu'à `a.ag`.
        st.handle(&did_change_msg(
            &c_uri,
            "karyam fc() -> satyam { pratigaccha satyam; }\n",
        ));
        assert_diagnostics_match_oracle(&st, "step 6");

        // `b.ag` cesse d'importer `c.ag`.
        st.handle(&did_change_msg(
            &b_uri,
            "karyam fb() -> purnanka { pratigaccha 99; }\n",
        ));
        assert_diagnostics_match_oracle(&st, "step 7");

        // Fermeture de `c.ag` puis de `b.ag`.
        st.handle(&did_close_msg(&c_uri));
        assert_diagnostics_match_oracle(&st, "step 8");
        st.handle(&did_close_msg(&b_uri));
        assert_diagnostics_match_oracle(&st, "step 9");
    }

    #[test]
    fn serve_loop_coalesces_queued_did_change_deterministically() {
        let uri = "file:///tmp/opencode/lsp_loop_coalesce.ag";
        let (tx, rx) = mpsc::sync_channel::<ReadOutcome>(32);
        let send_json = |v: Value| tx.send(ReadOutcome::Message(v.to_string())).unwrap();

        send_json(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"}));
        send_json(did_open_msg(
            uri,
            "karyam mukhyam() -> purnanka { pratigaccha 0; }\n",
        ));
        // Cinq `didChange` déjà en file : les 4 premiers invalides, le 5e valide.
        for i in 1..5 {
            send_json(did_change_msg(
                uri,
                &format!(
                    "karyam mukhyam() -> purnanka {{ mana x: purnanka = \"e{i}\"; pratigaccha 0; }}\n"
                ),
            ));
        }
        send_json(did_change_msg(
            uri,
            "karyam mukhyam() -> purnanka { mana final_val: purnanka = 42; pratigaccha final_val; }\n",
        ));
        send_json(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "textDocument/hover",
            "params": {"textDocument": {"uri": uri}, "position": {"line": 0, "character": 38}}
        }));
        send_json(json!({"jsonrpc": "2.0", "id": 3, "method": "shutdown"}));
        send_json(json!({"jsonrpc": "2.0", "method": "exit"}));
        drop(tx);

        let mut out_bytes = Vec::new();
        let mut err_bytes = Vec::new();
        let code = serve_loop(rx, &mut out_bytes, &mut err_bytes);
        assert_eq!(code, 0);
        assert!(
            err_bytes.is_empty(),
            "stderr inattendu : {}",
            String::from_utf8_lossy(&err_bytes)
        );

        let mut reader = BufReader::new(std::io::Cursor::new(out_bytes));
        let mut messages = Vec::new();
        while let ReadOutcome::Message(raw) = read_message(&mut reader) {
            messages.push(serde_json::from_str::<Value>(&raw).unwrap());
        }
        let diag_notifs: Vec<&Value> = messages
            .iter()
            .filter(|m| {
                m.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics")
            })
            .collect();
        // Exactement 2 notifications : 1 pour didOpen, 1 seule pour les 5 didChange coalescés.
        assert_eq!(
            diag_notifs.len(),
            2,
            "les 5 didChange auraient dû être coalescés en 1 publication : {diag_notifs:?}"
        );
        assert!(
            diag_notifs[1]["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        let hover = messages
            .iter()
            .find(|m| m.get("id") == Some(&json!(2)))
            .unwrap();
        assert!(
            hover["result"]["contents"]["value"]
                .as_str()
                .unwrap_or("")
                .contains("final_val"),
            "{hover}"
        );

        // Vérification directe des chemins RecoverableError puis Fatal dans serve_loop.
        let (tx2, rx2) = mpsc::sync_channel::<ReadOutcome>(8);
        tx2.send(ReadOutcome::RecoverableError("utf8 invalide".to_string()))
            .unwrap();
        tx2.send(ReadOutcome::Fatal("Content-Length absent".to_string()))
            .unwrap();
        drop(tx2);
        let mut out2 = Vec::new();
        let mut err2 = Vec::new();
        let code2 = serve_loop(rx2, &mut out2, &mut err2);
        assert_eq!(code2, 1);
        assert!(
            String::from_utf8_lossy(&err2).contains("Content-Length absent"),
            "{}",
            String::from_utf8_lossy(&err2)
        );
        let mut r2 = BufReader::new(std::io::Cursor::new(out2));
        let ReadOutcome::Message(m1) = read_message(&mut r2) else {
            panic!("réponse -32700 attendue pour RecoverableError");
        };
        let ReadOutcome::Message(m2) = read_message(&mut r2) else {
            panic!("réponse -32700 attendue pour Fatal");
        };
        assert_eq!(
            serde_json::from_str::<Value>(&m1).unwrap()["error"]["code"],
            -32700
        );
        assert_eq!(
            serde_json::from_str::<Value>(&m2).unwrap()["error"]["code"],
            -32700
        );
    }
}
