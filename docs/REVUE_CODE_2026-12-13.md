# Revue de code complète — Agni (`agnic` v0.2.0)

- **Date** : 13 décembre 2026 — **Dépôt** : `/home/raj/Documents/code/perso/agni`, branche au commit `8ddfa89`.
- **Méthode** : 4 revues indépendantes en parallèle (frontend, typeur/monomorphisation,
  codegen/runtime C, CLI/LSP/fetch/tests/CI), relecture intégrale des fichiers cités,
  preuves par exécution de programmes minimaux sous `/tmp` pour les constats « critiques/hauts »,
  et vérifications propres du relecteur principal (suite de tests, métriques, sondes de récursion).
  Aucun code source n'a été modifié pendant la revue.
- **Relation avec `docs/REVUE_2026-12-13.md`** : un fichier du même jour, non tracké par git au
  moment de la revue (créé par une session parallèle), couvre en complément des points non
  reproduits ici (copie superficielle des payloads d'`जाति`, boucle `longret`+`defer`,
  contournement shared-nothing par conteneur de références, saturation regex,
  courses du runtime C, définition LSP vers la stdlib, croissance du dictionnaire).
  Les deux revues se corroborent sur `align(N)`, les invalidations BCE et `RelRef`.
  **Ce fichier-ci ne doit pas écraser celui-là.**

---

## État des corrections (13 décembre 2026)

