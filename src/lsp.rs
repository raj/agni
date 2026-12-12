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
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write, stdin, stdout};
use std::path::PathBuf;

/// État du serveur : textes ouverts par URI, drapeau `shutdown`.
#[derive(Default)]
pub struct LspState {
    docs: HashMap<String, String>,
    /// Dernier programme complet vérifié par document (imports compris,
    /// overlays inclus) : sert à la complétion sur du texte incomplet
    /// (`p.`, `ns::`) que `parse_only` ne peut pas analyser.
    programs: HashMap<String, Program>,
    /// Registre de sources figé juste après la vérification de chaque
    /// document : les spans des symboles en cache n'y sont valides que
    /// jusqu'à la compilation du document suivant.
    doc_sources: HashMap<String, Vec<(String, String)>>,
    initialized: bool,
    /// Symboles du typeur par document (types inférés / racines exportés,
    /// vague P2) : remplis à chaque diagnostic calculé, consommés par
    /// hover/définition/références/rename/complétion.
    symbols: HashMap<String, Vec<SymbolInfo>>,
    shutdown: bool,
}

/// Boucle principale : lit les messages framés jusqu'à `exit` ou EOF.
/// Renvoie le code de sortie (0 si `shutdown` a précédé `exit`/EOF).
pub fn serve() -> i32 {
    let stdin = stdin();
    let mut input = BufReader::new(stdin.lock());
    let mut output = stdout().lock();
    let mut state = LspState::default();
    loop {
        let Some(raw) = read_message(&mut input) else {
            return if state.shutdown { 0 } else { 1 };
        };
        let msg: Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => {
                let _ = write_message(
                    &mut output,
                    &json!({"jsonrpc": "2.0", "id": null,
                            "error": {"code": -32700, "message": "JSON invalide"}}),
                );
                continue;
            }
        };
        if msg.get("method").and_then(Value::as_str) == Some("exit") {
            return if state.shutdown { 0 } else { 1 };
        }
        for response in state.handle(&msg) {
            if write_message(&mut output, &response).is_err() {
                return 1;
            }
        }
    }
}

