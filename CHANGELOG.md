# Journal des modifications

Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/).
Chaque version est une occasion d'annonce (voir `TODO.md`, Phase 9).

## [Non publié]

### Ajouté
- Langage & compilateur : références auto-relatives aux champs (`T&<u32>` sans pool), `T[varint]` généralisé à tout élément plat, typage sensible au flux étendu (propositions composées `&&`/`||`/`!`, lieux avec indice, scrutinee de `परीक्ष`), poignées `प्रतिज्ञा` en conteneurs locaux (champ, payload, tableau fixe), littéral `null` dans les tableaux typés.
- Unicode : NFD au lexing (`normalize_nfd`), renormalisation NFC/NFD à l'exécution (builtins `unicode_nfc`/`unicode_nfd`, tables générées `runtime/unicode_decomp.h`), casse Unicode dans `std/vakya.ag` (`string_to_lower`/`string_to_upper`, `string_nfd`/`string_nfc`).
- Traces d'exécution par cadre Agni en mode debug (`--debug` ou `-O 0`) : pile fantôme TLS, localisation `fichier:ligne:colonne` par cadre dans les panics.
- Bibliothèque standard : pretty-print JSON (`json_stringify_pretty`) et module dédié `std/exception.ag` (helpers `Option`/`Result`, patron `return … from`).
- Outillage : LSP multi-documents avec overlays et rafraîchissement des importeurs ouverts.
- CI Linux et macOS, publication automatique des releases précompilées (Linux/macOS) sur les tags `v*` ; Windows reste en build seul (runtime C non porté).

### Retiré
- Reflow intra-ligne de `agnic format` : il cassait du code valide (`as!` → `as !`, `1.5e-2` → `1.5e - 2`, marques combinantes scindées, `x: ::T` → `x:::T`) et altérait les chaînes multi-lignes. Le formateur revient au formatage par lignes ; un test garantit qu'il ne change jamais le verdict de compilation du corpus.
- `extern fn` d'agrégats par valeur : l'ABI C n'était pas respectée (vérifié contre `gcc` : `{ i32, i32 }` reçu avec `b = 0`, plantage au retour de 24 octets). Restent admis les scalaires, `T&` et `वाक्यम्` en paramètre.

### Corrigé
- Marqueurs de trace Agni émis en mode debug seulement : en mode optimisé, ils ralentissaient les benchmarks de 1,4× à 2,9× (jusqu'à 10× sur une boucle d'appels).
- Trace par cadre : la pile fantôme n'est plus vidée au retour d'une récursion de plus de 1024 cadres, et les fonctions monomorphisées portent bien leur position.
- `agnic format` conserve les espaces finaux de la ligne d'ouverture d'une chaîne multi-lignes (ils font partie de la chaîne).
- `lsp/mukhyam.ag` recompile (cassé par l'interdiction de copie implicite).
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