Lecture seule lors de la revue, puis correction dans la foulée. Chaque point
corrigé a été reproduit avant correction et épinglé par un test de
non-régression ; le détail figure dans `docs/CORRECTIONS.md` §0.c et
`CHANGELOG.md`. `cargo test` (432 tests), `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, `gcc -Wall -Wextra -Wpedantic
runtime/runtime.c`, `selfhost/check-lexer.sh` et `(cd fuzz && cargo check)`
sont verts après correction.

| Point | Statut | Regression |
|---|---|---|
| C1 type d'index non lié à l'argument | corrigé | `fail/index_container_*`, `fail/index_invalidated_by_call` |
| C2 fait BCE périmé via alias | **non reproduit** (8 variantes rejetées ou protégées) ; comportement épinglé | `fail/bce_alias_mutation` |
| C3 raffinement après effet de bord | corrigé | `panic/flow_side_effect_in_condition`, `fail/checkfree_side_effect_condition`, `fail/null_after_call_in_condition`, `run/flow_side_effect_then_proof` |
| C4 RelRef après réassignation du pool | corrigé (contrôle à chaque déréférencement) | `panic/rel_ref_pool_reassigned`, `run/rel_ref_pool_follows_content` |
| C5 layout `align(N)` | corrigé (bourrages LLVM + indices par champ) | `run/align_nested_struct*`, test `emitted_struct_types_match_the_layout_model` |
| C6 récursion non bornée | corrigé (`MAX_NESTING_DEPTH` + pile du compilateur côté bibliothèque) | `fail/depth_*`, `run/depth_within_limit`, `tests/lib_api.rs` |
| H1 `match` sur type d'index | corrigé | `run/index_type_match` |
| H2 arité des files en monomorphisation | corrigé | `fail/queue_arity_new` |
| H3 supply-chain `fetch` | corrigé (verrou `agni.lock`, `--update-lock`) | `tests/fetch_remote.rs` |
| H4 NFC compositions exclues | corrigé | tests `lexer`, `run/unicode_nfc_runtime` |
| M1 algorithmes quadratiques | corrigé sauf point fixe interprocédural (reporté, `TODO.md`) | tests `lexer`, `resolve`, `ty` |
| M2 `align(N)` géant | corrigé (plafond 4096) | `fail/align_too_large` |
| M3 collision de symbole `export` | corrigé | `fail/export_namespace_runtime_symbol`, `fail/export_symbol_collision_ns` |
| M4 monomorphisation | corrigé | `run/generic_relref_*` |
| M5 fuite des canaux | **non traité** (exige une règle de possession ; bornes `pthread_*_init` vérifiées, limite documentée) | — |
| M6 globales `.so` sur thread étranger | corrigé | `tests/cli.rs` |
| M7 playground | corrigé | `playground/test_server.py` |
| M8 CI/release | corrigé | workflows, `Dockerfile`, `dependabot.yml` |
| B1 à B9 | corrigés (B9 : lexer à trois exemplaires reporté) | fixtures `fail/panic/run`, `tests/cli_format.rs`, `tests/lsp_framing.rs` |
| §6 monolithes | **non traité** (restructuration sans gain fonctionnel, reporté après la sûreté) | — |
| §7 angles morts | corrigés | voir ci-dessus |

---


| Contrôle | Résultat |
|---|---|
| `cargo test` | **376 tests verts** : 343 unitaires, 20 CLI (`tests/cli.rs`), 8 e2e (`tests/e2e.rs`), 5 API lib |
| Corpus e2e | 180 programmes `run/` (+`.stdout`), 168 `fail/` (+`.err`), 18 `panic/`, 6 `debug_panic/` — tous verts |
| `cargo fmt --check` | propre |
| `cargo clippy --all-targets -- -D warnings` | propre |
| `unsafe` Rust, `TODO`/`FIXME` en production | **0 occurrence** (grep, `src/` + `tests/` + `std/`) |
| Dette `.unwrap()`/`.expect()`/panic en production | ~248 `unwrap` / 175 `expect` (dont beaucoup en tests) ; 0 `todo!`, 76 `panic!` quasi tous en tests |
| Sonde récursion (vérifiée en propre) | `agnic check` sur 200 000 parenthèses imbriquées **et** sur somme plate de 200 000 termes → `thread 'agnic' has overflowed its stack`, abort code 134, malgré le thread à pile de 512 Mio (`src/main.rs:156`) |
| Volume | ~53 900 lignes Rust (`src/` 47 000 + `tests/`), runtime C 2 304 lignes, `std/*.ag` 4 474 lignes ; 3 dépendances directes (`Cargo.toml:11-14`) |

**Appréciation générale.** Le socle est sain et discipliné : suite complète verte,
`fmt`/`clippy -D warnings` propres, 0 `unsafe` Rust, CI épinglée par SHA avec
`--locked`, fuzzing lexer/parser/frontend en CI nocturne. La dette est concentrée
sur trois zones : (1) la **sûreté du BCE et des références relatives** — le typeur
accepte des programmes qui lisent/écrivent hors bornes sans panique ; (2) la
**robustesse du compilateur lui-même** — récursion non bornée partout dans la
chaîne, donc un fichier forgé tue `agnic` et le LSP ; (3) la **cohérence de
layout `align(N)`** entre le modèle de types et l'IR LLVM émis. S'y ajoutent une
supply-chain `fetch` sans intégrité et des monolithes de plusieurs milliers de
lignes qui rendent chaque correctif risqué.

---

## 1. Critiques — programmes invalides acceptés (sûreté mémoire)

### C1. Type-index `T in conteneur` : conteneur jamais lié à un argument réel

- `src/typechecker.rs:1960-1974` (`validate_type`) ignore le champ `container`
  (`container: _`) : un conteneur inexistant, futur ou scalaire passe.
- À l'appel, `accepts` (`:3550-3559`) puis `index_proven_for` (`:3764-3777`)
  réinterprètent le nom **dans l'environnement de l'appelant**, sans substitution
  paramètre→argument ; `index_is_proven` (`:3804-3808`) fait ensuite confiance à
  la coïncidence de noms dans l'appelé.
- **Preuve** : `checkfree f(big: shreni[…], i: u32 in big)` appelé avec
  `f(small, i)` où la preuve `i < big.dairghyam()` porte sur une *autre* variable
  `big` (10 éléments) que l'argument `small` (1 élément) : `check` accepte,
  `run` rend `v=0` (lecture hors bornes) au lieu de paniquer. Une déclaration
  `f(i: u32 in a, a: …)` jamais appelée passe aussi `check`.
- **Reco** : lier le conteneur à l'*identité* du paramètre, substituer à chaque
  appel, rejeter tout conteneur qui n'est pas un paramètre/conteneur local.

### C2. Faits BCE périmés après mutation via alias

- `FieldAssign` (`src/typechecker.rs:5838-5843`) invalide par la seule racine
  *syntaxique* (`invalidate_root(r)`), alors que les faits sont clés par lieu
  syntaxique (`expr_key`, `:3716-3736`). La branche `through`
  (`:5808-5824`) retourne même sans aucune invalidation.
- **Preuve** : `nishchayam(i < b.items.dairghyam()); rb.items = [99];` avec
  `rb = &b` : en `checkfree`, l'indexation suivante est acceptée et lit hors
  bornes (`v=0`, `len=1`). Le contrôle direct `b.items = [99];` est rejeté —
  seul l'alias contourne.
- **Reco** : invalider via la racine *résolue* (pointeur suivi :
  `invalidate_place_and_pointee`, `:4489`, inutilisé ici), ou clé les faits par
  identité de stockage résolu.

### C3. Raffinements de flot réinsérés après effets de bord dans la condition

- Assert (`src/typechecker.rs:6760-6771`), `if` (`:8701-8705`), `guard`
  (`:6358-6370`) : `refine_bounds` (`:3820-3892`) / `refine_null`
  (`:3669-3708`) sont appliqués *après* `check_expr(cond)`, en collectant les
  atomes syntaxiquement, sans tenir compte des mutations déjà survenues pendant
  le contrôle de la condition.
- **Preuves** : (a) `nishchayam(i >= 0 && i < a.dairghyam() && a.pop() >= 0);
  a[i]` en `checkfree` : accepté, lit l'emplacement périmé `30` avec `len=2`
  (le même `pop` en instruction séparée est rejeté). (b)
  `yadi (b.r != null && vide(&b)) { b.r.v }` où `vide` met `b.r` à `null` :
  accepté au typage, **crash à l'exécution** (déréférencement de `null`).
- **Reco** : ne raffiner que les atomes précédant le premier sous-effet mutateur,
  ou exiger des conditions pures pour tout raffinement.

### C4. `RelRef` : déréférencement hors bornes silencieux après réassignation du pool

- `relref_to_ptr` (`src/codegen.rs:246-297`) n'effectue aucun contrôle de
  longueur et émet un `getelementptr inbounds` (`:279`), base du pool résolue à
  chaque déréférencement (`:7203-7223`) ; le seul contrôle est à la création
  (`:2111-2142`).
- **Preuve** : `r = &pool[2]`, puis `pool = [77];` (réassignation acceptée),
  puis lecture de `r` → affiche l'ancienne allocation `30`, écriture
  `r = 999` dans le vide, aucun panic.
- **Impact** : lecture/écriture hors allocation logique depuis du code sûr ;
  le GEP `inbounds` produit du poison LLVM (comportement indéfini exploitable
  par `opt`/`llc` à `-O2`).
- **Reco** : revalider l'offset contre la longueur courante à chaque
  déréférencement, et/ou interdire la réassignation d'un pool tant qu'une
  `RelRef` vivante le vise ; retirer `inbounds` tant que la borne n'est pas
  prouvée au point d'usage.

### C5. Incohérence de layout `align(N)` : `sizeof` ≠ allocation LLVM, copies trop longues

- Émission des types struct sans bourrage inter-champs ni d'en-tête borné
  (`src/codegen.rs:830-864`, `:986-988` : `BoundedArray` émis `{ i64, [k x T] }`),
  alors que le layout (`src/ty.rs:443-457,570-593`) insère un bourrage
  d'alignement déclaré. Les copies se font à la taille du layout
  (`src/codegen.rs:6396`, `runtime/runtime.c:1547`).
- **Preuve** (IR `-O0`) : pour `Outer { a, s: S, b }` avec `S = align(16){x}` :
  `matra(Outer)` affiche **48**, mais `%struct.Outer = type { i64, %struct.S, i64 }`
  = **32 octets** ; `agni_task_spawn(..., i64 48)` puis `agni_task_await_into`
  recopie 48 octets dans un alloca de 32 → **débordement de pile de 16 octets**
  à chaque `await`. Idem `S[..2]` borné : 48 annoncés / 40 alloués.
  Corroboré par `docs/REVUE_2026-12-13.md` §1.1 (align 64 imbriqué : 128 annoncés
  pour 72 octets LLVM).
- **Reco** : unifier les deux layouts (émettre les champs de bourrage LLVM
  correspondant au layout retenu, patron déjà utilisé pour le bourrage terminal
  `:833-856`), ou rejeter `align(N)` imbriqué au typage en attendant ; test
  `sizeof(T) == taille LLVM` pour les types `align>8` imbriqués.
---

## 2. Critique — le compilateur crashe sur entrée forgée

### C6. Récursion non bornée dans toute la chaîne (parser, résolveur, typeur, codegen)

- Aucun compteur de profondeur dans `Parser` (`src/parser.rs:205-228`) :
  parenthèses (`:3646-3652`), unaires (`:3247,3271,3285,3293`), blocs
  (`:2915-2922`), appels imbriqués, `else if` (`:2895`), motifs `&`
  (`:2293,2307`), types génériques (`:1868,1909,1920,1996-2001`), imports
  (`:876`). Pire, la profondeur d'AST croît *sans* récursion du parseur via les
  boucles itératives (suffixes de type `:1741-1848`, chaînes postfixes
  `:3310-3425`, chaînes `as` `:3216-3233`) — et `Drop`/`Clone`/`Eq`/`Display`
  dérivés sur l'AST (`src/ast.rs`) sont eux aussi récursifs.
- En aval, même absence de borne : `resolve::expr_kind` (`src/resolve.rs:536`),
  `check_expr` (`src/typechecker.rs:7983`), `generate_expr`
  (`src/codegen.rs:7051`), `collect_longret_expr` (`:649-742`). Seul
  `const_eval` est borné (`src/const_eval.rs:21,287-303`, 256).
- **Preuves convergentes des 4 revues + vérification propre** : 20 000
  parenthèses → abort dès le debug ; 200 000 → abort aussi en release ;
  somme plate `1+1+…` : 8 000 termes acceptés, 12 000 → stack overflow dans le
  typeur, 200 000 → abort vérifié en propre. Le thread CLI à 512 Mio
  (`src/main.rs:153-166`) ne fait que reculer le seuil ; en bibliothèque/libFuzzer
  (pile par défaut), le seuil est bien plus bas.
- **Impact** : crash du compilateur et du LSP sur fichier hostile ou document
  édité à la frappe ; contredit l'invariant « jamais un panic » affiché par les
  cibles fuzz (`fuzz/fuzz_targets/fuzz_parser.rs`). Aucun diagnostic récupérable.
- **Reco** : garde de profondeur unique au parseur (compteur + restauration),
  incrémentée dans `parse_expr`, `parse_type`, `parse_pattern_atom`,
  `parse_block_expression`, `parse_import`, **et** comptage de l'enchaînement
  dans les boucles postfixe/`as`/suffixes de type (profondeur d'AST construite,
  pas seulement d'appels) ; limite ~256–512 rendue en `Diag` ; même garde
  partagée côté résolveur/typeur/codegen, plus `Drop` d'AST non récursif.

---

## 3. Hauts — panics du compilateur et supply-chain

### H1. `match` sur un type-index → `unreachable!`

- `is_integer()` inclut `Type::Index` (`src/ty.rs:280-282`) ; les bras entiers
  de `check_match` ne gèrent que `Type::Int` et paniquent sinon
  (`src/typechecker.rs:7803-7806`, même patron `:7360`, `:7374`).
- **Preuve** : `pariksha i { 0 => … }` avec `i: u32 in a` → panic `is_integer`
  (exit 101). **Reco** : déballer `Index { base, .. }` avant le `match`, ou
  restreindre le test à `Int`.

### H2. Arity des files typées non vérifiée avant indexation en monomorphisation

- `args[0]`/`args[1]` sans contrôle d'arité (`src/monomorph.rs:2950,2965-2980`),
  alors que le typeur vérifie (`src/typechecker.rs:10198`, `arity()`) — mais la
  monomorphisation tourne **avant** le typeur (`src/compiler.rs:738-743`).
- **Preuves** : `queue_new<purnanka>()`, `queue_send(q)`, `queue_recv(q)` →
  panics « index out of bounds » (exit 101). **Reco** : mêmes gardes d'arité que
  `check_queue_call` en tête de `lower_call`.

### H3. Supply-chain `fetch` distant/transitif sans intégrité ni confirmation

- `src/fetch.rs:332-333` clone `--branch <version>` (tag/branche mutable,
  profondeur 1) ; `:445-453` suit automatiquement les imports versionnés des
  paquets installés. Probe vérifiée : un paquet cloné contenant
  `sub/evil.ag` avec `aayaata z from "https://example.com/evil@v9"` déclenche un
  second `git clone` sans aucune confirmation. Aucun lockfile/checksum/signature
  dans `src/fetch.rs`.
- **Atténuant vérifié** : `fetch` n'exécute pas le code cloné (lexage seul,
  `:439-444`) ; le risque se matérialise au `agnic run` suivant, qui résout
  `.agni-packages/` (`src/compiler.rs:500-504`). Le clonage lui-même est durci :
  argv sans shell, `--` avant le dépôt (`src/fetch.rs:313-337`),
  `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_ALLOW_PROTOCOL=https:ssh`, hooks
  neutralisés (probe : hook `post-checkout` jamais exécuté), `http://` et
  identifiants intégrés refusés (`:31-97`), symlinks exclus (`:179-189`).
- **Impact** : compromission/détournement d'un dépôt ou d'un tag ⇒ exécution de
  code arbitraire chez l'utilisateur qui `fetch` puis `run` ; amplification
  transitive silencieuse.
- **Reco** : lockfile (`agni.lock`) épinglant SHA de commit + hash des fichiers,
  résolution par SHA, confirmation explicite pour tout nouveau dépôt distant.

### H4. Équivalence NFC rompue pour les compositions exclues (devanāgarī)

- `normalize_nfc` ne décompose que les singletons (`src/lexer.rs:808-812`) puis
  compose ; pour les compositions *exclues* Unicode, la forme précomposée reste
  précomposée alors que la forme décomposée reste décomposée.
- **Preuve** : `"\u0958"` → `Ident` d'1 caractère, `"\u0915\u093C"` → 2
  caractères, alors que le NFC Python des deux est identique. La table contient
  pourtant la décomposition canonique (`src/unicode_nfc.rs:2489`) et
  `canonical_decomposition` (`:3199`), jamais utilisée par `normalize_nfc`.
- **Impact** : un même identifiant (lettres devanāgarī à nukta, aussi grec
  U+1F71…) ou un même littéral de chaîne désigne deux valeurs distinctes selon
  l'éditeur utilisé. Le test (`src/lexer.rs:1650-1651`) épingle la forme
  décomposée sans tester l'équivalence.
- **Reco** : expansion canonique complète (réutiliser la logique NFD, ligatures
  exceptées) puis réordonnancement + composition ; tests d'équivalence sur les
  plages exclues (0958-095F, 1F71…).
---

## 4. Moyens

### M1. Algorithmes quadratiques/cubicues sur entrées forgées (DoS temporel)

- **Réordonnancement Unicode en bulles** (`src/lexer.rs:813-827`, dupliqué
  `:901-915`) : starter + 5 000 marques → 0,11 s ; 20 000 → 1,49 s ;
  50 000 → 9,13 s en release. Appliqué à chaque identifiant et littéral.
  **Reco** : trier chaque segment suivant un starter (`sort_by_key`, classes ≤ 256).
- **Scans linéaires répétés du parseur** : doublons de paramètres par `contains`
  sur `Vec` (`src/parser.rs:1509-1514`), candidat `$T{n}` cherché par scan à
  chaque paramètre non typé (`:1603-1611`, inutile : `$` ne peut pas apparaître
  dans un identifiant source). Fonction à 50 000 paramètres non typés :
  2,99 s en release (≈ ×12 pour ×2,5 de taille). Chaîne d'imports : clone de
  toute la pile à chaque niveau (`:859-860`) — 20 000 fichiers chaînés > 30 s.
  **Reco** : `HashSet` auxiliaires, pile d'imports partagée `push`/`pop`.
- **Expansion d'alias exponentielle** (`src/resolve.rs:223-334`, aucun mémo ni
  budget) : alias `vidhi` dédoublants, n=14 (~600 o de source) → 7,7 s, n=18 →
  timeout. **Reco** : expansion mémoïsée + budget de taille.
- **Chaîne de structures cubique** (`check_inline_size`, `src/ty.rs:477-559`,
  `visiting.iter().any` linéaire à chaque niveau, répétée pour *chaque*
  structure) : 1 000 structures → 1,8 s, 2 000 → 8,6 s.
  **Reco** : `HashSet` + mémoïsation des tailles.
- **Point fixe interprocédural quadratique** (`src/typechecker.rs:2951-3026`) :
  tous les corps re-typés à chaque tour, `summaries.clone()` (`:2959`),
  propagation d'au plus un arc par tour. Chaîne d'appels ×2 ⇒ temps ×4.
  **Reco** : propagation dans le tour courant (ordre topologique) ou file de travail.

### M2. `align(N)` géant : crash de `opt`/`llc` sur programme accepté

- Puissance de deux exigée sans plafond (`src/parser.rs:913-928`), taille inline
  ≤ 64 Mio (`src/ty.rs:473`), champ de bourrage `[N x i8]` émis
  (`src/codegen.rs:853-854`). **Preuves** : `align(1048576)` + variable locale →
  `opt` tué (137) à `-O2`, `llc` segfault (139) à `-O0` ; `align(16777216)`
  passe `agnic check` ; tableau fixe de 64 Mio → compilation > 120 s.
  **Reco** : plafonner `align` (ex. ≤ 4096) au parseur/typeur.

### M3. Collision de symbole `export` : le contrôle vérifie le nom, pas le symbole publié

- Comparaison sur `func.name` côté typeur (`src/typechecker.rs:2454,2460-2471`)
  vs symbole publié `namespace_nom` côté codegen (`src/codegen.rs:10504-10516`).
  **Preuves** : `namespace agni; export fn init()` et `a::x_y` + `a_x::y` →
  `check` OK, puis `opt` : *invalid redefinition*. **Reco** : calculer le symbole
  publié côté typeur et vérifier l'unicité sur cette forme.

### M4. Monomorphisation : collision de clé et formes non substituées

- `type_key` ignore `RelRef.is_const` (`src/monomorph.rs:246-258`, motif `..`) :
  `Holder<T>{r:T}` instanciée `purnanka&<u32 in pool>` mutable puis `const …`
  (et inverse, deux ordres testés) → programmes légitimes rejetés à tort.
  **Reco** : inclure `is_const` dans `type_key`.
- `instantiate_type` (`:949-1022`), `subst_type_rec` (`:1447-1505`),
  `unify_type` (`:3394-3466`) : pas de bras `RelRef` (ni `Index`/`Vidhi` pour
  `unify`). `rupam H<T>{ r: T&<u32 in pool> }` explicite `H<purnanka>` → rejet
  « type inconnu 'T' » ; en inférence → « impossible de déduire 'T' ».
  **Reco** : ajouter les bras manquants (pointeé/base) aux trois fonctions.
  (Corroboré par `docs/REVUE_2026-12-13.md` §2.2, qui ajoute le cas `>>` non
  scindé dans `queue_new<nadi<…>>` et le mot-clé `from` interceptant une variable.)

### M5. Fuite mémoire des canaux et files typées (aucune libération possible)

- `agni_nadi_new` (`runtime/runtime.c:1714-1739`) et `agni_tqueue_new`
  (`:1610-1640`) allouent en `mmap` « jamais libérés » ; aucun `*_free`,
  `close` ne pose qu'un drapeau (`:1692-1699`) ; `pthread_mutex_init`/
  `cond_init` non vérifiés pour les files (`:1636-1638`, contrairement aux canaux).
  **Preuve** : 600 000 créations de canaux sous `ulimit -v 2GiB` → panic
  d'allocation. **Reco** : libération à la fermeture quiescente (comptage de
  références) ou liaison à la portée ; vérifier les retours `pthread_*_init`.

### M6. `.so` : globales non initialisées sur les threads C étrangers

- `agni_init()` n'est appelé que dans `main` (`src/codegen.rs:3305-3311`) et le
  constructeur de chargement (`:938-947`) ; l'exécution des initialiseurs est
  gated par thread (`runtime/runtime.c:311-317`). **Preuve** : `.so` avec
  `global g = 42` et `export get_g()` via ctypes : thread principal → 42,
  thread Python séparé → **0**. **Reco** : `agni_init()` idempotente à l'entrée
  des fonctions exportées, ou refus explicite documenté.

### M7. Playground web : environnement complet du serveur hérité par le code soumis

- `playground/server.py:102` lance `agnic` avec `env={**os.environ, …}` ; le
  binaire compilé hérite de l'environnement (`src/compiler.rs:228`, aucun
  `env_clear`) et le langage expose `os_env(nom)` (`std/os.ag:3-5`). Tout secret
  de l'environnement du serveur est lisible via `POST /compile` (le modèle
  same-user est documenté, cette fuite ne l'est pas).
  **Reco** : environnement minimal en allowlist (`PATH`, `AGNI_STD_DIR`,
  `AGNI_NO_CACHE`, `NO_COLOR`). (La revue parallèle §2.6 ajoute : corps lu
  *après* acquisition du sémaphore, `Origin` comparé au seul hostname.)

### M8. Hygiène CI/release : artefacts non signés, images flottantes, pas d'audit

- `tar.gz` publiés sans checksum ni attestation (`.github/workflows/release.yml:49,71-76`) ;
  `Dockerfile:9,16` images sans digest ; `apt-get install llvm` /
  `brew install llvm` flottants (`ci.yml:43,116`) ; aucun `cargo audit`/`deny` ;
  Dependabot limité à `github-actions` (pas cargo/docker).
  **Reco** : `sha256sum` + provenance, images épinglées par digest, audit
  hebdomadaire, Dependabot étendu. (Les actions sont en revanche toutes épinglées
  par SHA complet et les permissions sont minimales — à conserver.)
---

## 5. Basses et mineurs

### B1. Limites runtime des globales non probées à la compilation

128 slots / 64 initialiseurs (`runtime/runtime.c:280-308`), aucun contrôle
équivalent côté compilateur : 65 globales → `check` OK, `run` panique au
démarrage (`trop d'initialiseurs`). **Reco** : erreur de compilation au-delà.

### B2. Récursion runtime profonde : SIGSEGV brut + core dump

Aucun compteur de profondeur d'appels (`agni_frame_push`,
`runtime/runtime.c:89-95` ; marqueurs émis seulement en debug,
`src/codegen.rs:440-442`). **Preuve** : récursion de profondeur 2 000 000 →
signal 11, core dump, code 139, aucun message Agni. **Reco** : compteur TLS
toujours actif avec panic au-delà d'un seuil.

### B3. `fork`+`execvp` en processus multithread ; handler de panic non sûr

- `runtime/runtime.c:1971-1984` : `execvp` n'est pas *async-signal-safe* (verrou
  malloc détenu par un autre thread au `fork` ⇒ deadlock rare). Non reproduit
  en 300 itérations, risque réel. **Reco** : `posix_spawn` ou `vfork`+`execve`
  direct (`argv` pré-construit `:1937-1953`).
- Handler de panic (`:109-146`) : `fprintf`+`backtrace`+`exit(1)` depuis
  n'importe quel thread pendant que les concurrents bouclent en `pause()`.
  **Reco** : `write(2)` puis `_Exit(1)`, attente bornée.

### B4. Caches du compilateur : clés FNV-1a, outils non versionnés

Clés sans version de `gcc`/`llc` ni cible (`src/compiler.rs:645-668,1290-1304`),
hits crus sur `len > 0`, permissions d'un répertoire de cache préexistant non
corrigées (`:596-609`). **Reco** : inclure `--version` des outils dans les clés,
`chmod 0700` forcé.

### B5. LSP : framing invalide = sortie silencieuse ; refresh global à chaque frappe

- `read_message` renvoie `None` sur en-tête > 64 Kio, `Content-Length` absent,
  corps > 64 Mio ou UTF-8 invalide (`src/lsp.rs:75-105`) et le serveur sort
  sans répondre (`:49-51`). Probe : message sans `Content-Length` → exit 1,
  aucun `stderr`. Le corps est alloué d'un bloc (`vec![0u8; len]`, `:102`).
  **Reco** : erreur `-32700` avant fermeture, plafond abaissé, lecture par morceaux.
- À chaque `didOpen`/`didChange`, `refresh_all_diagnostics` recompile **tous**
  les documents ouverts (`src/lsp.rs:281-288`, overlays clonés `:288`, `:1026`).
  **Reco** : debounce + invalidation par graphe d'imports.

### B6. CLI `format` : écriture non atomique, suit les symlinks, erreur avalée

`fs::write` direct (`src/main.rs:269-271`), erreur réduite à « Impossible
d'écrire » sans cause `io`. Probe : `agnic format lien.ag` (symlink) réécrit la
cible. **Reco** : temporaire + rename atomique, politique symlink explicite,
erreur détaillée.

### B7. Diagnostics : fuites `{:?}`, spans faux, tranches non bornées

- Messages quasi bruts : « attendu **Semicolon** » (`src/parser.rs:314-317`),
  `Ident("xyz")`/`Some(…)` (`:530,542`), dump `ExprKind` complet avec
  `Span { file: 0, … }` pour une cible d'assignation invalide (`:2624-2627`),
  dont le span pointé est le `;` final plutôt que la cible. Jetons synthétiques
  de `expect_gt` : colonne décalée d'un caractère (`:339-365`).
- Positions lexer : échappement fautif ancré au guillemet ouvrant plutôt qu'au
  `\` (`src/lexer.rs:616-619,652-656`) ; commentaire `/*` non fermé souligné
  jusqu'à EOF (`:142-144`) au lieu des 2 caractères d'ouverture.
  **Reco** : spans ciblés (`Diag::error(...).with_span(…)`), Display borné des
  jetons (réutiliser `src/token.rs:177-292`), tests vérifiant
  `span.start == début de la cible` et absence de `Span {` dans les messages.
- `strip_trailing_position` (`src/diag.rs:242-249`) tranche avant le garde-fou :
  un message finissant par « à 2 » panique (slice). Latent — aucun producteur
  actuel ne termine ainsi — mais à corriger (`tail.get(line + 1..)`).
- `codespan()` clone toutes les sources à chaque diagnostic (`src/diag.rs:282-286`) ;
  déduplication des warnings en O(w²) (`:56`) ; `&text[..span.start]` non
  protégé contre une frontière non-caractère (`:72`, champs publics).
- Doc fautive : le commentaire du thread à grande pile (`src/main.rs:109-114`)
  est placé au-dessus de `format_token_kind` (`:121`) auquel Rust l'attache —
  il décrit en fait `main` (`:153`). À déplacer.

### B8. Sémantiques de littéraux à trancher/documenter

- `\xNN` dans les chaînes : `"\x80\xFF"` produit les points de code U+0080/
  U+00FF (4 octets UTF-8), pas les octets bruts annoncés par le test
  (`src/lexer.rs:637-638,1479`) — impossible de représenter l'octet 0x80-0xFF.
  Le littéral caractère suit lui une vraie sémantique `u8`. **Reco** : trancher
  et documenter (point de code U+00NN, corriger test + spec).
- Flottants hors plage acceptés en silence : `1e9999` → `inf`, `1e-9999` → 0
  (`src/lexer.rs:776-778`), divergence possible `value`/`text` en aval, alors
  que les entiers > u64 sont rejetés. **Reco** : rejeter les littéraux non finis
  parsés, ou documenter+tester la saturation.
- Littéral caractère : un saut de ligne brut est accepté (`'\n'` = 10) ;
  message `''` → « trouvé ''' » confus (`src/lexer.rs:520-528`).

### B9. Divers code

- **Fetch** : destination « fichier `.ag` » construite brute
  (`src/fetch.rs:356-360`) quand les répertoires passent par
  `sanitized_package_name` (`:283-287`) ; reconstruction du chemin
  `.agni-packages` tripliquée (`fetch.rs`, `src/compiler.rs:500-504`,
  `src/parser.rs:161-180`). **Reco** : fonction unique + sanitizer partout.
- **Validation du nom de bibliothèque** en trois exemplaires à jeux de
  caractères divergents (`src/parser.rs:1347-1357`, `src/compiler.rs:910-924`,
  `:321-352`) : `+` accepté par `check`, rejeté tardivement au lien.
- **Imports** : confinement incohérent — forme versionnée stricte
  (`src/parser.rs:140-148`) mais chemin absolu et `../` acceptés par
  `resolve_import_path_in` (`:191-202`), même après préfixe `std/` ; fichier
  importé enregistré sous le chemin tel qu'écrit (`:855`), diagnostics ambigus.
  **Reco** : documenter le modèle de menace ; nommer le lexer avec le chemin résolu.
- **`Parser::peek` panique sur vecteur vide** (`src/parser.rs:270-273`,
  `len() - 1` en underflow) : inatteignable via CLI/fuzz (le lexer produit
  toujours `Eof`), mais `Parser::new` est public sans invariant documenté.
  **Reco** : injecter un `Eof` synthétique dans les constructeurs.
- **Lexer coûteux** : source en 3 exemplaires (`Vec<(usize,char)>`
  `src/lexer.rs:22-23` + registre `src/diag.rs:86-91`), `normalize_nfc`
  allouée par identifiant (`:1082`) puis ré-allouée (`:1184`), mots-clés
  scannés linéairement (~53 entrées, `:1179`). **Reco** : curseur sans `Vec`,
  court-circuit ASCII, `HashMap`/`OnceLock` (patron déjà présent `:1010-1078`).
- **Clonages redondants** : 52 `advance().clone()` alors qu'`advance` rend déjà
  un `Token` possédé (`src/parser.rs:283-293`). `normalize_nfd`
  (`src/lexer.rs:864-917`) sans appelant Rust hors tests alors que son doc le
  présente comme oracle du runtime — risque de divergence silencieuse.
  Duplication : extraction du nom recopiée ~10 fois, `parse_function`/
  `parse_case_function` quasi dupliquées (`:1165-1317`), doc-comments
  `parse_defer`/`parse_guard` croisés (`:2931-2964`).
- **Nettoyage paresseux en monomorphisation** : pile/`in_progress` non défaits
  sur les chemins `?` (`src/monomorph.rs:1083-1126`, `:1234-1238`) — inoffensif
  aujourd'hui (toute erreur avorte la passe), latent si un rattrapage arrive.
  Garde RAII recommandée. `const_eval` : `as_int`/`as_float` en `unreachable!`
  (`src/const_eval.rs:491,499`) — sûrs via les invariants actuels de
  `common_type`, fragiles à toute évolution.
---

## 6. Maintenabilité : les monolithes

Fonctions les plus longues (mesurées) :

| Fonction | Lignes | Emplacement |
|---|---|---|
| `check_statement` (typeur) | ~1 784 | `src/typechecker.rs:5003-6786` |
| `check_expr` (typeur) | ~1 092 | `src/typechecker.rs:7983` |
| `check_method_call_inner` | ~536 | `src/typechecker.rs:9616` |
| `generate_statement` | ~904 | `src/codegen.rs:4193` |
| `generate_expr` | ~839 | `src/codegen.rs:7051` |
| `generate_call` | ~765 | `src/codegen.rs:8611` |
| `compose_pair` / `canonical_singleton` (tables) | ~1 873 / ~1 062 | `src/unicode_nfc.rs:264,2137` (données, acceptable) |

Signaux associés (grep en production) : ~250 `.clone()` et 39 `HashMap` dans le
typeur, ~198 `.clone()` dans la monomorphisation (clonages de corps entiers par
site d'appel : `src/monomorph.rs:1177,1237,3028,3056`) ; 7 bras quasi identiques
de familles de conteneurs dans `compatible` (`src/typechecker.rs:3982-4068`) ;
cinq récursions parallèles sur le graphe de types (`holds_ds_rec:3289`,
`contains_pratijna_rec:3342`, `type_contains_ref:3386`, `ty_contains_view_rec:7046`,
plus `layout_*`/`check_inline_size` de `src/ty.rs` aux stratégies d'overflow
différentes) ; double gestion `RelRef` divergente (`accepts:3498` vs
`compatible:3903`) — c'est exactement le genre de duplication qui a produit
C2/C3 ; dispatch conteneur→pointeur recopié 4 fois dans le codegen
(`src/codegen.rs:2855-2889,4468-4492,4865-4889,7730-7748`).

**Reco** : découper `check_statement`/`check_expr`/`generate_*` par construction
(expressions, assignations, appels, motifs) avec des contextes explicites —
chaque découpage doit s'accompagner des preuves C1–C5 en tests de régression,
car ce sont ces fonctions qui portent les invariants BCE/échappement.

---

## 7. Angles morts de tests/CI (vérifiés)

- **Fetch distant** : seuls scan/validation unitaires
  (`src/fetch.rs:500-551`) et registre local (`tests/cli.rs:833,964`) sont
  testés ; aucun test du clonage réel ni du transitif (cf. H3, probe manuelle).
  **Reco** : test d'intégration avec faux `git` dans `PATH`, déterministe.
- **LSP** : seuls des messages valides sont couverts
  (`src/lsp.rs:1532`, `tests/cli.rs:558`) ; aucun frame malformée (cf. B5).
- **Jamais exercés en CI ni en tests** : `playground/server.py`, `Dockerfile`
  (`docker build`), `selfhost/check-lexer.sh` (qui itère en outre sur
  `$(find …)` non quoté, ligne 20), génération tree-sitter. Dérive indétectée.
  **Reco** : jobs CI `docker build` + smoke, `check-lexer.sh`,
  `tree-sitter generate --check`, smoke HTTP du playground.
- **Couverture ciblée manquante** pour C1–C6, H4, M1 (profondeur, équivalence
  NFC exclue, perf combinantes/imports), `\x80`, débordement flottant.
- Le harnais `fuzz_frontend` tourne sur la pile par défaut alors que le pilote
  monte à 512 Mio : un crash du harnais ne prouve rien sur le pilote
  (déjà noté dans `docs/REVUE_2026-12-13.md` §2.7).

---

## 8. Points vérifiés sains (ne pas rouvrir)

- **Backend LLVM** : division/modulo gardés release incluse, dont `MIN / -1`
  (`src/codegen.rs:6980-7042`) ; overflow signé debug par intrinsics à la
  largeur exacte (`:6938-6975`) ; shifts masqués (`:8202-8222`), jamais de
  poison ; float→int saturant, NaN→0 sans UB (`:8401-8463`) ; échappement des
  chaînes en `\XX` systématique (`:10451-10466`), symboles manglés injectifs
  (`:10471-10481`), `extern`/lib validés au parseur **et** au compilateur —
  **aucune injection** trouvée via noms/chaînes ; format `printf` validé par le
  typeur (`%n`, `%*d` rejetés), aucun mismatch varargs exploitable.
- **Runtime C** : zéro `malloc` résiduel ; pile DS bornée + page de garde
  (`runtime/runtime.c:406-422,231-244`) ; tailles vérifiées avant chaque
  multiplication (arènes, canaux, files) ; tampons Unicode **prouvés**
  suffisants sur les tables livrées (expansion max : 4 points de code,
  ≤ 8 octets/octet d'entrée — calcul exhaustif sur `unicode_decomp.h`).
- **Compilateur** : répertoires temporaires atomiques `0700` nettoyés par RAII
  (`src/compiler.rs:1126-1169`), publication de cache par `rename`, refus
  d'écraser la source (`:984-1031`), commandes externes toujours en argv
  séparés (aucun shell).
- **Tables Unicode** saines : 1 035 singletons et 1 046 décompositions
  canoniques triées, complétude vérifiée contre Python `unicodedata` ;
  équivalences hangul/ligatures/latin OK. La couverture est un sous-ensemble
  documenté (`src/unicode_nfc.rs:1-6`).
- **Borns entières lexer** : rejet propre > u64, hexadécimal borné, séparateurs
  `_` entre chiffres seulement, exposant sans chiffres rejeté, `i64::MIN`/`u64`
  (`src/lexer.rs:687-761`) ; chiffres devanāgarī mixtes acceptés.
- **LSP robustesse JSON** : JSON invalide → `-32700` et continuation
  (`src/lsp.rs:52-61`) ; positions absurdes, types faux, caractères hors BMP →
  aucun panic (probes) ; indexages octet gardés (`:715-723,1290-1294`).
  Aucune désérialisation dangereuse (`serde_json::Value` seul dans le LSP).
- **Fetch (clonage)** : argv durci, `--` avant le dépôt,
  `GIT_ALLOW_PROTOCOL=https:ssh`, hooks neutralisés, pas de sous-modules —
  probe confirmée, injection de commandes non observée. Le problème est
  l'*intégrité* (H3), pas l'exécution immédiate.
- **CI** : actions épinglées par SHA complet, permissions minimales
  (`contents: read` par défaut, `write` limité au job release), `--locked`
  partout, image Docker non-root (uid 1000). Hygiène dépôt propre : aucun
  `target/`, `*.o`, `__pycache__` trackés.
- **Stdlib** : `json.ag` borné en profondeur (128), budgets anti-ReDoS dans
  `regex.ag:17-19,687-703`. (La saturation regex signalée §1.7 de la revue
  parallèle reste à corriger côté émission des quantifieurs.)
- Reviewer note : `cargo audit` et `cargo llvm-cov` ne sont pas installés dans
  l'environnement de la revue ; pas de mesure de couverture chiffrée ici.

---

## 9. Plan d'action prioritaire consolidé

1. **BCE/type-index (C1–C3)** — substitution du conteneur par identité,
   invalidation par racine résolue, conditions pures exigées pour raffiner.
   Tests de régression par contre-exemple fourni dans chaque constat.
2. **Profondeur d'AST bornée (C6)** — garde unique au parseur (y compris
   enchaînements itératifs) + gardes résolveur/typeur/codegen + `Drop` non
   récursif. Condition de l'invariant fuzzing.
3. **Layout `align` (C5, M2)** — unifier modèle `ty.rs` et IR LLVM, ou rejeter
   `align(N)` imbriqué et `align` > 4096 au typage en attendant.
4. **`RelRef` (C4, M4)** — revérification de borne à chaque déréférencement,
   `inbounds` retiré sans preuve, bras `RelRef` complétés dans la
   monomorphisation, `is_const` dans `type_key`.
5. **Panics ponctuels (H1, H2, B1)** — déballer `Index` avant `match`, gardes
   d'arité des files, plafond de globales à la compilation.
6. **Supply-chain & release (H3, M8)** — lockfile épinglé par SHA, confirmation
   transitif, checksums/attestations de release, images par digest, `cargo audit`.
7. **Perf (M1)** — tri NFC par segment, `HashSet` parseur/imports, mémoïsation
   alias et tailles de structures, point fixe topologique.
8. **Runtime (M5, M6, B2, B3)** — libération des canaux/files, `pthread_*` vérifiés,
   init des `.so` par thread, compteur de récursion TLS, `posix_spawn`.
9. **Outillage/tests (M7, B5–B9, §7)** — env minimal playground, LSP borné +
   debounce, `format` atomique, diagnostics sans `{:?}`, CI docker/selfhost/
   tree-sitter, tests fetch distant et frames LSP malformées.
10. **Refactor monolithes (§6)** — après 1–4, en préservant les corpus
    `run`/`fail`/`panic` comme filet.

---

*Revue réalisée en lecture seule ; les sondes vivaient sous `/tmp/opencode`.
Ce fichier est nouveau (non tracké) au même titre que
`docs/REVUE_2026-12-13.md` — penser à committer les deux ou à les fusionner.*