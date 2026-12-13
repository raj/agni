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

### Ajouté (revue de code du 13 décembre 2026)
- Limite de profondeur de syntaxe (`MAX_NESTING_DEPTH` = 1024, `src/parser.rs`) : un source trop imbriqué (1 100 parenthèses, autant de `+`) rend une erreur de syntaxe au lieu de faire déborder la pile du compilateur ou du serveur LSP.
- Pile du compilateur exposée par la bibliothèque : `agni::compiler::run_on_compiler_stack`, `COMPILER_STACK_SIZE`, `on_compiler_stack`, `mark_on_compiler_stack`. Les points d'entrée (`frontend_str`, `compile_to_ir`, `Compiler::*`) s'exécutent sur une pile de 512 Mio depuis un thread quelconque, en transportant l'état des diagnostics vers le thread appelant.
- Verrou d'intégrité `agni.lock` pour `agnic fetch` : commit résolu de chaque import versionné distant (JSON déterministe, à committer), refus d'un tag qui a bougé, option `--update-lock`, avertissement pour une dépendance distante déclarée hors du fichier racine.
- Tests : trames LSP malformées (`tests/lsp_framing.rs`), `agnic fetch` distant avec un faux `git` (`tests/fetch_remote.rs`), `agnic format` atomique (`tests/cli_format.rs`), playground (`playground/test_server.py`) ; CI : build + smoke Docker, équivalence du lexer auto-hébergé, playground, `SHA256SUMS` des releases, audit hebdomadaire `cargo audit`, Dependabot pour `cargo` et `docker`.
- `--shared` : une fonction `export` appelée depuis un thread de l'hôte C initialise le runtime pour ce thread (globales initialisées, pile de données rendue à la sortie du thread).
- Runtime : un débordement de la pile d'appels (récursion trop profonde) se termine par un message Agni et le code 1 — plus de SIGSEGV avec image mémoire.
- Langage : `परीक्ष` sur une valeur de type d'index (`u32 in conteneur`) ; fermeture `>>` d'arguments de type scindée devant une référence relative (`Holder<T&<u32 in pool>>`) ; une référence relative sur un paramètre de type (`rupam H<T> { r: T&<u32 in pool> }`) et l'inférence de son pointé.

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

### Corrigé (revue de code du 13 décembre 2026)
- **Sûreté mémoire (typeur)** — trois programmes invalides étaient acceptés :
  - type d'index `T in conteneur` : la borne doit être prouvée pour le conteneur *réellement passé* à l'appel (une homonymie ne suffit plus) ; le conteneur doit être un paramètre de la même signature, déclaré avant, et indexable ; la preuve d'un paramètre de type d'index est un fait de flot, invalidé comme les autres (appel, réaffectation, rétrécissement) au lieu d'une propriété du type valable à jamais ;
  - raffinements de flot : une comparaison située **avant** un effet de bord de la même condition (`i < a.dairghyam() && a.pop() >= 0`, `b.r != null && vide(&b) == 0`) ne prouve plus rien après celui-ci ;
  - références relatives à pool : la longueur courante du pool est contrôlée à **chaque** déréférencement (un offset périmé après réassignation du pool lisait ou écrivait hors de son stockage).
- **Sûreté mémoire (layout)** — `align(N)` : le type LLVM reproduit l'agencement du modèle de layout (bourrages intermédiaires) ; `sizeof`, `offsetof`, les accès aux champs et les copies coïncident (48 octets étaient copiés dans un alloca de 32 à l'attente d'une tâche). Alignement plafonné à 4096 (au-delà, `opt` était tué et `llc` plantait) ; élément aligné à plus de 8 octets refusé dans un tableau borné ou une zone de payload.
- **Compilateur** : `match` sur un type d'index (`unreachable!`), arité fautive d'une file typée (index hors bornes en monomorphisation), collision de symbole `export` (`namespace agni; export fn init()` publiait `agni_init`), plus de 128 globales (panique au démarrage → erreur de compilation).
- **Génériques** : deux instanciations ne différant que par `const` sont distinctes ; `RelRef`/`Index`/`Vidhi` substitués et unifiés (résolveur, monomorphisation).
- **Unicode** : NFC décompose complètement avant de composer — `क़` précomposé et `क` + nukta donnent le même jeton ; réordonnancement des marques en O(n log n) (50 000 marques : 4 s → 7 ms) ; ligatures repliées par le runtime comme par le lexer.
- **Littéraux** : un flottant hors des `double` (`1e9999`) est refusé (il valait `inf` en silence) ; littéral caractère vide ou contenant un saut de ligne brut refusé ; `\xNN` documenté comme point de code U+00NN.
- **Diagnostics** : plus de `{:?}` interne (`attendu RParen`, dump `Span { … }` pour une cible d'assignation) ; annotation sur le jeton ou la cible en cause ; `agnic format` conserve la cause `io` de ses erreurs ; déduplication des avertissements en O(log n) ; plus de tranche hors bornes dans `strip_trailing_position`.
- **Performances** : chaîne d'imports en O(N), alias de types bornés (expansion exponentielle : 7,7 s pour 600 octets), chaîne de structures en O(N) (5 000 structures : 23 s → 0,02 s), mots-clés indexés.
- **Runtime** : `os_run` ne bloque plus l'enfant d'un `fork` multithreadé (`execve` seul entre `fork` et `exec`, recherche dans le PATH chez le parent) ; message de panique par `write(2)` sans verrou stdio ; installation du gestionnaire de garde sans fenêtre de course.
- **Cache `agnic run`** : clé étendue aux versions de `gcc`/`llc`/`opt`, à la cible et à l'empreinte du compilateur (un compilateur corrigé resservait l'ancien binaire) ; répertoire de cache ramené à `0700`.
- **LSP** : cadrage JSON-RPC borné (en-tête ≤ 64 Kio, corps ≤ 4 Mio, lecture par morceaux), erreur `-32700` au lieu d'une sortie silencieuse, coalescence des `didChange` et recalcul limité aux documents impactés (et leurs importeurs).
- **Playground** : environnement du programme soumis réduit à une liste blanche (plus de secret du serveur lisible par `os_env`), corps lu avant de prendre un slot de compilation, `Origin` comparé en entier.

## [0.2.0]

### Ajouté
- Chaîne de compilation complète : lexer (normalisation NFC, chiffres devanāgarī), parser, typechecker (racines, références optionnelles `T?`, typage sensible au flux, `guard`, `defer`, UFCS, `extern fn`), codegen LLVM et runtime C sur Data Stacks.
- Familles de tableaux `T[k]`, `T[]`, `T[..k]`, `T[..]`, `T[>..]`, `T[>..<]`, `u8[varint]`, tranches `T[:]`.
- Concurrence structurée : tâches `असमकालिक`, canaux `नाडी` et files typées `नाडी[T]`.
- 14 modules de bibliothèque standard (`std/`), vrai serveur LSP (`agnic lsp`), `agnic format`, `agnic fetch`, tutoriel et benchmarks comparatifs.
