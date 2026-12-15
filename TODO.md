# 🔥 Feuille de route vers la production : Agni (अग्नि)

Ce document répertorie l'ensemble des chantiers nécessaires pour faire évoluer **Agni** (`agnic` v0.2.0) vers un langage de programmation **robuste, sûr, performant et prêt pour la production**, à parité technique et ergonomique avec le langage [**Goose**](https://aardappel.github.io/goose/) (créé par Wouter van Oortmerssen).

---

## 📌 Sommaire
1. [État des lieux : Agni actuel vs Goose](#état-des-lieux--agni-actuel-vs-goose)
2. [🎯 Priorités](#priorités)
3. [Phase 1 : Frontend, Syntaxe & Diagnostics](#phase-1--frontend-syntaxe--diagnostics)
4. [Phase 2 : Système de Types Statique, Références & Généricité](#phase-2--système-de-types-statique-références--généricité)
5. [Phase 3 : Modèle de Mémoire & Runtime (Style Goose : Data Stacks)](#phase-3--modèle-de-mémoire--runtime-style-goose--data-stacks)
6. [Phase 4 : Concurrence Structurée & Modèle Shared-Nothing](#phase-4--concurrence-structurée--modèle-shared-nothing)
7. [Phase 5 : Backend LLVM, Interopérabilité C & Exécution Rapide](#phase-5--backend-llvm-interopérabilité-c--exécution-rapide)
8. [Phase 6 : Bibliothèque Standard (*Mūla* / मूल)](#phase-6--bibliothèque-standard-mūla--मूल)
9. [Phase 7 : Outillage Développeur (DX)](#phase-7--outillage-développeur-dx)
10. [Phase 8 : Qualité, Fuzzing, Benchmarks & CI/CD](#phase-8--qualité-fuzzing-benchmarks--cicd)
11. [Phase 9 : Lancement public & Communauté](#phase-9--lancement-public--communauté)
12. [Phase 10 : Auto-hébergement (`agnic` écrit en Agni)](#phase-10--auto-hébergement-agnic-écrit-en-agni)

---

## 📊 État des lieux : Agni actuel vs Goose

| Domaine | État actuel d'Agni | Niveau Goose cible |
| :--- | :--- | :--- |
| **Piles de données** | 1 pile commune par thread (réserve virtuelle de 1 Gio, `mmap` à pages demandées, page de garde, sans repli tas) + une pile dédiée par variable croissante (`T[>..]`/`T[>..<]`) et par champ croissant de `root rupam` ; plus aucun `malloc` dans le runtime (tâches, canaux, files, environnements et lecture de ligne en `mmap`) | $N$ piles par thread assignées statiquement, réservations virtuelles multi-Go à la demande, **0 `malloc` dans le runtime** |
| **Disposition mémoire** | Empaquetage **plat et contigu** en ligne (éléments de `श्रेणी`, champs de `रूपम्`, payloads de `जाति` et captures `असमकालिक` sans créneaux `i64`) ; longueurs `u8[varint]` en ligne | Stockage **plat et contigu sans pointeurs cachés**, éléments empaquetés à leur taille réelle |
| **Tableaux & tranches** | Famille complète : `T[k]`, `T[]`, `T[..k]`, `T[..]`, `T[>..]` (= `श्रेणी[T]`, croissant uniquement), `T[>..<]` (croissant-rétrécissant) et tranches zéro-copie `T[:]` | Famille complète (`T[k]`, `T[]`, `T[..k]`, `T[..]`, `T[>..]`, `T[>..<]`) + tranches zéro-copie `T[:]` |
| **Références & durées de vie** | `T&`, `const T&`, `.=`, `.==`, déréférencement transparent, inférence racines / dépôts / droits d'écriture (§9.5, substitution au site d'appel), diagnostics racine ↔ destination (P2 vague 1), références optionnelles `T?` à coût nul, typage sensible au flux étendu aux champs purs, indices, motifs `परीक्ष` et propositions composées, références relatives `T&<u32>` de pool et auto-relatives aux champs (P2/P3) ; reste l'aliasing inter-références | Références transparentes `T&`, `.=`, optionnels `T?`, inférence globale de racines/stores, références relatives `T&<u32>` |
| **Types scalaires & mutabilité** | `i8..u64`, `f32`, `f64`, `satyam`, `vakyam`, `varint` (scalaire non signé + `u8[varint]`) ; `मान` immuable / `परिवर्त्य` mutable ; stockage compact inline `varint` restant (P3) | `i8..i64`, `u8..u64`, `f32`, `f64`, `varint`, `bool` ; `मान` immuable vs mutable explicite (`परिवर्त्य`) |
| **Enums & sérialisation** | `जाति` en ligne à taille fixe (tag `i64` + payload max) ; `Json` récursif sans tas dans `std/json.ag` (parseur, sérialiseur compact et pretty-print), sérialisation `validate` livrée ; restent les enums variables `Jati..` et le stockage inline | Enums en mode **fixe** et **variable (`Jati..`)**, `u8[varint]` inline, sérialisation brute + `validate` |
| **Contrôle de flux & erreurs** | Langage à expressions (blocs, `यदि`, `परीक्ष`), `for` + intervalles, `assert`, `guard`, `defer`, `return ... from` et BCE livrés | Orienté **expressions**, `for`, `defer`, `guard`, `assert` (BCE), typage sensible au flux, `return ... from` |
| **Généricité & métaprog.** | Monomorphisation `<T>` complète, traits `धर्म`/`साधयति`, UFCS, `const if`/`const for`, HOF `vidhi`, `case fn`, types d'index + `checkfree`/BCE | Monomorphisation `<T>`, `const if` / `const for`, fonctions d'ordre supérieur inlinées, UFCS, `case fn`, `checkfree` + types d'index |
| **Concurrence** | Tâches structurées + canal `नाडी` i64 + **files typées `नाडी[T]` livrées**, tâches typées `प्रतिज्ञा<T>` (poignées en conteneurs locaux), contextes travailleurs isolés livrés | Contextes travailleurs isolés + files typées `queue<T>` pour toute valeur plate via `memcpy` |
| **FFI, Stdlib & Outillage** | 21 modules `std/` (io, ganita+math, vyavastha, vakya, vikalpa, dictionnaire, algo, os, binary, vec, json, csv, regex, pool, ffi, exception, gfx, audio, physics, ui, sdl), `llc`+`gcc` sur disque, `extern fn` (scalaires et `T&`) et `export fn`/`--shared`, `agnic run` avec cache de binaires et `--jit` (`clang` + `lli`), vrai LSP `agnic lsp` multi-documents (diagnostics, incrémental, hover/références/complétion avec types et racines inférés exportés du typeur), `agnic format` par lignes (reflow retiré), `agnic fetch` (registres local et distant), tutoriel, benchmarks comparatifs C/Rust, CI Linux/macOS (Windows : build seul, runtime non porté), releases Linux/macOS précompilées automatiques, image Docker et grammaire Tree-sitter ; restent l'abaissement d'ABI des agrégats par valeur à la frontière C, le streaming JSON/CSV et les shaders GPU | `extern fn`/`export fn`, `run` instantané en mémoire, 16 modules stdlib (`dictionary`, `json`, `regex`, pools…), `format`, vrai LSP |

---

## 🎯 Priorités

Les phases ci-dessous sont découpées par domaine. Ce classement transverse donne l'ordre de traitement : chaque case ouverte porte un tag de priorité, et ce plan ne duplique pas les cases à cocher.

### Constats

1. **Les trois fondations du « niveau Goose » sont posées** : des entiers dimensionnés avec une vraie taille et un vrai alignement par type, une disposition mémoire plate (éléments de `श्रेणी`, champs de `रूपम्`, payloads de `जाति` et captures `असमकालिक` empaquetés en ligne — plus de créneaux `i64` ni de `emit_to_slot` dans `src/codegen.rs`), et des tableaux à adresse stable (`योजय` en O(1) sur la pile propre d'une variable locale ; la recopie ne subsiste que sur les champs `श्रेणी` d'une `रूपम्` hors sommet, encadrée par la garde « référence vivante »).
2. **P1 et P1 bis sont terminés** : immuabilité de `मान`, langage à expressions, espaces de noms, chaînes sur `u8`, génériques, disposition plate complète (`श्रेणी`, `रूपम्`, `जाति` et captures `असमकालिक`) et invariant `योजय` (piles propres sur variables locales, garde sur champs de `रूपम्`) sont en place, avant d'étendre la sûreté P2, la stdlib et la sérialisation.
3. **Les phases sont thématiques, pas ordonnées** : la Phase 8 (CI) doit précéder la Phase 3 (gros refactors), et la stdlib de la Phase 6 ne doit pas avancer avant les tranches.

### Niveaux et tags

| Tag | Signification |
| :--- | :--- |
| `[P0]` | **Fondations** : bloque de nombreuses tâches ou protège la suite ; coût d'attente maximal. |
| `[P1]` | **Socle** : rend le noyau du langage cohérent et débloque la parité. |
| `[P2]` | **Parité** : s'appuie sur le socle ; forte valeur, non bloquant. |
| `[P3]` | **Écosystème** : nécessite un langage stabilisé, ou retour immédiat faible. |
| `[P1 ⚡]` | Gain rapide : indépendant, environ une journée, à intercaler à tout moment. |
| `[P1/P2]` | Tâche à découper ; la répartition est précisée en fin de ligne. |
| `[P0/P1/P2]` | Groupe : union des niveaux de ses sous-tâches (le détail est sur chacune). |

### P0 — à faire en premier

Plan d'implémentation détaillé (étapes, pièges, critères d'acceptation, état d'avancement) : [`docs/PLAN_P0.md`](docs/PLAN_P0.md). ✔ réalisé ; ◐ livré, validation manuelle en attente (run CI à vérifier, toolchain nightly).

| Tâche | Pourquoi | Phase |
| :--- | :--- | :--- |
| ◐ CI GitHub Actions : build + tests sous Linux | Le dépôt n'avait aucune CI ; il compte plus de 300 tests unitaires et 280 programmes de référence (`run/`+`fail/`+`panic/`), et la suite annonce des refactors profonds. | 8 |
| ◐ Fuzzing lexer / parser (`cargo-fuzz`) | Le frontend va beaucoup grossir ; un crash sur une entrée invalide doit être détecté en continu. Quasi gratuit une fois la CI en place. | 8 |
| ✔ Benchmarks : seulement une base de référence | À mesurer avant la disposition plate, les piles multiples et l'élimination des vérifications de bornes, sinon leurs gains seront invérifiables. | 8 |
| ✔ Entiers `i8…u64`, `f32`, transtypages `as` / `as!`, littéraux adaptés au type attendu, `--debug` sur toutes les largeurs | Plus gros déblocage du document (environ 15 tâches) : `varint`, littéraux caractère, chaînes `u8`, `T[k]`, disposition plate, `extern fn`, `vec`, `binary`, sérialisation. | 2 et 3 |
| ✔ Positions (*spans*) dans l'AST + bibliothèque de diagnostics | L'AST (`src/ast.rs`) ne portait aucune position et une centaine de fonctions renvoyaient leurs erreurs en `String` ; les erreurs de typage n'indiquaient aucune ligne. Chaque tâche suivante ajoute des messages. | 1 |
| ✔ `मान` immuable / `परिवर्त्य` mutable | `परिवर्त्य` n'existait nulle part dans `src/`. Rupture quasi gratuite tant qu'il y a peu de code Agni. | 2 |

### P1 — socle du langage

Plan d'implémentation détaillé (étapes, conception, décisions, état d'avancement) : [`docs/PLAN_P1.md`](docs/PLAN_P1.md). P1 bis (tâches 4 et 5, vitrine du dépôt), terminé : [`docs/PLAN_P1B.md`](docs/PLAN_P1B.md) — seule l'activation de GitHub Pages reste au mainteneur (ligne 410).

**Gains rapides** (`[P1 ⚡]`, indépendants, à intercaler quand on veut) :

- ✔ Littéraux hexadécimaux, séparateurs `_`, échappements `\xNN` et `\'` ; littéraux caractère (avec l'arrivée de `u8`).
- ✔ `!` logique, assignations composées, `++` / `--`.
- ✔ `agnic run prog.ag -- args` (avec une primitive `args()`) et `agnic toolchain`. Ce dernier est utile tout de suite : `llc` n'est pas dans le `PATH` et `agnic` le trouve via le sysroot rustup sans rien dire.
- ✔ `const`, `type Nom = T`, `sizeof`, `offsetof` (avec le layout), `assert(cond)`.
- ✔ Motifs `परीक्ष` sur scalaires, plages et alternatives `A | B`.

✔ Extraits de code `^^^` et « Vouliez-vous dire… ».

**Dans cet ordre :**

| # | Tâche | Pourquoi ici | Phase |
| :--- | :--- | :--- | :--- |
| 1 ✔ | Langage orienté expressions (`यदि`, `परीक्ष`, blocs) | Change la forme de l'AST dans le parser, le typechecker et le codegen. À faire avant les génériques, qui dupliquent ces chemins. | 1 |
| 2 ✔ | `for` + intervalles ; retours multiples `-> T1, T2` | Usage quotidien ; les retours multiples débloquent `parse_int`, `div_euclid`… sans attendre les génériques. | 1 |
| 3 ✔ | Espaces de noms `namespace` / `ns::` | Rupture faite : les imports n'écrasent plus tout dans un espace global. Prérequis du vrai LSP, de la visibilité et des paquets. | 1 |
| 4 ✔ | Disposition plate : éléments, champs, payloads `जाति` et captures `असमकालिक` à leur taille réelle | Fondation des tranches, de `varint`, de la sérialisation et de `queue<T>`. | 3 |
| 5 ✔ | `T[k]` et `T[>..]` (remplace `श्रेणी`) : une seule valeur redimensionnable au sommet, `योजय` en $O(1)$ sans recopie | Variables locales sur pile propre sans recopie ; champs `रूपम्` protégés localement par la garde « référence vivante ». | 1 et 3 |
| 6 ✔ | Références `T&` / `const T&`, `.=`, `.==` | Cœur du modèle Goose et prérequis des tranches. | 2 |
| 7 ✔ | Tranches `T[:]`, `arr[a..b]`, `arr[..b]`, `arr[a..]` | Ouvre les chaînes `u8`, la stdlib et `for x in slice`. | 1 |
| 8 ✔ | Chaînes unifiées sur `u8` (`const u8[:]`, builders `u8[>..]`) | Dernière grande rupture faite ; `std/vakya.ag` peut maintenant être étendu. | 2 |
| 9 ✔ | Généricité `<T>` par monomorphisation, puis `जाति<T>` (`Option` / `Result`) | Débloque `dictionary`, `queue<T>`, `प्रतिज्ञा<T>` et les fonctions d'ordre supérieur. | 2 |
| 10 ✔ | Promotion des `रूपम्` / `जाति` avec champs Data Stack au retour d'un `क्षेत्र` | Promotion récursive en 2 phases livrée pour les fonctions (hors vues locales). | 3 |
| 11 ✔ | Détection des variables non initialisées (règle garantie par l'initialisation obligatoire ; test épinglé) | Sûreté garantie par la grammaire (`=` obligatoire) et testée. | 2 |

### P2 — parité fonctionnelle

| Domaine | Tâches | Phase |
| :--- | :--- | :--- |
| Sûreté des références | Inférence complète racines / dépôts / droits d'écriture, résolution de racine à l'extraction (§9.5), aliasing multiple avec blocage des références qui survivent à leur racine ; `T?` + typage sensible au flux ; `guard`, `defer` ; messages racine ↔ destination | 1 et 2 |
| Tableaux | `T[]`, `T[..k]`, `T[..]`, `T[>..<]`, `[val; count]` ; `.pop()`, `.clear()`, `.resize()`, `.cap` ; blocage du rétrécissement ; `copy()` explicite | 1 et 3 |
| Types et modularité | Visibilité `गुप्त` / `प्रकट` ; UFCS ; valeurs par défaut ; `रूपम्<T>` ; `global` ; `varint` ; fonctions d'ordre supérieur ; `const if` / `const for` ; `परीक्ष` par référence et déconstruction | 2 |
| Runtime | Zéro `malloc` (réservations virtuelles multi-Go, tâches, canaux, env, `getline`) ; $N$ piles par thread par coloration de graphe ; stack traces Agni | 3 |
| Backend | `extern fn` / `extern "lib"` (en tête de P2 : ouvre `math`, `os` et la FFI) ; décision sur le JIT de `agnic run` (ORC via `llvm-sys` ou TinyCC) | 5 |
| Concurrence | `नाडी<T>` pour toute valeur plate ; `प्रतिज्ञा<T>` | 4 |
| Stdlib | `print(...)` typé et `format()` ; `memcpy`, `memset` ; `vakya` sur `u8[:]` ; parsing sans panic, formatage, `div_euclid`, `rem`, `sort` ; `dictionary<K, V>` ; `math` ; `os` (args, env, fichiers) | 6 |
| DX | Vrai LSP : compiler en crate bibliothèque, `publishDiagnostics`, hover, go to definition, references, complétion, export des types et racines | 2 et 7 |
| Qualité | Benchmarks comparatifs C / Rust / Goose ; CI macOS (Windows : build seul) ; publication des releases ; tutoriel | 8 |

### P3 — écosystème et long terme

- **Unicode** : NFC au lexing, NFD au lexing (`normalize_nfd`) et renormalisation NFC/NFD à l'exécution (`unicode_nfc`/`unicode_nfd`, `string_nfc`/`string_nfd`), ligatures et consonnes conjointes livrées.
- **Multi-écritures** : jeux de mots-clés configurables au-delà du Devanāgarī et du latin (tamoul, bengali, arabe, créole mauricien…), le langage célébrant la diversité des langues (Phase 1) ; mécanisme livré (table de mots-clés extensible par fichier de correspondance, `$AGNI_KEYWORDS_FILE`).
- **Sérialisation** : enums variables `Jati..`, champs `u8[varint]` inline restent ; `validate` et le `--debug` associé livrés (Phases 2 et 3).
- **Avancé** : références relatives `T&<u32>`, `root struct`, alignement contrôlé, `case fn`, types d'index + `checkfree` + élimination des vérifications de bornes, `return … from`, `recursive fn`, code mort livrés (Phase 2).
- **Backend** : `export fn` et `--shared`, exécution en mémoire de `agnic run` (`--jit`) livrés (Phase 5) ; reste l'abaissement d'ABI des agrégats par valeur à la frontière C.
- **Concurrence** : contextes travailleurs isolés livrés (Phase 4).
- **Stdlib** : `slot_pool`/`slice_pool`, `vec` (+quaternions), `binary`/`base64`, `json` (+pretty-print), `csv`, `regex`, aides `ffi`, module `exception` dédié (`return … from`) et sous-processus (`os_run`) livrés (Phase 6).
- **Écosystème** : `gfx`, `audio`, `physics`, `ui` — briques pures et module SDL3 livrés, GPU/shaders restent des extensions (Phase 6).
- **Outils** : `agnic format`, `agnic fetch` (registres local et distant) et imports versionnés livrés (Phases 1 et 7).
- **Documentation** : spécification formelle (« The Agni Book ») livrée — `docs/specification.md` et `docs/tutoriel.md` (Phase 8).

### Ordre conseillé

1. ◐ Filet de sécurité (CI Linux poussée, fuzzing outillé, base de benchmarks) ; gains rapides ✔ faits.
2. ✔ Immuabilité de `मान` : petite rupture, à faire tant que le code Agni est peu volumineux.
3. ✔ Entiers dimensionnés, puis positions et diagnostics.
4. ✔ Ruptures de syntaxe (P1, tâches 1 à 3), tableaux `T[k]` / `T[>..]`, références, tranches, chaînes `u8`, génériques, disposition plate et invariant `योजय` (C1–C4) : faits ([`docs/PLAN_P1.md`](docs/PLAN_P1.md) et [`docs/PLAN_P1B.md`](docs/PLAN_P1B.md)).
5. P2, en commençant par la sûreté des références et `extern fn` (plan : [`docs/PLAN_P2A.md`](docs/PLAN_P2A.md)) : fait sauf les cases encore ouvertes (lignes 270, 272, 306, 389 et 391).
6. P3 seulement une fois le modèle mémoire stabilisé.

**D'abord (revue des 11 et 12 décembre 2026) :** la revue de ces commits a relevé des trous de mémoire acceptés par le typeur et des défauts dans les outils. Ce qui reste à corriger, par ordre de priorité et avec un programme de preuve par défaut, est dans [`docs/CORRECTIONS.md`](docs/CORRECTIONS.md) ; la liste ci-dessus reprend une fois ces corrections faites. La fuite de pile de données par appel est corrigée ([`docs/PLAN_CORR_PILE_PAR_APPEL.md`](docs/PLAN_CORR_PILE_PAR_APPEL.md), §7 de CORRECTIONS.md ; limite vague 1 : `regex_find(var, var)`).

**En parallèle, indépendamment du langage :** le lancement public (Phase 9) n'attend aucune de ces étapes. Ses prérequis (licence, README anglais, binaires, doc en ligne) se font en quelques jours, et un langage à la v0.2 peut se montrer dès qu'on l'installe en une commande.

**Ensuite :** l'auto-hébergement (Phase 10) commence après les génériques, `Option` / `Result` et `dictionary`, une fois la syntaxe figée. Le portage du lexer, commencé plus tôt comme preuve de concept et détecteur de manques, est livré (ligne 456).

---

## Phase 1 : Frontend, Syntaxe & Diagnostics

L'expérience développeur commence par une syntaxe expressive et des messages d'erreur précis et compréhensibles.

- [x] **Lexer de base** : Support UTF-8 bilingue (Devanāgarī + Latin), chiffres sanskrits (`०..९`), dandas (`।`, `॥`).
- [x] `[P1 ⚡]` **Littéraux & échappements manquants (parité Goose)** :
  - [x] `[P1 ⚡]` Littéraux entiers hexadécimaux (`0xFF`, `0X...`) et séparateurs de lisibilité `_` (`1_000_000`, `0xFF_AA`).
  - [x] `[P1 ⚡]` Littéraux caractère (`'a'`, `'\n'`, `'\x1B'`) évalués en constante d'octet. *(nécessite `u8` (P0))*
  - [x] `[P1 ⚡]` Séquences d'échappement `\xNN` (octet hexadécimal sur 2 chiffres) et `\'` dans les littéraux.
- [x] `[P0/P1/P2]` **Diagnostics enrichis (Style Rust / Clang)** :
  - [x] `[P0]` Intégrer une bibliothèque de diagnostics visuels (ex: `miette` ou `codespan-reporting`).
  - [x] `[P1]` Afficher des extraits du code source avec pointeurs colorés (`^^^`), numéro de ligne, colonne et suggestions de correction (« *Vouliez-vous dire प्रतिगच्छ ?* »).
  - [x] `[P2]` Expliciter clairement la variable **racine d'origine** vs la **destination** lors d'une erreur de durée de vie. *(Le volet rétrécissement suit la monomorphisation par racine, Phase 3.)*
- [x] `[P3]` **Gestion avancée de l'Unicode** :
  - [x] `[P3]` Normalisation Unicode NFC / NFD (pour éviter qu'une lettre avec accent ou matra combiné ne soit vue comme un token différent selon l'éditeur). *(NFC au lexing (identifiants + littéraux) : table latin/grec/cyrillique/devanāgarī + hangul, voir `docs/PLAN_P2AN.md` ; NFD au lexing (`normalize_nfd`, table de décomposition complète) et renormalisation à l'exécution livrées : builtins `unicode_nfd`/`unicode_nfc` (tables C générées dans `runtime/unicode_decomp.h`), wrappers `string_nfd`/`string_nfc` dans `std/vakya.ag`.)*
  - [x] `[P3]` Support complet des ligatures et des consonnes conjointes sanskrites dans les identifiants. *(Ligatures latines repliées sur leur séquence ; conjointes devanāgarī et chiffres devanāgarī admis.)*
- [x] `[P3]` **Mots-clés multi-écritures** : rendre la table des mots-clés du lexer extensible (un fichier de correspondance par langue) pour accueillir d'autres écritures et langues (tamoul, bengali, arabe, créole mauricien…) à côté du Devanāgarī et du latin ; tous les jeux produisent les mêmes tokens. Signal fort d'ouverture culturelle, et bon sujet pour attirer des contributeurs.
- [x] **Grammaire & Parsing de base** :
  - [x] Support complet des fonctions multi-arguments typées (`कार्यम् योग(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः`).
  - [x] Structures / Enregistrements (`संरचना` / `sanrachana` ou `रूपम्` / `rupam`).
  - [x] Tableaux dynamiques de base (`श्रेणी` / `shreni`).
  - [x] Système de modules et d'imports de fichiers (`आयात` / `aayaata` = `import`).
- [x] `[P1/P2]` **Famille complète des tableaux (`श्रेणी`), tranches & syntaxe associée (Goose §5-7)** :
  - [x] `[P1]` `T[k]` : tableau de **taille fixe** connue à la compilation (0 octet de métadonnée, inline sur pile d'appel ou dans une `रूपम्`).
  - [x] `[P2]` `T[]` : tableau **dimensionné à la construction puis figé** (allocation exactement dimensionnée sur la pile de données ; en-tête `len` i64 en vague 1).
  - [x] `[P2]` `T[..k]` : tableau à **capacité maximale statique $k$** et longueur variable (stockage inline sans Data Stack). *(En-tête `{len, [k × T]}` ; push borné par panic, rétrécissements par en-tête avec blocage des vues.)*
  - [x] `[P2]` `T[..]` : tableau à **capacité dynamique fixée à la construction** et longueur variable bornée. *(Allocation `[len][cap][cap × T]` ; push borné par panic, capacité préservée depuis un borné et à la promotion.)*
  - [x] `[P1]` `T[>..]` : tableau **croissant uniquement** (*grow-only* au sommet d'une Data Stack, références stables). *(Rétrécissement refusé au typage depuis P2 vague 14 — voir ligne suivante.)*
  - [x] `[P2]` `T[>..<]` : tableau **croissant et rétrécissant** (soumis aux règles de blocage de rétrécissement tant que des références/tranches sont actives). *(Même pile propre que `T[>..]` ; `pop`/`clear`/`resize` lui sont réservés.)*
  - [x] `[P1]` **Tranches (`T[:]`, `const T[:]`)** : vues non-propriétaires `(pointeur, longueur)` zéro-copie sur toute la famille de tableaux (`arr[a..b]`, `arr[..b]`, `arr[a..]`, `arr[:]`). *(la constance explicite `const T[:]` n'est pas encore un type distinct ; les littéraux de chaîne sont des vues const)*
  - [x] `[P2]` Initialisation par répétition (`[val; count]`). *(val évalué une fois ; compte runtime sur `श्रेणी`, littéral exact contre `T[k]`.)*
- [x] `[P1/P2/P3]` **Contrôle de flux expressif & opérateurs manquants (Goose §16, §20)** :
  - [x] `[P1]` **Langage orienté expressions** : évaluer `यदि ... अन्यथा`, `परीक्ष` et les blocs `{ ... }` comme des expressions retournant une valeur typée.
  - [x] `[P1]` **Boucle `for` & intervalles** : `for x in slice`, `for i in a..b`, `0..=n` (avec `त्यज`/`पुनः`).
  - [x] `[P2]` **`guard cond else { ... }`** : garde exigeant une sortie abrupte dans `else` (`return` / `break` / `continue`) et déballant le type sur la suite du bloc. *(Syntaxe `रक्षा (guard) (cond) anyatha { … }`, `else` latin accepté ; divergence vérifiée par `block_terminates`, déballage `T?` par `refine_null`.)*
  - [x] `[P2]` **`defer { ... }`** : nettoyage déterministe exécuté à toute sortie de portée (fin normale, `त्यज`, `पुनः`, `प्रतिगच्छ`, et retour longue distance). *(Sémantique de portée lexicale, LIFO, corps émis en ligne aux sorties lisant les slots courants ; `return`/`break`/`continue` interdits dans le corps. Le retour longue distance est livré ligne 187.)*
  - [x] `[P1 ⚡]` **`assert(cond)`** natif (instruction).
  - [x] `[P3]` Exploitation des prédicats d'`assert` par l'élimination des vérifications de bornes (BCE). *(Faits `0 <= i < len(c)` par assert/garde/branche/boucle, invalidés aux mutations/appels ; spans prouvés transmis au codegen.)*
  - [x] `[P3]` **Retour longue distance (`return E from fn`)** : propagation statiquement vérifiée d'erreurs ou de résultats à travers plusieurs cadres d'appel via discriminant caché, sans propager manuellement `Result` ou `?`. *(Syntaxe `प्रतिगच्छ expr from fn ;`, propagation statique en point fixe et rejet des retours non interceptés depuis `मुख्यम्`, discriminant TLS + exécution des `defer` et restaurations de piles sur chaque cadre déroulé.)*
  - [x] `[P1]` **Opérateurs manquants** : NON logique `!`, assignations composées (`+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `|=`, `^=`, `<<=`, `>>=`), instructions `++` / `--`, retours multiples (`-> T1, T2` et déconstruction `mana q, ok = ... ;`). *(`!`, les assignations composées, `++` / `--` et les retours multiples sont faits)*
- [x] `[P1/P3]` **Espaces de noms & modules complets (Goose §21)** :
  - [x] `[P1]` **Espaces de noms (`namespace` & `ns::nom`)** : isoler les symboles importés par `आयात` au lieu de tout fusionner dans un espace global plat ; supporter la qualification explicite (`ns::symbole`, `::main`) et inline (`karyam image::filtrer(...)`).
  - [x] `[P3]` **Imports de paquets versionnés** : syntaxe `aayaata gfx from "repo@v1"`. *(Syntaxe, registres local et distant (`git clone`) livrés.)*

---

## Phase 2 : Système de Types Statique, Références & Généricité

Agni adopte un **typage statique explicite et rigoureux** combiné au modèle de sûreté sans annotations de **Goose** (références transparentes, racines statiques, généricité monomorphisée et typage sensible au flux).

- [x] **Typage Statique Explicite (Syntaxe & Notation avec `:`)** :
  - [x] **Variables typées explicitement** : support de la notation `मान नाम: प्रकार = मूल्यम् ;` (ex: `मान वयः: पूर्णाङ्कः = २५ ;` / `mana vayah: purnanka = 25;`).
  - [x] **Contrats de fonctions typés** : paramètres et retours spécifiés avec `:` et `->` (`कार्यम् योग(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः`).
  - [x] **Champs de structures strictement typés** : les membres de `रूपम्` déclarent leur type sans ambiguïté.
  - [x] **Inférence locale de confort** : pour les variables locales initialisées, le type peut être omis (`मान x = १०;` infère `पूर्णाङ्कः`).

- [x] **Vérificateur de Types Statique (*TypeChecker Pass* & Typed AST)** :
  - [x] Construction d'un AST typé (*Typed AST*) entre le parsing et le codegen LLVM.
  - [x] Vérification stricte des types dans les opérations arithmétiques, comparaisons et retours de fonctions.
  - [x] Émission de messages d'erreurs de typage explicites en français avec position.
  - [x] `[P2]` Exportation des informations de types et racines vers `agnic lsp` (hover, autocomplétion contextuelle, go-to-definition, refactoring). *(Vagues 1-2 + export du typeur : `SymbolInfo` via `frontend_str_with_symbols` — types inférés et racines au point du programme pour hover/définition/références exactes/rename/complétion sur receveur inféré ; spans de paramètres et définition/références inter-fichiers livrés ensuite, ligne 365.)*

- [x] `[P0/P1/P2]` **Types primitifs & scalaires complets (Goose §3, §6)** : *(stockage compact inline `varint` renvoyé à la ligne 247, P3)*
  - [x] `पूर्णाङ्कः` / `purnanka` (`i64`) et `दशांशः` / `dashamsha` (`f64`).
  - [x] `[P0]` Entiers dimensionnés signés & non-signés : `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64` (wrapping modulaire garanti $2^n$ sur les non-signés dans tous les modes) et flottant `f32`.
  - [x] `[P2]` Entier à longueur variable **`varint`** (encodage LEB128 sur 1 à 10 octets) utilisable en champs et longueurs de tableaux inline (`u8[varint]`). *(Scalaire `varint` non signé + `varint_encodage`/`varint_decodage` explicites ; stockage 8 octets en valeur en vague 1 — le stockage compact inline reste à la ligne 247.)*
  - [x] Booléens stricts : `सत्यम्` (`true`) / `मिथ्या` (`false`) + court-circuit `||` et `&&`.
  - [x] Chaînes UTF-8 de base : `वाक्यम्` / `vakyam` (`i8*` sur Data Stack).
  - [x] `[P1]` Chaînes unifiées sur `u8` : `vakyam` = `श्रेणी[u8]` (`u8[>..]`), littéraux en `const u8[:]` sans `\0`, interop `i8*` aux frontières C.
  - [x] `[P2]` Variantes `u8[]` et `u8[..N]` (avec la famille de tableaux). *(Cas `u8` de `T[]` (P2 vague 10) et `T[..k]` (P2 vague 9), épinglés par `run/u8_variants.ag`.)*
  - [x] Conversion directionnelle de base `परिवर्तय(x)` (`i64 <-> f64`).
  - [x] `[P0]` Transtypages explicites complets **`as`** (vérifié contre la perte de plage en `--debug`) et **`as!`** (troncature/réinterprétation non vérifiée).
  - [x] `[P0]` Décalages `<<` / `>>` acceptant un compteur de type entier quelconque (masqué à la largeur de gauche) et ordre d'évaluation strict **gauche-à-droite**. *(compteur de tout type entier converti et masqué à la largeur de l'opérande gauche, pour toutes les largeurs)*

- [x] `[P0/P1/P2]` **Déclarations, Immutabilité & Portées (Goose §2)** :
  - [x] `[P0]` **Immutabilité par défaut réelle** : rendre les variables déclarées avec `मान` (`let`) immuables à la compilation et implémenter le mot-clé explicite pour les variables mutables (`परिवर्त्य` / `var`).
  - [x] `[P1 ⚡]` **Constantes & alias** : `const` / `नित्यम्` (évaluation vérifiée à la compilation) et `type Nom = T` (alias de types).
  - [x] `[P2]` **Globales** : `global` (variables globales par contexte de thread). *(Slot TLS par thread, initialisation une fois par thread — main et tâches isolés.)*

- [x] `[P1/P2/P3]` **Références transparentes, optionnelles, racines & pools (Goose §10, §11, §12, §14)** : *(monomorphisation des fonctions par racine → Phase 3)*
  - [x] `[P1]` **Références typées (`T&`, `const T&`)** : déréférencement transparent (`r.champ` sans `*` ni `->`), opérateur de liaison/redirection **`.=`** et comparaison d'identité **`.==`**.
  - [x] `[P2]` **Références optionnelles nullables (`T?`)** à coût nul (`null` = adresse `0`), inutilisables sans rétrécissement statique préalable. *(Vague 1 livrée : suffixe `?`, littéral `null`, preuve de non-nullité par initialisation/`.=` et tests `== null`/`!= null` — variables seulement à la vague 1 ; champs, indices et typage sensible au flux général livrés ligne 257.)*
  - [x] `[P2]` **Vérificateur complet de durées de vie sans annotations (`'a` inexistant)** :
    - [x] `[P2]` Inférence statique des **racines (*roots*)**, **dépôts (*stores*)** et **droits d'écriture (*writability*)** pour chaque référence et tranche. *(Monomorphisation des fonctions par racine → Phase 3 : sans consommateur tant que le codegen ne spécialise pas par dépôt.)*
    - [x] `[P2]` Résolution de racine lors de l'extraction d'une référence depuis un conteneur (évaluation des variables candidates en portée selon la spécification Goose §9.5) : résolution transitive, substitution des racines rendues au site d'appel (`Arg(k)` / `इदम्`), documentée dans la référence (« Racines et extraction »).
    - [x] `[P2]` Autoriser l'aliasing multiple (zéro borrow checker exclusif à la Rust) tout en bloquant statiquement les références survivant à leur racine. *(Blocage au rétrécissement livré avec `.pop()` / `.resize()`, ligne 284.)*
  - [x] `[P3]` **Références relatives compactes (`T&<u32>`, `T&<i16>`, 1 / 2 / 4 octets)** : pointeurs relatifs typés et bornés (auto-relatifs au champ ou relatifs à un pool `T&<u32 in pool>`). *(Pool : `T&<u32|i16|u16|i32|u64|i64 in pool>` stocké en offset d'éléments, création par `&pool[i]`, copie et `.=` supportés ; auto-relatif au champ : `T&<u32>` sans pool, offset en octets depuis la base de l'hôte, champs omis à zéro.)*
  - [x] `[P3]` **Structures racines (`root struct`)** pouvant héberger plusieurs tableaux `T[>..]` indépendants côte à côte. *(Livré : `root rupam` — chaque champ croissant d'une instance a sa pile propre (un identifiant par site d'initialisation littérale, enregistré sous la variable racine ; initialisation et push directs sans recopie) ; ces piles ne sont jamais restaurées ni libérées en sortie de portée, chaque exécution d'un site repart du sommet d'entrée ; les pushes via méthodes restent sur la pile commune.)*

- [x] `[P1/P2/P3]` **Modélisation Orientée Valeur, Traits/UFCS & Visibilité** : *(alignement contrôlé : P3, ligne 241)*
  - [x] Structures (`रूपम्` / `rupam`), traits (`धर्मः` / `dharma`), implémentations (`साधयति` / `sadhayati`), instance courante (`इदम्` / `idam`).
  - [x] `[P2]` **Visibilité & Encapsulation** : `गुप्त` / `gupta` (privé) et `प्रकट` / `prakata` / `pub` (public) sur fonctions, structures, champs et constantes. *(Privé = même fichier ; champs et méthodes privés aussi accessibles aux méthodes de la même structure.)*
  - [x] `[P1/P2/P3]` **Compléments `रूपम्`** : valeurs par défaut des champs, `रूपम्<T>` génériques, `sizeof`, `offsetof` faits ; alignement déclaré `rupam align(N)` fait (taille arrondie, vérifié par `matra`). *(Défauts vérifiés et évalués au site d'instanciation ; tâches async interdites en défaut en vague 1.)*
  - [x] `[P2]` **UFCS (*Uniform Function Call Syntax*)** : résoudre `x.f(a)` vers `f(x, a)` dans l'espace de noms du type receveur. *(Receveurs structure/enum, méthode prioritaire, emprunt implicite du receveur-place vers `T&` avec la règle de constance de `&place`.)*

- [ ] `[P1/P2/P3]` **Types Algébriques (`जाति`), Modes Variables & Sérialisation zéro-copie (Goose §9, §23)** :
  - [x] Enums à taille fixe avec données associées (`जाति` / `Jāti`) et filtrage `परीक्ष` avec exhaustivité vérifiée sur variantes + joker `_`.
  - [ ] `[P3]` **Enums en mode variable (`Jati..`)** : stockage de chaque valeur à la taille exacte de son variant actif + tag (gain mémoire jusqu'à 4× dans les tableaux/tampons). *(Différé : requiert une représentation boîtée/tagguée distincte du layout fixe actuel (codegen match/copie/promotion) — pas de demi-mesure sûre.)*
  - [ ] `[P3]` **Champs & variantes de taille variable inline** (`u8[varint]`, `T[varint]`) sans aucun pointeur. *(Vague 1 : `T[varint]` généralisé à tout élément plat (en-tête = compteur d'éléments, clones dimensionnés) ; le stockage *inline* dans les structures reste différé (offsets fixes).)*
  - [x] `[P1]` **Enums génériques (`जाति<T>`)** fournissant nativement **`Option<T>`** (`अस्ति(T)` / `शून्यम्`) et **`Result<T, E>`** (`सफलम्(T)` / `दोषः(E)`).
  - [x] `[P3]` **Fonctions `case` (dispatch sur variantes)** : ensembles de surcharges ciblant chacune une variante (`Forme.Cercle`, `Forme.Rect`), compilés en table de saut avec exhaustivité vérifiée. *(Syntaxe `casefn nom(p: T) -> R { Variante(x) => … }` désucrée en `return pariksha(p)`.)*
  - [x] `[P1/P2]` **Filtrage `परीक्ष` avancé** : matching par référence (`&` / `const &`, liaisons par copie, cas `null` au joker) et déconstruction directe de champs, avec exhaustivité structurelle (bras total ou champ discriminant).
  - [x] `[P3]` **Sérialisation directe & désérialisation validée (`validate` / `from_bytes`)** : écriture brute de tampons plats/relatifs position-indépendants et passe de vérification sûre (tags, `varint`, bornes des offsets relatifs). *(Vague 1 : `binary_validate_varints`/`binary_validate_tagged` dans `std/binary.ag`, lectures bornées en `Option`.)*

- [x] `[P1/P2/P3]` **Généricité, Métaprogrammation, Contrôle Sémantique & BCE (Goose §15, §18, §19)** : *(captures et closures sur tas restées hors vague 1 ; reste l'aliasing inter-références)*
  - [x] `[P1]` **Généricité par monomorphisation complète** (`<T>` et paramètres polymorphes non typés spécialisés à la compilation, sans vtables).
  - [x] `[P2]` **Fonctions d'ordre supérieur sans closures sur tas (`विधिः` / `(x) => expr`)** : fonctions et lambdas sans capture passées comme paramètres de spécialisation, soulevées en fonctions synthétiques à la monomorphisation. *(Captures et closures sur tas : restées hors vague 1.)*
  - [x] `[P2]` **Métaprogrammation à la spécialisation** : **`const if`** (branches non retenues ignorées au typage) et **`const for`** (itération sur `fields<T>`, variantes d'enum). *(Conditions constantes : littéraux, constantes globales, `sizeof` — spécialisation via `sizeof(T)` après monomorphisation.)*
  - [x] `[P2]` **Typage sensible au flux (*Flow-sensitive typing*)** : rétrécissement automatique (`T?` → `T&`) dans `यदि`, `यावत्`, `guard` et `assert`, étendu aux lieux de champs purs et à la propagation par copie, avec invalidation aux mutations de racine. *(Indices (`a[i] != null`), scrutinee de `परीक्ष` et propositions composées (`&&`, `||`, `!` récursifs) livrés ; reste l'aliasing inter-références.)*
  - [x] `[P3]` **Types d'index (`u32 in tableau`) & contrat `checkfree`** : indices garantis dans les bornes d'un tableau non rétrécissable + passe d'**élimination des vérifications de bornes (BCE)** + erreur de compilation si un bounds-check subsiste dans une fonction `checkfree`. *(Types d'index `T in conteneur` avec preuve exigée à la conversion, marqueur `checkfree karyam` refusant tout bounds-check résiduel, BCE sur faits de flot.)*
  - [x] `[P3]` **Contrôle statique de la récursion (`recursive fn`)** : marquage explicite des cycles récursifs et interdiction de conserver des conteneurs redimensionnables locaux vivants à travers l'appel récursif. *(Marqueur `recursive karyam` ; refus si un conteneur croissant local vit à travers l'appel récursif direct.)*
  - [x] `[P1/P3]` Détection des variables non initialisées et du code mort. *(Initialisation obligatoire garantie (P1) ; code mort après sortie signalé en warning non bloquant.)*

---

## Phase 3 : Modèle de Mémoire & Runtime (Style Goose : Data Stacks)

Agni adopte le modèle architectural de **Goose** : allocation ultra-rapide par pointeur glissant (*pointer bump*) sur des piles de données gérées par le compilateur, avec libération instantanée par scope, sans Garbage Collector et sans la complexité des durées de vie manuelles de Rust.

- [ ] `[P1/P2]` **Architecture complète des Piles de Données (*Data Stacks*)** :
  - [x] 1re Data Stack de 64 Mo isolée par thread + **pointer bump** + libération instantanée par scope (`क्षेत्रम्` / `Kshetram`). *(Réserve portée à 1 Gio, sans repli tas : ligne 274.)*
  - [ ] `[P1/P2]` **Piles de données multiples par thread (assignation statique)** : analyse d'interférence et coloration de graphe attribuant $N$ Data Stacks par thread (fin des collisions entre tableaux croissant simultanément ou imbriqués dans un `क्षेत्र`). *(attribution simple faite : une pile par valeur croissante ; paliers C1–C2 faits : réutilisation des identifiants libérés à la sortie des portées `क्षेत्र` sœurs, des boucles `यावत्`/`प्रति` et des blocs sans valeur ; libération dans les branches à valeur différée (exigerait une preuve d'échappement : une branche peut ranger une vue sur son conteneur dans une variable extérieure) ; la coloration complète minimisant $N$ (interférences sur les blocs) reste à faire (P2))*
  - [x] `[P1]` **Invariant strict « 1 seule valeur redimensionnable active au sommet par pile »** : croissance `योजय` purement en $O(1)$ sans jamais recopier ni déplacer le tableau (repli par recopie supprimé sur `agni_array_push_id`), garantissant la stabilité absolue des adresses. *(fait pour les variables locales, et pour la sûreté des références dans une fonction ; restent les champs de `रूपम्` quand ils ne sont pas au sommet de la pile commune)*
  - [ ] `[P2]` **Champs `श्रेणी` d'une `रूपम्` : pile propre et sémantique de copie** : recopie encore possible sur `agni_array_push` quand le champ n'est pas au sommet de la pile commune ; leur attribuer une pile dédiée ou redéfinir la copie d'une `रूपम्` à champ croissant. *(Voie opt-in livrée : `root rupam` donne une pile propre par champ croissant ; les structures ordinaires gardent pile commune + garde interprocédurale.)*
  - [x] `[P2]` **Garde interprocédurale références ↔ `योजय`** : une méthode qui étend `idam.items` ne voit pas aujourd'hui une référence ou tranche prise par l'appelant sur ce champ. *(Fait : résumés `push_fields`/`shrink_fields` calculés en point fixe (mutations directes sur `idam`/paramètres + traduction transitive aux sites d'appel, méthode/fonction/UFCS) ; refus si l'appelant détient une vue sur le champ visé. Appels indirects `vidhi` : résumé inconnu conservateur. Restent les vues retournées par des appels.)*
  - [x] `[P2]` **Élimination totale de `malloc` / `realloc` / `free` dans [`runtime/runtime.c`](runtime/runtime.c)** : remplacer la réserve fixe de 64 Mo + repli `malloc` par des réservations d'espace d'adressage virtuel multi-Go (`mmap` / `VirtualAlloc`) allouées à la demande par l'OS, et supprimer les `malloc` résiduels (`agni_env_alloc`, `agni_task_spawn`, `agni_nadi_new`, `agni_patha_pankti`). *(Fait : réserve virtuelle de 1 Gio par pile (`mmap` anonyme à pages demandées, page de garde, plus de repli heap), environnements/tâches/canaux/files/bornes de lecture de ligne en `mmap` (en-tête de longueur ou tampon groupé), listes internes en croissance `mmap` ; plus aucun `malloc`/`calloc`/`realloc`/`free`/`getline` dans le runtime.)*
- [x] `[P1/P2]` **Sécurité mémoire inférée sans annotations** :
  - [x] Analyse d'échappement statique (*Escape Analysis*) avec fraîcheur interprocédurale par point fixe.
  - [x] Promotion automatique au retour (`प्रतिगच्छ`) pour `श्रेणी` et `वाक्यम्` construits dans un `क्षेत्र`.
  - [x] Zéro annotation manuelle de durée de vie (`'a`, `Pin`, `Arc<Mutex<...>>`).
  - [x] `[P1]` **Promotion / construction directe des `रूपम्` et `जाति`** contenant des champs Data Stack lors d'un retour depuis un `क्षेत्र`.
  - [x] `[P2]` **Sémantique explicite de copie** : interdire la copie implicite $O(n)$ des conteneurs redimensionnables (`T[>..]`) à l'affectation — exiger un `copy()` / `प्रतिलिपि()` explicite. *(Vague 1 : refus des déclarations/réaffectations `श्रेणी`/`T[>..<]` depuis un lieu du même type ; paramètres, retours, champs et conversions de famille restent des poignées/copies typées.)*
- [x] `[P1/P2]` **Disposition mémoire plate et contiguë (*Inline / Flat Layout*)** :
  - [x] Organisation contiguë de base des chaînes et tableaux (`श्रेणी`) + `योजय` et littéral `[]` typé.
  - [x] `[P1]` **Suppression des créneaux uniformes de 8 octets (`i64*`) et des pointeurs cachés** (`emit_to_slot` / `copy_to_data_stack`) : stocker éléments de tableaux, champs de structures, payloads d'enums et captures de tâches directement empaquetés à leur taille et alignement réels en ligne.
  - [x] `[P2]` **Opérations manquantes sur tableaux & règles de rétrécissement** : `.pop()`, `.clear()`, `.resize()`, `.cap` livrés avec blocage statique lorsqu'une référence ou tranche créée avant vise le conteneur dans la même fonction. *(La réaffectation de tableau complet garde sa sémantique « vue figée » documentée — pas de blocage ajouté.)*
- [x] `[P0/P2/P3]` **Gestion des erreurs d'exécution (Panics & `--debug` complet)** :
  - [x] Détection d'overflow arithmétique `i64` en mode Debug (`--debug` ou `-O 0`), gardes de division par zéro dans tous les modes, bounds checking et `🔥 [अग्नि-प्रमाद / Agni Panic]`.
  - [x] `[P1]` **Débordement de la pile d'appels** (récursion trop profonde, grande variable locale) : message Agni et code 1 au lieu d'un SIGSEGV avec image mémoire — pile de signal alternative et bornes de pile par thread dans le runtime (`agni_prepare_overflow_detection`) ; la profondeur de **syntaxe** est bornée par le parseur (`MAX_NESTING_DEPTH`). *(Revue du 13/12.)*
  - [x] `[P0/P2/P3]` Étendre `--debug` à toutes les largeurs signées (`i8..i64`), aux conversions `as` (détection de perte/troncature), à la validation de désérialisation et aux stack traces complètes avec numéros de ligne/colonne Agni. *(fait pour les largeurs `i8..i64`, les conversions `as`, la validation de désérialisation (`binary_validate_*`) et les stack traces runtime (`backtrace` + `-rdynamic` sous Linux, trace par cadre Agni en mode debug seulement (`--debug` ou `-O 0`) : pile fantôme TLS (`agni_frame_push/pop`), localisation `fichier:ligne:colonne` par cadre via `agni_set_loc`, noms de fonctions) ; granularité d'instruction ; en mode optimisé, seuls la trace native et la position de la panique))*

---

## Phase 4 : Concurrence Structurée & Modèle Shared-Nothing

Concurrence structurée avec tâches jointes en fin de portée et communication par passage de messages sans mémoire partagée (*shared-nothing* façon Goose).

- [x] **Coroutines légères & Tâches asynchrones de base** :
  - [x] `असमकालिक { ... }` / `asamakalika` : lance une tâche asynchrone concurrente jointe automatiquement à la sortie du `क्षेत्र` / de la fonction.
  - [x] `प्रतीक्षस्व(job)` / `pratikshasva` : attente du résultat (`पूर्णाङ्कः`). *(Résultat typé depuis `प्रतिज्ञा<T>` : ligne 305.)*
  - [x] `समर्पण()` / `samarpana` (`sched_yield`) et `विराम(ms)` / `virama` (sommeil non bloquant).
- [x] **Canaux CSP de base (`नाडी` / `Nadi` d'entiers `i64`)** :
  - [x] `नाडी_नवीन(क्षमता)` / `nadi_new(cap)`, `प्रेषय(नाडी, मूल्यम्)` / `preshaya`, `स्वीकुरु(नाडी)` / `svikuru`.
- [x] `[P2/P3]` **Évolution vers le modèle Shared-Nothing complet de Goose (§22)** :
  - [x] `[P2]` **Files typées génériques (`नाडी<T>` / `queue<T>`)** : transporter n'importe quelle **valeur plate `T`** (structures imbriquées, tableaux fixes, sans pointeurs internes) par simple `memcpy` thread-safe, avec `try_recv` non-bloquant et fermeture explicite. *(Livré : type `नाडी[T]`, file d'octets runtime, `queue_new/send/recv/try_recv/close/len/capacity`.)*
  - [x] `[P3]` **Contextes travailleurs totalement isolés** : compiler chaque tâche/thread travailleur avec ses propres copies des globales et ses propres Data Stacks, en interdisant statiquement le passage de toute référence ou `root struct` entre threads. *(Globales/piles TLS par thread ; capture de références/tranches par une tâche refusée statiquement.)*
  - [x] `[P2]` **Tâches typées génériques `प्रतिज्ञा<T>`** : permettre le retour de toute valeur plate `T` (pas seulement `पूर्णाङ्कः`) et la manipulation de poignées comme valeurs typées dans des conteneurs. *(Fait pour le retour typé : `pratijna<T>` rend toute valeur plate `T` (scalaires, structures/enums et tableaux en ligne sans Data Stack) via un tampon tas `memcpy` du worker vers l'appelant, double `await` inclus, annotation de la poignée requise ; poignées en conteneurs locaux livrées : champ de `रूपम्`, payload de `जाति` et élément de tableau fixe admis, tout type contenant `प्रतिज्ञा` refusé en paramètre/retour/globale (`contains_pratijna`) et en capture de tâche.)*
- [ ] `[P2]` **Libération des canaux (`नाडी`) et files (`नाडी[T]`) fermés** : `close` ne pose qu'un drapeau et leur `mmap` n'est jamais rendu (au moins une page par canal, pour la vie du processus : un serveur qui en crée un par connexion finit par épuiser son espace d'adressage). Le retrait à la fermeture est interdit sans règle de possession — un lecteur peut encore **vider** la file après `close`, et un thread en attente d'un `send` tient le pointeur. Piste : une règle côté compilateur (canal déclaré localement et n'échappant pas à sa fonction : libération au retour, les tâches qui l'ont capturé étant jointes) ou un décompte de références posé par le codegen aux points de copie. *(Revue du 13/12, M5 — bornes `pthread_*_init` vérifiées, limite documentée dans `runtime.c`.)*

---

## Phase 5 : Backend LLVM, Interopérabilité C & Exécution Rapide

Exploiter toute la puissance de LLVM tout en offrant la fluidité d'interopérabilité C et d'exécution instantanée de Goose.

- [x] **Pipeline LLVM de base** : Génération `.ll` -> Assemblage `llc` -> Liaison `gcc`.
- [x] **Niveaux d'optimisation (Flags CLI)** : `-O0`, `-O1`, `-O2`, `-O3`, `-Os`, `-Oz` et `--debug`.
- [ ] `[P2/P3]` **Interopérabilité C de première classe (Goose §24)** :
  - [x] `[P2]` **`extern fn` et `extern "lib" { ... }`** : déclarer et lier directement des fonctions C natives depuis Agni sans modifier [`runtime/runtime.c`](runtime/runtime.c) ni recompiler `agnic` (scalaires, `T&`, `वाक्यम्` en paramètre seulement. Les agrégats par valeur restent refusés : LLVM n'applique pas l'ABI C à un agrégat passé tel quel — vérifié contre `gcc`, `{ i32, i32 }` part dans deux registres là où C n'en utilise qu'un, et un retour de 24 octets plante. Les admettre exige un abaissement d'ABI dans le frontend, comme le fait clang (P3).)
  - [x] `[P3]` **`export fn` & `--shared`** : exposer des fonctions Agni avec ABI C stable, produire des bibliothèques partagées (`.so` / `.dylib` / `.dll`) et fournir une API propre d'initialisation runtime (`agni_init`). *(Marqueur `export karyam` validé à la frontière C, symbole brut, `zeroext i1` ; `agnic compile --shared` — pas de `.dll`, le runtime n'est pas porté sous Windows, ligne 391.)*
- [x] `[P2/P3]` **Exécution instantanée en mémoire (`agnic run`)** :
  - [x] `[P2/P3]` Éviter l'invocation disque `llc` + `gcc` à chaque `agnic run` via un backend JIT en mémoire (LLVM ORC JIT ou émission C + TinyCC embarqué comme Goose). *(Livré : cache de binaires `agnic run` + `agnic run --jit` via `clang -emit-llvm` + `llvm-link` + `lli` (JITLink), repli explicite si outils absents.)*
- [x] `[P1 ⚡]` **Ergonomie CLI complémentaire** :
  - [x] `[P1 ⚡]` Transmettre les arguments au programme via `agnic run prog.ag -- arg1 arg2`.
  - [x] `[P1 ⚡]` Ajouter `agnic toolchain` pour diagnostiquer l'environnement (`llc`, `gcc`, `AGNI_STD_DIR`, version LLVM).

---

## Phase 6 : Bibliothèque Standard (*Mūla* / मूल)

*Mūla* compte **21 modules** livrés (`io`, `ganita`+math, `vyavastha`, `vakya`, `vikalpa`, `dictionnaire`, `algo`, `os`, `binary`, `vec`, `json`, `csv`, `regex`, `pool`, `ffi`, `exception`, `gfx`, `audio`, `physics`, `ui`, `sdl`) ; restent le streaming JSON/CSV et les shaders GPU.

- [x] **Noyau initial (`std/mula.ag`)** :
  - [x] [`std/io.ag`](std/io.ag) : `सञ्चिका_पठ` / `file_read`, `सञ्चिका_लिख` / `file_write`, `पठ_पङ्क्ति` / `read_line`.
  - [x] [`std/ganita.ag`](std/ganita.ag) : `वर्गमूलम्` / `ganita_sqrt`, `घातम्` / `ganita_pow`, `परममूल्यम्` / `ganita_abs`.
  - [x] [`std/vyavastha.ag`](std/vyavastha.ag) : `मूल_कालः` / `vyavastha_time_ms`, `मूल_विश्राम` / `vyavastha_sleep`, `मूल_समर्पण` / `vyavastha_yield`.
  - [x] [`std/vakya.ag`](std/vakya.ag) : `वाक्य_माप` / `string_len`, `वाक्य_सहित` / `string_contains`, `वाक्य_अङ्क` / `int_to_string`, `==` / `!=`.
- [x] `[P1/P2]` **Fonctions intégrées (Builtins Goose §25)** :
  - [x] `[P2]` `print(...)` / `मुद्रय_सर्वम्(...)` multi-arguments typés sans chaîne de format `printf`, et `format(...)` écrivant dans un builder `u8[>..]`. *(P2 vague O)*
  - [x] `[P1/P2]` `assert(...)`, `copy()`, `memcpy()`, `memset()`, `sizeof()`, `offsetof()`, `.pop()`, `.clear()`, `.resize()`, `.cap`. *(`assert`, `sizeof`, `offsetof`, `.pop()`, `.clear()`, `.resize()`, `.cap`, `copy`, `memcpy`, `memset`, `format`, `print` : faits)*
- [x] `[P2]` **Noyau `std` & `vakya` complet sur tranches `u8[:]`** :
  - [x] `[P2]` `find`, `trim`, `split`, `words`, `join`, `replace`, `starts_with`, `ends_with`, `to_lower`, `to_upper`, `compare`. *(Livrés dans `std/vakya.ag` (API latine `string_*`) ; casse Unicode livrée (latin/grec/cyrillique, UTF-8 décodé en Agni pur, cas spéciaux İ/ı/ſ/ς/µ) et renormalisation `string_nfd`/`string_nfc` ; regex livré dans `std/regex.ag`.)*
  - [x] `[P2]` Parsing non-paniquant (`parse_int`, `parse_float` retournant valeur + succès), formatage (`format_int`, `format_float`), `div_euclid`, `rem`, `sort`. *(Livrés en Agni pur : `string_parse_int/float` (valeur, succès), `string_format_int/float`, `ganita_div_euclid/rem_euclid`, `sort`/`binary_search` dans `std/algo.ag`.)*
- [ ] `[P2/P3]` **Structures de données & allocateurs spéciaux** :
  - [x] `[P2]` **`dictionary<K, V>`** : table de hachage sans tas supportant les clés en tranches `u8[:]` zéro-copie (`update`, `lookup`, `remove`, itération). *(Livré : `Dictionary<V>` (clés `purnanka`) et `DictionaryStr<V>` (clés `u8[:]` copiées au rangement) dans `std/dictionnaire.ag` ; `K` générique reste.)*
  - [x] `[P3]` **`slot_pool<T>` & `slice_pool<T>`** : gestion de graphes, caches et entités à durée de vie non-LIFO avec freelist. *(Livrés dans `std/pool.ag` : bump+reset pour les tranches, freelist LIFO et états vivants pour les slots.)*
- [x] `[P2/P3]` **Modules systèmes, mathématiques & formats (parité 16 modules Goose)** :
  - [x] `[P2]` **`math`** complet : trigonométrie (`sin`, `cos`, `tan`, `atan2`…), `log`, `exp`, `floor`, `ceil`, `round`, `min`, `max`, `clamp`, constantes (`PI`, `E`, `TAU`), PRNG. *(Livré dans `std/ganita.ag` via `extern "m"` + wrappers Agni ; PRNG splitmix64 à état global par thread.)*
  - [x] `[P3]` **`vec`** : vecteurs (`vec2`/`vec3`/`vec4`), matrices (`mat3`/`mat4`), quaternions. *(Livré dans `std/vec.ag` : Vec2/Vec3/Vec4 f64, Mat2/Mat3/Mat4 row-major, Quaternion (multiply/rotate/from_axis_angle).)*
  - [x] `[P2]` **`os`** complet : `args()`, variables d'environnement, exécution de sous-processus, fichiers/répertoires (`exists`, `remove`, `mkdir`, `read_dir`, E/S binaires), détection de plateforme. *(Livré : `args()`, `os_env`, sous-processus `os_run` (builtin `os_spawn`), `os_exists/is_dir/is_file/remove/mkdir`, `os_read_dir`, `os_read_bytes/os_write_bytes`, `os_platform`.)*
  - [x] `[P3]` **`binary`** (lecture/écriture binaire et endianness) & **`base64`**. *(Livrés dans `std/binary.ag` : LE/BE u8/u32/u64/i32/i64 en `Option` bornée, bits f64 via `binary_f64_bytes`/`binary_read_f64`, base64 standard à rejets propres.)*
  - [x] `[P3]` **`json`** (parseur/sérialiseur sans tas sur enums variables) & **`csv`**. *(Livrés dans `std/json.ag`/`std/csv.ag` : Json récursif par poignées, parseur borné à rejets propres, sérialiseur compact et pretty-print (`json_stringify_pretty`) livrés ; flux restant.)*
  - [x] `[P3]` **`regex`** (moteur d'expressions régulières sans tas) & **`exception`** (helpers pour `return ... from`). *(Regex livré à retour-arrière complet (alternances réessayées, budget anti-ReDoS) ; helpers d'erreur `expect`/`ok_or`/`unwrap_or_else`/`ok`/`err` dans `vikalpa.ag`, module dédié `exception` livré (`std/exception.ag` : formes libres + patron complet `return … from` testé) — retour longue distance livré.)*
  - [x] `[P3]` **`ffi`** (helpers d'interopérabilité C). *(`std/ffi.ag` : strlen/strcmp/abs/frexp bornés, limites documentées.)*
- [ ] `[P3]` **Paquets multimédias (extensions écosystème via `extern fn`)** :
  - [x] `[P3]` `gfx` (fenêtrage/GPU/shaders type SDL3), `audio` (mixage PCM), `physics` (corps rigides), `ui` (widgets/polices). *(Briques pures livrées (`std/gfx.ag`, `std/audio.ag`, `std/physics.ag`, `std/ui.ag`) + module SDL3 (`std/sdl.ag`, extern "SDL3" : fenêtre/surfaces/timer, vérifié en headless) ; GPU/shaders restent des extensions.)*

---

## Phase 7 : Outillage Développeur (DX)

Un langage moderne ne peut réussir sans un écosystème d'outils de premier ordre.

- [x] **Prototype LSP natif écrit en Agni ([`lsp/mukhyam.ag`](lsp/mukhyam.ag) - `agni-lsp`) [Dogfooding]** :
  - [x] Binaire natif `lsp/agni-lsp` compilé avec `-O3`, communication JSON-RPC 2.0 sur `stdin` / `stdout` (`initialize`, `shutdown`, `exit`).
  - [x] Complétion et hover statiques sur les mots-clés bilingues, extension VS Code ([`editors/vscode-agni`](editors/vscode-agni)).
- [x] `[P2]` **Serveur LSP complet (`agnic lsp`) branché sur le vrai compilateur** *(vagues 1-2 + export typé + spans de paramètres + définition/références inter-fichiers + complétion `ns::` + buffers multi-documents (overlays) avec rafraîchissement des importeurs ouverts livrés — voir ligne 209)* :
  - [x] `[P2]` Remplacer les réponses JSON codées en dur (`id: 1`, `diagnostics: []`) par le lexer, le parser et le typechecker réels d'Agni. *(Fait : `agnic lsp` Rust branché sur le frontend, vagues 1-2.)*
  - [x] `[P2]` Implémenter `publishDiagnostics` en direct, *Hover* avec types et racines inférés, *Go to Definition*, *Find References* et autocomplétion contextuelle (champs, méthodes, modules importés, mots-clés bilingues). *(publishDiagnostics réel, hover typé avec racine, définition/références exactes (paramètres inclus, inter-fichiers pour les globales), rename (locales et paramètres), complétion champs/méthodes sur receveur inféré, symboles qualifiés `ns::` des modules importés, buffers multi-documents (overlays) et rafraîchissement en cascade des diagnostics des importeurs ouverts livrés.)*
- [x] **Contrôle statique (`agnic check`)** :
  - [x] Commande `agnic check <fichier>` validant syntaxe, typage et échappement sans émission de binaire.
- [x] `[P3]` **Formateur officiel (`agnic format`)** :
  - [x] `[P3]` Formater automatiquement les fichiers `.ag` selon un style canonique (Devanāgarī, Latin, dandas `।`/`॥` / `;`), en respectant les sauts de ligne intentionnels de l'auteur. *(Livré : indentation par accolades, CRLF, espaces finaux, lignes vides, `--check`. Le reflow intra-ligne a été retiré : sans tokenisation réelle il cassait du code valide (`as!`, `1.5e-2`, marques combinantes, `::`). Un garde-fou vérifie que formater ne change jamais le verdict de compilation du corpus.)*
- [x] `[P3]` **Gestionnaire de paquets (`agnic fetch`)** :
  - [x] `[P3]` Résoudre et télécharger les dépendances externes versionnées déclarées dans les projets Agni. *(Registre local et clonage distant `git clone --branch <version>` livrés : `agnic fetch [--force]`, installation sous `.agni-packages/`.)*

---

## Phase 8 : Qualité, Fuzzing, Benchmarks & CI/CD

- [x] **Suite de tests automatisés** :
  - [x] Tests unitaires et E2E (`cargo test`, [`tests/e2e.rs`](tests/e2e.rs), [`tests/cli.rs`](tests/cli.rs)) couvrant lexer, parser, typechecker, Data Stack, enums, coroutines et stdlib.
  - [x] Validation intégrale de la suite d'exemples bilingues (`examples/*.ag`).
- [ ] `[P0]` **Fuzzing continu** :
  - [ ] `[P0]` Fuzz testing avec `cargo-fuzz` sur le parser et le lexer UTF-8 Devanāgarī pour garantir qu'aucune entrée invalide ne provoque de crash (*panic / segfault*). *(cibles, dictionnaire et job CI en place ; le premier passage guidé par la couverture demande la toolchain nightly : voir `docs/PLAN_P0.md`)*
- [ ] `[P3]` **Dette de structure du compilateur** (hors sécurité, à faire après les corrections de sûreté, en gardant les corpus `run`/`fail`/`panic` comme filet) :
  - [ ] Découper les monolithes `TypeChecker::check_statement` (~1 800 lignes), `check_expr` (~1 100), `CodeGen::generate_statement` / `generate_expr` / `generate_call` (750–900) par construction, et unifier les cinq récursions parallèles sur le graphe de types (`holds_ds_rec`, `contains_pratijna_rec`, `type_contains_ref`, `ty_contains_view_rec`, `layout_*`) — la duplication est la cause des défauts de sûreté corrigés en décembre.
  - [ ] Point fixe interprocédural (`check_bodies_fixpoint`) : tous les corps sont re-typés à chaque tour et un résumé ne se propage que d'un arc par tour (chaîne de N appels : O(N²), 400 appels ≈ 0,7 s). Liste de travail sur les appelants des fonctions dont le résumé a changé, ou ordre calqué sur les appelés.
  - [ ] Lexer : le source est gardé en trois exemplaires (`Vec<(usize, char)>`, registre des diagnostics, chaîne d'origine) ; passer à un curseur sur `char_indices()`.
- [ ] `[P0/P2]` **Benchmarks comparatifs** :
  - [ ] `[P0/P2]` Mettre en place une suite de benchmarks comparant Agni face à C, Rust et Goose (temps d'exécution et empreinte mémoire sur Data Stacks). *(Comparaison C/Rust livrée : `benches/compare.sh` + `benches/comparative/RESULTS.md` — parité loop_arith, écart array_index dû aux bornes ; Goose reste à mesurer quand disponible.)* *(base Agni-contre-Agni dans `benches/`)*
- [ ] `[P0/P2]` **Pipeline CI/CD (GitHub Actions)** :
  - [ ] `[P0/P2]` Build & Test automatiques sous Linux (Ubuntu), macOS et Windows à chaque commit. *(Linux et macOS verts ; Windows en build+lint seulement — runtime C non porté, voir CORRECTIONS.md §8)*
  - [x] `[P2]` Publication automatique des releases avec binaires précompilés. *(Workflow `release.yml` sur tags `v*` : archives Linux/macOS avec `agnic` + `std/` (Windows non publié : runtime non porté) — `std/` est retrouvé à côté de l'exécutable, sans `AGNI_STD_DIR` obligatoire.)*
- [x] `[P2/P3]` **Documentation officielle (« The Agni Book »)** :
  - [x] `[P2]` Tutoriel pas à pas pour les débutants (dans l'esprit du *Tutorial* Goose). *(Livré : `docs/tutoriel.md` + 9 exemples exécutés, sorties relevées par exécution.)*
  - [x] `[P3]` Spécification formelle de la grammaire, des classes de taille, des règles de racines/rétrécissement et du modèle mémoire. *(Livré : `docs/specification.md`.)*

---

## Phase 9 : Lancement public & Communauté

Faire connaître Agni. Cette phase ne dépend d'aucun chantier du langage : elle peut avancer en parallèle de P1 et P2. Les tags y gardent leur sens (`[P0]` = bloque le lancement, `[P1 ⚡]` = rapide, `[P3]` = après une première traction).

- [ ] `[P0]` **Prérequis avant de rendre le dépôt public** :
  - [x] `[P0]` Ajouter un fichier `LICENSE` (MIT et/ou Apache-2.0, comme l'écosystème Rust) et le champ `license` dans `Cargo.toml`. Sans licence, le code n'est légalement pas réutilisable et beaucoup de développeurs passent leur chemin. *(MIT livré.)*
  - [ ] `[P0]` README principal en **anglais** (`README.md`), version française déplacée dans `README.fr.md` avec un lien croisé en tête des deux fichiers.
  - [ ] `[P0]` Réorganiser le README : une phrase d'accroche, puis **`namaste.ag` tout en haut**, Devanāgarī et latin côte à côte avec la sortie du programme, puis l'installation. Les « règles essentielles » passent dans `docs/reference.html`.
  - [ ] `[P0]` Installation en une commande : binaires précompilés Linux (puis macOS et Windows) via GitHub Releases, par exemple avec `cargo-dist`. *(rejoint « Publication automatique des releases », Phase 8)* Documenter clairement la dépendance à `llc` + `gcc`, ou les embarquer dans l'archive.
  - [ ] `[P0]` Passer le dépôt en public.
- [ ] `[P1 ⚡]` **Vitrine du dépôt** :
  - [ ] `[P1 ⚡]` Héberger `docs/reference.html` sur **GitHub Pages** et mettre le lien dans la description du dépôt. *(Workflow `pages.yml` prêt ; activation par le mainteneur : Settings → Pages → Source : GitHub Actions, dépôt public requis.)*
  - [ ] `[P1 ⚡]` Description et *topics* GitHub : `programming-language`, `compiler`, `llvm`, `rust`, `sanskrit`, `devanagari`.
  - [x] `[P1 ⚡]` [`CONTRIBUTING.md`](CONTRIBUTING.md) (build, tests, conventions de commit, bilinguisme des exemples) et propositions de `good first issue` (fonctions `vakya`, exemples, `math` — création des issues GitHub à faire par le mainteneur).
  - [x] `[P1 ⚡]` Ranger `PLAN_P0.md`, `PLAN_P1.md` et `PLAN_P1B.md` dans `docs/` pour alléger la racine.
  - [x] `[P1 ⚡]` Guide de saisie : comment taper le Devanāgarī (claviers InScript / phonétique) et rappel que toute la syntaxe existe en translittération latine ([annexe D de `docs/reference.html`](docs/reference.html#d)).
  - [x] `[P1 ⚡]` FAQ préparée pour la question inévitable « est-ce seulement des mots-clés traduits ? » : ce que le sanskrit apporte (danda, chiffres, choix des noms, pistes morphologiques) et ce qui relève de la conception (modèle Goose, Data Stacks, concurrence structurée) ([`FAQ.md`](FAQ.md) / [`FAQ.fr.md`](FAQ.fr.md)).
- [ ] `[P0]` **Positionnement culturel explicite** (éviter toute lecture identitaire ou nationaliste du projet) :
  - [ ] `[P0]` Phrase de positionnement en tête du README (anglais et français) : Agni rend hommage au sanskrit comme **patrimoine linguistique** et à **Pāṇini** comme pionnier des grammaires formelles ; il ne prétend pas que le sanskrit soit supérieur à d'autres langues. *(fait en tête de [`README.md`](README.md) ; reste la version anglaise avec P0)*
  - [x] `[P0]` Entrée de FAQ qui désamorce le mythe « le sanskrit est la langue idéale pour les ordinateurs » (l'histoire de la NASA) : le choix est culturel et esthétique, pas une revendication technique ([`FAQ.md`](FAQ.md) / [`FAQ.fr.md`](FAQ.fr.md)).
  - [x] `[P1 ⚡]` Remplacer l'emoji 🕉️ (symbole religieux) devant « Bilingue Devanāgarī / Latin » dans le README par un emoji neutre (🔤 ou 📜). Le 🔥 d'Agni reste : c'est l'étymologie du nom.
  - [x] `[P1 ⚡]` Présenter Pāṇini sous l'angle de l'histoire des sciences : grammaire générative, notation souvent comparée à la BNF ([`README.md`](README.md), [`FAQ.md`](FAQ.md), [`FAQ.fr.md`](FAQ.fr.md)).
- [ ] `[P2]` **Réduire la friction d'essai** :
  - [x] `[P2]` Image Docker `agni` contenant `agnic`, `llc`, `gcc` et `std/` (`docker run … agnic run prog.ag`). *(Livré et vérifié : `Dockerfile` multi-étapes, `docker build -t agni .` puis `agnic run` dans l'image.)*
  - [ ] `[P2]` Publier l'extension [`editors/vscode-agni`](editors/vscode-agni) sur le VS Code Marketplace et Open VSX (créer l'éditeur `agni-lang`). *(Métadonnées et procédure de publication prêtes ; publication elle-même au mainteneur (identifiants publisher requis).)*
  - [x] `[P2]` Grammaire **Tree-sitter** (coloration dans Neovim, Helix, Zed, et sur GitHub via linguist plus tard). *(Livré : `editors/tree-sitter-agni/` (grammaire, parseur généré, surlignage vérifié sur les exemples).)*
  - [x] `[P3]` **Terrain de jeu en ligne** (*playground*) : serveur de compilation isolé (`agnic` + `llc` + `gcc` en bac à sable), ou exécution dans le navigateur si un backend WebAssembly voit le jour. *(Livré : `playground/`, serveur local borné temps/taille.)*
- [ ] `[P1]` **Lancement** :
  - [ ] `[P1]` Article de fond (blog, dev.to) : pourquoi Agni, Pāṇini et la grammaire comme système formel, le compilateur natif, le LSP écrit en Agni.
  - [ ] `[P1]` « Show HN: Agni – a natively compiled programming language in Sanskrit » sur Hacker News, et le même jour un post orienté conception sur r/ProgrammingLanguages.
  - [ ] `[P1]` Diffusion ciblée : r/sanskrit, r/developersIndia, communautés tech indiennes, enseignants et départements de sanskrit (Samskrita Bharati), communauté locale à Maurice.
  - [ ] `[P2]` Courte vidéo démo (écrire et compiler un programme en 60 secondes).
- [ ] `[P2/P3]` **Faire vivre le projet** :
  - [ ] `[P2]` Releases régulières avec `CHANGELOG.md` ; chaque version est une occasion d'annonce. *(`CHANGELOG.md` créé ; la cadence de releases reste au mainteneur.)*
  - [ ] `[P2]` GitHub Discussions (puis Discord si la communauté grandit).
  - [ ] `[P2]` Ajouter Agni sur Rosetta Code (quelques tâches classiques en Devanāgarī et en latin).
  - [ ] `[P3]` Proposer un exposé : meetup local, puis FOSDEM, PyCon India ou une conférence de langages.

---

## Phase 10 : Auto-hébergement (`agnic` écrit en Agni)

Réécrire le compilateur (environ 56 000 lignes de Rust : `typechecker.rs` et `codegen.rs` en font un peu plus de la moitié) en Agni, et qu'il se compile lui-même. Point favorable : `codegen.rs` produit l'IR LLVM **sous forme de texte** et ne lie aucune bibliothèque LLVM. Un compilateur en Agni n'a donc qu'à écrire des chaînes dans un `.ll`, puis à appeler `llc` et `gcc` comme aujourd'hui.

- [ ] `[P3]` **Prérequis du langage** (renvois vers les phases concernées) :
  - [x] Chaînes sur `u8` et tranches `T[:]` (lexer octet par octet sans recopie). *(P1, tâches 7 et 8)*
  - [x] Généricité `<T>` et `जाति<T>` (`Option` / `Result`) pour les listes de tokens et de nœuds et la propagation des erreurs. *(P1, tâche 9)*
  - [x] Disposition plate et promotion des `रूपम्` / `जाति` au retour d'un `क्षेत्र` (nœuds d'AST rendus par les fonctions du parser). *(P1, tâches 4 et 10)*
  - [ ] `dictionary<K, V>` à clés `u8[:]` (tables de symboles, de types, d'espaces de noms). *(Phase 6, P2 — `DictionaryStr<V>` à clés `u8[:]` copiées est livré, ligne 343 ; `K` générique reste)*
  - [x] `format()` / builders `u8[>..]` pour construire l'IR texte efficacement. *(Phase 6, P2 : `format()` typé livré en vague P2O ; les builders `u8[>..]` sont les `श्रेणी[u8]` ordinaires.)*
  - [x] `os` : arguments, fichiers, et lancement de `llc` / `gcc` (sous-processus, ou `extern fn` vers `posix_spawn`). *(Phases 5 et 6 — arguments, fichiers et sous-processus livrés (module `os`, `os_run` sur builtin `os_spawn` fork/execvp).)*
  - [ ] Syntaxe considérée comme figée : chaque rupture coûtera alors une migration de tout le compilateur.
- [ ] `[P3]` **Conception** :
  - [ ] AST et types en **arène** : nœuds stockés dans des `T[>..]` et désignés par des indices `u32`, ce qui évite les références récursives et colle au modèle par valeur d'Agni.
  - [ ] Diagnostics : reprendre le format de `codespan-reporting` (extrait, `^^^`, annotation secondaire) pour que les messages restent identiques d'un compilateur à l'autre.
  - [ ] Organisation : nouveau dossier `agnic/` (ou `selfhost/`) avec un module par passe : `lexer`, `parser`, `typechecker`, `codegen`, `driver`.
- [ ] `[P3]` **Portage incrémental, passe par passe** (chaque passe validée contre la version Rust avant de passer à la suivante) :
  - [x] **Lexer** : test d'équivalence (`selfhost/check-lexer.sh`) qui compare le flux de tokens des deux lexers sur tout le corpus `examples/`, `std/`, `lsp/`, `tests/programs/`, `tests/selfhost/` (482 fichiers balayés ; les deux fichiers rejetés par le lexer Rust, `stray_underscore.ag` et `float_literal_overflow.ag`, sont comptés à part). Rendu canonique partagé par `agnic lex` et `selfhost/lexer.ag`.
  - [x] **Parser** : sortie d'un AST sérialisé (texte) comparé à celui du parser Rust, plus les erreurs de `tests/programs/fail/`.
  - [ ] **Typechecker** : mêmes verdicts et mêmes messages sur `tests/programs/run/` et `fail/`.
  - [ ] **Codegen** : programmes de `tests/programs/` compilés par les deux compilateurs avec des sorties identiques en `-O0` et `-O2`.
  - [ ] Faire tourner le harnais `tests/e2e.rs` sur les deux compilateurs (variable d'environnement `AGNIC=…`).
- [ ] `[P3]` **Amorçage (*bootstrap*)** :
  - [ ] Stage 0 : `agnic` Rust compile `agnic.ag` → stage 1.
  - [ ] Stage 1 se compile lui-même → stage 2, puis stage 2 → stage 3 ; exiger que stage 2 et stage 3 produisent un `.ll` identique (point fixe).
  - [ ] Job CI dédié qui vérifie le point fixe à chaque commit.
  - [ ] Décider du sort du compilateur Rust : le geler comme stage 0 officiel, ou versionner une graine (IR `.ll` ou C généré) pour amorcer sans Rust.
- [ ] `[P3]` **Après l'auto-hébergement** :
  - [ ] Brancher le LSP ([`lsp/mukhyam.ag`](lsp/mukhyam.ag)) directement sur le lexer, le parser et le typechecker en Agni, sans passer par une crate Rust. *(rejoint « Serveur LSP complet », Phase 7)*
  - [ ] Annonce publique « Agni compiles itself », second temps fort après le lancement (Phase 9).
