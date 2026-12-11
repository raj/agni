# PLAN_P2R — Serveur LSP `agnic lsp` branché sur le compilateur (vague 1)

Item P2 du TODO (ligne 207 / Phase 7 ligne 361) : remplacer les
réponses codées en dur (`lsp/mukhyam.ag`, `initialize`/`hover`/
`completion` statiques, `diagnostics: []`) par le vrai frontend Agni,
en Rust dans `agnic` lui-même.

## Décisions

- **D1. Transport.** JSON-RPC 2.0 sur stdio, framing `Content-Length`
  (en-têtes `Content-Type` ignorés), JSON via `serde_json` (ajouté aux
  dépendances, résolution hors ligne depuis le cache local). Aucune
  sortie hors framing sur stdout.
- **D2. Cycle de vie.** `initialize` → capacités (`textDocumentSync`
  complet = 1, `completionProvider` (déclencheurs `.` et `:`),
  `hoverProvider`, `definitionProvider`) ; `initialized` ignoré ;
  `shutdown` → `result: null` + drapeau ; `exit` → code 0 si
  `shutdown` reçu, 1 sinon (spécification LSP). Requête inconnue →
  erreur `-32601`.
- **D3. Documents & diagnostics.** `didOpen`/`didChange` (sync
  complète : dernier `contentChanges[].text`) stockent le texte par
  URI puis publient `textDocument/publishDiagnostics` calculé par le
  vrai `frontend_str` (imports résolus depuis le répertoire de
  l'URI) : span du premier label → plage LSP (lignes et colonnes en
  unités UTF-16), message débarrassé de la position redondante comme
  le rendu terminal. Sans span exploitable : (0,0)–(0,1).
  `didClose` vide les diagnostics et oublie le document.
- **D4. Hover / définition / complétion sur le document ouvert.**
  Mot sous le curseur (positions LSP ↔ offsets octets, UTF-16) :
  hover = documentation des mots-clés bilingues (table historique du
  prototype) ou signature de la déclaration du document portant ce
  nom (AST parsé, fonctions/structures/`जाति`) ; définition =
  déclaration cherchée par motifs textuels (`karyam|rupam|jati|const
  <nom>`) avec repli AST ; complétion = mots-clés + déclarations du
  document, ou méthodes de tableau après `.`.
- **D5. Borne de vague.** Pas de modification incrémentale
  (plages de `didChange`), pas de références/signatures d'appel
  typées au curseur (hover par nom seulement), pas de décodage
  `%XX` des URI. Le prototype Agni `lsp/mukhyam.ag` reste en place
  (dogfooding) ; `agnic lsp` est le serveur branché.

## Étapes

- [ ] Plan (ce commit).
- [x] `src/lsp.rs` : framing, boucle, état des documents, handlers
  (initialize/shutdown/exit/didOpen/didChange/didClose/diagnostics/
  hover/definition/completion), conversions de positions UTF-16 ;
  `src/diag.rs` : exposer le nettoyage de position pour réemploi ;
  `agnic lsp` dans le CLI ; dépendance `serde_json`.
- [x] Tests : unitaires du handler (diagnostics réel sur source
  invalide puis corrigée, hover mot-clé et déclaration, définition,
  complétion après `.`) ; test CLI spawnant `agnic lsp`
  (initialize → didOpen → complétion → shutdown → exit, code 0).
- [x] Docs : § LSP de la référence, TODO ligne 207/361, bilan.

## Bilan

> **Bilan LSP vague 1 (rempli en clôture, commit de base `f02cc33`).**
>
> - **Tests unitaires** : 293 → 300 (+7 dans `lsp`), **tests CLI** : 10 → 11 (session framée complète de bout en bout).
> - **Livré** : `agnic lsp` JSON-RPC sur stdio (`serde_json`) — initialize/shutdown/exit conformes, didOpen/didChange/didClose avec publishDiagnostics réel (frontend_str, plages UTF-16), hover mots-clés bilingues + signatures de déclarations, définition par motif, complétion mots-clés/déclarations/méthodes après `.`.
> - **Inattendus** : aucun écart de périmètre ; `strip_trailing_position` de `diag.rs` promue publique pour réemploi (même nettoyage de message que le rendu terminal). Vérifié à la main : `exit` sans `shutdown` → code 1.
> - **Reste** : sync incrémentale, hover typé au curseur (types/racines exportés), find references, refactoring, décodage `%XX` des URI.
