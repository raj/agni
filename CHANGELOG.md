# Journal des modifications

Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/).
Chaque version est une occasion d'annonce (voir `TODO.md`, Phase 9).

## [Non publié]

### Ajouté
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