/// Lit un message framé (`Content-Length`) ; `None` sur EOF propre.
fn read_message<R: BufRead>(input: &mut R) -> Option<String> {
    let mut len: Option<usize> = None;
    let mut header_bytes = 0usize;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        header_bytes += line.len();
        if header_bytes > 64 * 1024 {
            return None;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':')
            && name.trim().eq_ignore_ascii_case("Content-Length")
        {
            len = value.trim().parse().ok();
        }
    }
    const MAX_LSP_MESSAGE_BYTES: usize = 64 * 1024 * 1024;
    let len = len?;
    if len > MAX_LSP_MESSAGE_BYTES {
        return None;
    }
    let mut buf = vec![0u8; len];
    input.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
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
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let id = msg.get("id").cloned();
        let params = msg.get("params");
        let respond = |result: Value| -> Vec<Value> {
            match &id {
                Some(id) => vec![json!({"jsonrpc": "2.0", "id": id, "result": result})],
                None => Vec::new(),
            }
        };
        if self.shutdown && id.is_some() {
            return vec![
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32600, "message": "requête après shutdown"}}),
            ];
        }
        if !self.initialized && method != "initialize" && id.is_some() {
            return vec![
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32002, "message": "serveur non initialisé"}}),
            ];
        }
        match method {
            "initialize" => {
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
                    self.docs.insert(uri.clone(), text.clone());
                    // Multi-documents : l'ouverture peut changer les
                    // diagnostics des autres documents ouverts l'importe.
                    return self.refresh_all_diagnostics();
                }
                Vec::new()
            }
            "textDocument/didChange" => {
                let uri = params
                    .and_then(|p| p.get("textDocument"))
                    .and_then(|t| t.get("uri"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let Some(uri) = uri else {
                    return Vec::new();
                };
                // Changements appliqués séquentiellement (les positions
                // de chaque changement visent le texte produit par le
                // précédent) ; sans `range`, remplacement complet.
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
                    self.docs.insert(uri.clone(), text.clone());
                    // Rafraîchit aussi les documents qui importent celui-ci.
                    self.refresh_all_diagnostics()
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
                        self.docs.remove(&uri);
                        self.symbols.remove(&uri);
                        self.programs.remove(&uri);
                        self.doc_sources.remove(&uri);
                        let mut out = vec![json!({
                            "jsonrpc": "2.0",
                            "method": "textDocument/publishDiagnostics",
                            "params": {"uri": uri, "diagnostics": []}
                        })];
                        // Les importeurs relisent le disque : diagnostics à jour.
                        out.extend(self.refresh_all_diagnostics());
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

    fn doc_at(&self, params: Option<&Value>) -> Option<(String, String, usize)> {
        // (uri, texte, offset curseur) d'une demande portant une position.
        let td = params?.get("textDocument")?;
        let uri = td.get("uri")?.as_str()?.to_string();
        let text = self.docs.get(&uri)?.clone();
        let pos = params?.get("position")?;
        let line = pos.get("line")?.as_u64()? as usize;
        let character = pos.get("character")?.as_u64()? as usize;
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
            let canonical = std::fs::canonicalize(&path).unwrap_or(path);
            map.insert(canonical, text.clone());
        }
        map
    }

    /// Recalcule les diagnostics de tous les documents ouverts (l'édition
    /// d'un module change les diagnostics de ses importeurs ouverts).
    /// En cas d'erreur temporaire de saisie, les symboles précédents du
    /// document sont conservés pour la complétion.
    fn refresh_all_diagnostics(&mut self) -> Vec<Value> {
        let uris: Vec<String> = self.docs.keys().cloned().collect();
        let overlays = self.virtual_files();
        let mut out = Vec::new();
        for uri in uris {
            let text = self.docs[&uri].clone();
            let (notif, syms, program) =
                diagnostics_notification_with_symbols(&uri, &text, overlays.clone());
            // Figer le registre de sources de CETTE compilation : la
            // suivante l'écrase (`diag::reset`), et les spans en cache
            // doivent rester résolubles par document.
            self.doc_sources
                .insert(uri.clone(), crate::diag::sources_snapshot());
            if let Some(program) = program {
                self.programs.insert(uri.clone(), program);
            }
            if !syms.is_empty() || !self.symbols.contains_key(&uri) {
                self.symbols.insert(uri, syms);
            }
            out.push(notif);
        }
        out
    }

    fn symbols_for(&mut self, uri: &str, text: &str) -> Vec<SymbolInfo> {
        if let Some(syms) = self.symbols.get(uri) {
            return syms.clone();
        }
        let (_, syms, program) =
            diagnostics_notification_with_symbols(uri, text, self.virtual_files());
        self.doc_sources
            .insert(uri.to_string(), crate::diag::sources_snapshot());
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
    /// groupe du typeur (même déclaration, même portée). Refusé (null) pour
    /// les déclarations sans span source (paramètres, motifs) plutôt que de
    /// renommer textuellement au risque de toucher une homonyme.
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
                p.get("line").and_then(Value::as_u64).unwrap_or(0) as usize,
                p.get("character").and_then(Value::as_u64).unwrap_or(0) as usize,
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
    let mut out = String::with_capacity(text.len() + new_text.len());
    out.push_str(&text[..start]);
    out.push_str(new_text);
    out.push_str(&text[end..]);
    out
}

/// Toutes les occurrences complètes (plages octet) d'un mot dans le texte.
fn word_occurrences(text: &str, word: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (start, _) in text.char_indices() {
        if !is_word_char(text[start..].chars().next().unwrap()) {
            continue;
        }
        // Frontière gauche : un mot ne commence pas au milieu d'un autre
        // (`a` dans `mana` ne doit pas valoir pour la variable `a`).
        if text[..start].chars().last().is_some_and(is_word_char) {
            continue;
        }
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
            None => path,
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

/// Notification `publishDiagnostics` calculée par le vrai frontend, avec
/// les symboles du typeur (types inférés / racines) pour les requêtes LSP.
/// Sur document en erreur, les symboles sont vides (repli textuel).
fn diagnostics_notification_with_symbols(
    uri: &str,
    text: &str,
    overlays: HashMap<PathBuf, String>,
) -> (Value, Vec<SymbolInfo>, Option<Program>) {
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
        Ok((program, symbols, _bounds)) => (Vec::new(), symbols, Some(program)),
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
                    let (el, ec) = byte_to_pos(text, span.end.max(span.start + 1));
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
    (
        json!({
            "jsonrpc": "2.0",
            "method": "textDocument/publishDiagnostics",
            "params": {"uri": uri, "diagnostics": diagnostics}
        }),
        symbols,
        program,
    )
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
        let raw = read_message(&mut reader).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), msg);
        assert!(read_message(&mut reader).is_none());
    }

    #[test]
    fn diagnostics_follow_open_and_change() {
        let uri = "file:///tmp/opencode/lsp_diag.ag";
        let bad = "karyam mukhyam() -> purnanka { mana x: purnanka = \"hi\"; pratigaccha 0; }\n";
        let mut st = LspState::default();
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
        let mut st = LspState::default();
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
        let mut st = state_with(uri, text0);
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
        let mut st = LspState::default();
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
}
