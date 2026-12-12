# Journal des modifications

Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/).
Chaque version est une occasion d'annonce (voir `TODO.md`, Phase 9).

## [Non publié]

### Ajouté
- Langage & compilateur : références auto-relatives aux champs (`T&<u32>` sans pool), `T[varint]` généralisé à tout élément plat, `extern fn` avec agrégats plats (`रूपम्`, `T[k]`) par valeur, typage sensible au flux étendu (propositions composées `&&`/`||`/`!`, lieux avec indice, scrutinee de `परीक्ष`), poignées `प्रतिज्ञा` en conteneurs locaux (champ, payload, tableau fixe), littéral `null` dans les tableaux typés.
- Unicode : NFD au lexing (`normalize_nfd`), renormalisation NFC/NFD à l'exécution (builtins `unicode_nfc`/`unicode_nfd`, tables générées `runtime/unicode_decomp.h`), casse Unicode dans `std/vakya.ag` (`string_to_lower`/`string_to_upper`, `string_nfd`/`string_nfc`).
- Traces d'exécution par cadre Agni : pile fantôme TLS, localisation `fichier:ligne:colonne` par cadre dans les panics.
- Bibliothèque standard : pretty-print JSON (`json_stringify_pretty`) et module dédié `std/exception.ag` (helpers `Option`/`Result`, patron `return … from`).
- Outillage : reflow intra-ligne de `agnic format`, LSP multi-documents avec overlays et rafraîchissement des importeurs ouverts.
- CI macOS et Windows, publication automatique des releases précompilées (Linux/macOS/Windows) sur les tags `v*`.
- Image Docker `agni` (`agnic` + `llc` + `gcc` + `std/`).
- Grammaire Tree-sitter (`editors/tree-sitter-agni/`) pour Neovim, Helix et Zed.
- Fichier `LICENSE` (MIT) et champ `license` dans `Cargo.toml`.
- Recherche de `std/` à côté de l'exécutable `agnic` (archives de release autonomes, sans `AGNI_STD_DIR` obligatoire).

## [0.2.0]

### Ajouté
- Chaîne de compilation complète : lexer (normalisation NFC, chiffres devanāgarī), parser, typechecker (racines, références optionnelles `T?`, typage sensible au flux, `guard`, `defer`, UFCS, `extern fn`), codegen LLVM et runtime C sur Data Stacks.
- Familles de tableaux `T[k]`, `T[]`, `T[..k]`, `T[..]`, `T[>..]`, `T[>..<]`, `u8[varint]`, tranches `T[:]`.
- Concurrence structurée : tâches `असमकालिक`, canaux `नाडी` et files typées `नाडी[T]`.
- 14 modules de bibliothèque standard (`std/`), vrai serveur LSP (`agnic lsp`), `agnic format`, `agnic fetch`, tutoriel et benchmarks comparatifs.
