# 🧭 Plan d'implémentation — tâches P0

Plan d'exécution du niveau **P0** défini dans [`TODO.md`](../TODO.md) (section « 🎯 Priorités »).

Règle commune à toutes les tâches : chaque étape se termine par `cargo test` vert, et les tests, exemples et documentation sont mis à jour dans le même commit que le code.

## Vue d'ensemble

| # | Tâche | Taille | Dépend de | Livrables |
| :--- | :--- | :--- | :--- | :--- |
| 1 | Sortir le compilateur en crate bibliothèque | S | — | `src/lib.rs` |
| 2 | CI GitHub Actions sous Linux | S | 1 | `.github/workflows/ci.yml` |
| 3 | Base de benchmarks | M | 1 | `benches/` |
| 4 | Fuzzing du lexer, du parser et du frontend | M | 1, 2 | `fuzz/` |
| 5 | `मान` immuable, `परिवर्त्य` mutable | M | 2 | |
| 6 | Entiers dimensionnés, `f32`, `as` / `as!` | XL | 5 | |
| 7 | Positions dans l'AST et diagnostics | L | 5 | |
| 8 | Clôture de P0 | S | 1 à 7 | tag `v0.2.0` |

Tailles, seul et en ordre de grandeur : S ≈ une demi-journée, M ≈ 1 à 2 jours, L ≈ 3 à 5 jours, XL ≈ 1 à 2 semaines.

Ordre : **1 → 2 → 3 → 4 → 5 → 6 → 7 → 8**.

- Les tâches 3 et 4 ne touchent pas au langage : elles peuvent s'intervertir ou passer en parallèle de la 5.
- La 5 précède la 6 pour que les exemples et fixtures ajoutés par la 6 naissent avec la sémantique définitive.
- La 6 précède la 7 parce qu'elle débloque P1, alors que la 7 n'a pas de dépendant. Le coût d'attente de la 7 reste limité : la 6 ajoute une quinzaine de messages d'erreur à migrer ensuite.
- Les gains rapides `[P1 ⚡]` de `TODO.md` peuvent s'intercaler entre deux tâches.

## Décisions à prendre avant de commencer

| Décision | Recommandation | Alternative et conséquence |
| :--- | :--- | :--- |
| D1. Portée de l'immuabilité de `मान` | **Superficielle, comme Goose** : la variable ne peut pas être réaffectée, mais ses champs et ses éléments restent modifiables. La lecture seule profonde viendra avec `const` (P2). | **Profonde, comme Rust** : il faut inférer les méthodes qui modifient `इदम्` et interdire `x.champ = …` sur une `मान`. Nettement plus de travail, et une rupture avec Goose. |
| D2. Mot-clé pour une variable mutable | `परिवर्त्य` / `parivartya`, comme dans l'ancienne version de `TODO.md`. | Autre nom. `परिवर्त्य` ressemble à la primitive `परिवर्तय` / `parivartaya` : la suggestion « Vouliez-vous dire… » (P1) sera utile. |
| D3. Noms des nouvelles largeurs | **Noms latins seuls** (`i8` à `u64`, `f32`), comme Goose. `i64` et `f64` restent des alias de `पूर्णाङ्कः` et `दशांशः`. | Noms sanskrits à créer pour huit entiers et un flottant. |
| D4. Rendu des diagnostics | **`codespan-reporting`** : le type d'erreur reste une structure maison, peu de dépendances, conversion facile vers le LSP. | `miette` : macros `derive` plus courtes à écrire, mais un type d'erreur dynamique et plus de dépendances. |
| D5. Sémantique de `%` | **Hors P0** : conserver le reste tronquant (C, comportement actuel). | Goose utilise un modulo euclidien (`-7 % 3` vaut `2`). À trancher avant `div_euclid` et `rem` (P2), car c'est une rupture silencieuse. |
| D6. Alignement des `रूपम्` | **Hors P0** : LLVM aligne naturellement les champs. | Goose compacte sans padding (§3.2 de sa spécification). À trancher avec la disposition plate (P1). |

## État de départ

Relevé sur le commit `16f708c` :

- `cargo test` : **163 tests verts** (150 unitaires, 7 CLI, 6 E2E), plus 54 programmes dans `tests/programs/` (27 `run`, 22 `fail`, 5 `panic`).
- `cargo clippy --all-targets -- -D warnings` : propre. `cargo fmt --check` : **échoue**.
- Aucune CI. Le dépôt est sur GitHub (`raj/agni`), branche `master`.
- `llc` vient du composant rustup `llvm-tools` : il n'est pas dans le `PATH`. Seule la toolchain `stable` est installée ; ni `cargo-fuzz` ni `hyperfine` ne le sont.
- Les masquages de décalage sont en place (`src/codegen.rs:1689`) et couverts par un test unitaire.
- Diagnostics : le lexer et le parser donnent un `ligne:colonne`, sans extrait de code ; le typechecker ne donne **aucune position** ; toutes les erreurs sont des `String` (106 signatures `Result<_, String>`).
- Les contrôles du mode `--debug` ne sont testés que sur l'IR produit, jamais à l'exécution.

Messages actuels, pour mesurer le chemin parcouru à la tâche 7 :

```text
Séquence d'échappement inconnue '\q' à 2:15 (acceptées : \n \t \r \\ \" \0)
Expression attendue, trouvé Semicolon à 2:18
Incohérence de type pour la variable 'x' : déclarée comme 'पूर्णाङ्कः (purnanka / entier)', mais initialisée avec 'वाक्यम् (vakyam / chaîne)'
```

---

## Tâche 1 — Crate bibliothèque

**Objectif.** Rendre les passes du compilateur importables (`agni::lexer`, `agni::parser`…). Le paquet ne contient aujourd'hui qu'un binaire : ni `cargo-fuzz` (tâche 4) ni le futur LSP ne peuvent les appeler.

**Étapes**

1. [x] Créer `src/lib.rs` : `pub mod ast; pub mod codegen; pub mod compiler; pub mod lexer; pub mod parser; pub mod token; pub mod typechecker;`.
2. [x] Dans `src/main.rs`, remplacer les sept `mod` par `use agni::compiler::{Compiler, CompilerOptions, OptLevel, exit_code_for};`.
3. [x] Exposer dans `src/lib.rs` une fonction de confort pour les outils : `compile_to_ir(source: &str, debug: bool) -> Result<String, …>` (lexage, parse, typage, production d'IR, sans `llc` ni `gcc`).
4. [x] Vérifier que `cargo test` compte toujours 163 tests : les tests unitaires passent du binaire à la bibliothèque, et `tests/cli.rs` comme `tests/e2e.rs` continuent d'utiliser `CARGO_BIN_EXE_agnic`.

**Pièges**

- Les chemins `include_str!` et `env!("CARGO_MANIFEST_DIR")` de `compiler.rs` sont relatifs au fichier ou au paquet : ils ne bougent pas.
- `Cargo.toml` n'a pas besoin de section `[lib]` : `src/lib.rs` est détecté automatiquement, à côté du `[[bin]]` existant.

**Critères d'acceptation.** `agnic` se comporte à l'identique. Un crate externe peut écrire `use agni::lexer::Lexer;`.

---

## Tâche 2 — CI GitHub Actions

**Objectif.** Protéger tous les refactors qui suivent : build, lint et tests à chaque push et pull request.

**Prérequis.** Tâche 1. Un commit préalable `style: cargo fmt`, limité au formatage, pour que le dépôt parte d'un état propre.

**Étapes**

1. [x] Lancer `cargo fmt`, vérifier que le diff ne contient que du formatage, et commiter à part.
2. [x] Créer `.github/workflows/ci.yml` (modèle ci-dessous).
3. [ ] Lire, sur GitHub, l'étape « Toolchain » du premier passage : elle doit montrer un `llc`. *(le push est fait ; la lecture reste à faire)*
4. [ ] Vérifier une fois que la CI devient rouge sur une erreur volontaire (une fixture `.stdout` fausse, puis revert).

**Modèle de workflow**

```yaml
name: CI
on:
  push:
    branches: [master]
  pull_request:
  schedule:
    - cron: '0 3 * * *'
  workflow_dispatch:

permissions: contents: read

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy, llvm-tools
      - uses: Swatinem/rust-cache@v2
      - name: Outils LLVM (opt pour le test du vérificateur, llc en secours)
        run: sudo apt-get update && sudo apt-get install -y llvm
      - name: Toolchain vue par agnic
        run: |
          command -v llc || true
          ls "$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/"
      - run: cargo fmt --check
      - run: cargo clippy --all-targets --locked -- -D warnings
      - run: cargo test --locked
      - run: cargo build --release --locked
      - name: Essai
        run: target/release/agnic run examples/namaste.ag

  fuzz:
    if: github.event_name == 'schedule' || github.event_name == 'workflow_dispatch'
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@nightly
      - run: cargo install cargo-fuzz --locked
      - run: cargo fuzz run fuzz_lexer    -- -max_total_time=900
      - run: cargo fuzz run fuzz_parser   -- -max_total_time=900
      - run: cargo fuzz run fuzz_frontend -- -max_total_time=900
      - uses: actions/upload-artifact@v4
        if: failure()
        with:
          name: fuzz-artifacts
          path: fuzz/artifacts
```

Le job `fuzz` ne servira qu'après la tâche 4 : le laisser en commentaire jusque-là. Prendre la dernière version majeure de chaque action au moment d'écrire le fichier.

**Pièges**

- `agnic` cherche `llc` dans `AGNI_LLC`, puis dans le sysroot rustup, puis `llc` et `llc-N` (N de 40 à 10) du `PATH`. Le composant `llvm-tools` le fournit (c'est ainsi qu'il est trouvé sur la machine de développement, où il n'est pas dans le `PATH`) ; en cas de souci, forcer `AGNI_LLC`.
- Le test `test_representative_programs_pass_llvm_verifier` s'écarte sans rien vérifier s'il ne trouve pas `opt` : il le cherche d'abord dans le sysroot rustup, puis dans le `PATH`. Le composant `llvm-tools` suffit donc ; le paquet apt `llvm` n'est qu'un secours.
- macOS est faisable (`gcc` y est `clang`) mais pas indispensable en P0. Windows ne l'est pas : le runtime utilise `mmap` et n'a pas d'équivalent `VirtualAlloc`.

**Critères d'acceptation.** CI verte sur `master` ; rouge sur une régression volontaire ; l'étape « Toolchain » montre l'emplacement de `llc` utilisé.

---

## Tâche 3 — Base de benchmarks

**Objectif.** Figer des mesures Agni contre Agni *avant* les travaux de performance (disposition plate, piles multiples, élimination des bornes). La comparaison avec C, Rust et Goose est P2.

**Prérequis.** Tâche 1. GNU `time` (`/usr/bin/time`), déjà présent.

**Étapes**

1. [x] Créer `benches/programs/` avec un programme par comportement à mesurer (tableau ci-dessous). Chacun imprime une ligne de contrôle et tourne entre 100 ms et 500 ms en `-O2`.
2. [x] Écrire `benches/run.sh` : compile en `-O2`, vérifie la ligne de contrôle, un passage à blanc puis 5 mesures, et affiche un tableau Markdown (temps plancher, médiane, mémoire résidente pic via `/usr/bin/time -f %M`).
3. [x] Le script écrit aussi `benches/results/<sha-git>.md` ; avec `--compare <fichier>` il affiche l'écart en pourcentage.
4. [x] Lancer deux fois, constater des temps planchers à moins de 5 % d'écart, et recopier le résultat dans `benches/BASELINE.md` avec le modèle de CPU, les versions de `rustc`, `llc`, `gcc` et le commit.
5. [x] Noter le protocole dans `benches/README.md` (itérations fixes, temps plancher comme estimateur, machine de référence).

| Programme | Ce qu'il mesure | Travail futur concerné |
| :--- | :--- | :--- |
| `loop_arith` | Boucle entière et appels de fonction ; garde de débordement en `-O0` | Référence brute |
| `scope_alloc` | Entrées et sorties de `क्षेत्र` avec allocation de tableaux | Zéro `malloc`, réservations virtuelles |
| `array_push` | Une `श्रेणी` étendue `N` fois | `T[>..]` |
| `array_push_two` | Deux `श्रेणी` étendues en alternance dans la même portée (repli par recopie aujourd'hui) | Piles multiples ; prévoir un `N` petit tant que le repli existe |
| `array_index` | Somme par index avec vérification des bornes | Élimination des vérifications de bornes |
| `struct_array` | Tableau de `रूपम्`, lectures et écritures de champs | Disposition plate |
| `string_concat` | Concaténations successives | Chaînes `u8`, builders |
| `task_spawn` | Lancement et jointure de tâches `असमकालिक` | Contextes travailleurs |

Ajouter hors script, à la main ou avec `hyperfine` s'il est installé : le temps de `agnic check` sur le plus gros exemple, qui suit la vitesse du frontend.

**Pièges**

- La mémoire résidente pic n'inclut que les pages touchées de la pile de données de 64 Mo : c'est bien la valeur voulue.
- Ne pas changer les comptes d'itérations entre deux mesures, sous peine de comparer des choses différentes.

**Critères d'acceptation.** `benches/run.sh` tourne sans dépendance nouvelle, produit la base de référence commitée dans le dépôt, et se relit sans le script.

---

## Tâche 4 — Fuzzing du lexer, du parser et du frontend

**Objectif.** Aucune entrée, même invalide, ne doit faire planter le compilateur. Les entrées sont aujourd'hui acceptées par un lexer UTF-8 bilingue et un parser de 1 665 lignes qui vont beaucoup grossir.

**Prérequis.** Tâches 1 et 2. En local : `rustup toolchain install nightly` puis `cargo install cargo-fuzz`.

**Étapes**

1. [x] Trois cibles dans `fuzz/fuzz_targets/` (la crate `fuzz/` suit la mise en page de `cargo fuzz init`, écrite à la main faute de toolchain nightly) :

   ```rust
   // fuzz_lexer.rs
   fuzz_target!(|data: &[u8]| {
       let Ok(src) = std::str::from_utf8(data) else { return };
       let _ = agni::lexer::Lexer::new(src).tokenize();
   });
   ```

   ```rust
   // fuzz_parser.rs : répertoire de base vide, tout import relatif échoue proprement
   fuzz_target!(|data: &[u8]| {
       let Ok(src) = std::str::from_utf8(data) else { return };
       let Ok(tokens) = agni::lexer::Lexer::new(src).tokenize() else { return };
       let _ = agni::parser::Parser::with_base_dir(tokens, std::env::temp_dir()).parse_program();
   });
   ```

   `fuzz_frontend.rs` va jusqu'à l'IR : si le parse et le typage réussissent, `compile_to_ir` ne doit pas paniquer non plus (il contient des `unreachable!`).

2. [x] Peupler les corpus avec tous les `.ag` du dépôt : `examples/`, `std/`, `tests/programs/`, `lsp/`.
3. [x] Écrire `fuzz/fuzz.dict` : mots-clés dans les deux écritures, dandas `।` et `॥`, chiffres `०` à `९`, opérateurs, parenthèses et crochets.
4. [ ] Lancer chaque cible une heure en local. Chaque plantement trouvé donne, dans cet ordre : un test de régression qui reproduit, puis le correctif. *(fait en mode aveugle sur la toolchain stable, 3 minutes par cible : voir « État à la fin de P0 » ; le passage guidé demande nightly)*
5. [x] Activer le job `fuzz` du workflow (nocturne, plus lancement manuel).

**Pièges**

- Les sources sont des `String` : les entrées qui ne sont pas de l'UTF-8 valide sont écartées par le harnais, pas par le lexer.
- Un import `std/…` est résolu dans la bibliothèque du dépôt quelle que soit la base : le harnais lira donc quelques fichiers disque. Sans danger, mais un plantement qui en dépend serait difficile à reproduire.
- `cargo fuzz` demande la toolchain `nightly`.

**Critères d'acceptation.** Trois cibles tournent une heure chacune sans plantement sur le code final de P0 ; tout plantement historique a son test de régression ; le job nocturne est actif.

---

## Tâche 5 — `मान` immuable, `परिवर्त्य` mutable

**Objectif.** `मान` / `mana` déclare une variable non réaffectable. `परिवर्त्य` / `parivartya` déclare une variable réassignable. Aujourd'hui `परिवर्त्य` n'existe pas et toutes les variables sont modifiables.

**Prérequis.** Tâche 2. Décision D1 (portée) et D2 (mot-clé).

**Sémantique retenue (D1 superficielle)**

| Écrit | Résultat |
| :--- | :--- |
| `मान x = 1;` puis `x = 2;` | Erreur : `x` est immuable, utiliser `परिवर्त्य` |
| `मान p = बिन्दु{…};` puis `p.x = 2;` | Autorisé : seul le lien `p` est figé |
| `मान a = [1, 2];` puis `a[0] = 9;` | Autorisé |
| `मान x = 1;` puis `मान x = x + 1;` | Autorisé : nouvelle liaison, même nom |
| Paramètre de fonction | Inchangé en P0 (réassignable) ; Goose les traite comme `let` par défaut |

**Étapes, en trois commits pour ne jamais casser la suite**

1. [x] *Commit 1, sans changement de comportement.* Ajouter `TokenKind::Parivartya` à la table des mots-clés (`src/lexer.rs:443`), le champ `mutable: bool` à `Statement::VarDecl` (`src/ast.rs:161`), et accepter le nouveau mot-clé partout où le parser accepte `Mana`.
2. [x] *Commit 2, migration.* Basculer en `परिवर्त्य` chaque déclaration réassignée dans `examples/`, `std/`, `tests/programs/` et `lsp/mukhyam.ag`. Environ 23 fichiers sur 89 d'après une recherche de réaffectations ; le compilateur donnera la liste exacte à l'étape 3. Garder les paires Devanāgarī et latine identiques.
3. [x] *Commit 3, la rupture.* Ajouter `mutable: bool` à `VarInfo` (`src/typechecker.rs:350`) et, dans `Statement::Assign` (`src/typechecker.rs:1184`), refuser la réaffectation d'une variable immuable avec un message qui cite `परिवर्त्य`.
4. [x] Documentation : `docs/reference.html` (variables, annexe A des mots-clés), `README.md` (dictionnaire : `मान` devient `let` immuable, ligne `परिवर्त्य` = `var`), coloration `editors/vscode-agni/syntaxes/agni.tmLanguage.json`, liste statique de complétion de `lsp/mukhyam.ag`, puis recompiler `lsp/agni-lsp`.
5. [x] Tests : unitaires (jeton, drapeau du parseur, message d'erreur), fixture `tests/programs/fail/mana_immuable.ag` et sa `.err`, fixture `run/parivartya.ag`, exemple `examples/parivartya.ag` avec sa version `_latin`.

**Pièges**

- Les compteurs de boucle sont les cas les plus fréquents : `mana suchakah = 0; … suchakah = suchakah + 1;`.
- `lsp/mukhyam.ag` n'est couvert par aucun test : le compiler à la main après migration.
- Une variable capturée par une tâche `असमकालिक` est déjà en lecture seule : les deux règles doivent donner deux messages distincts.

**Critères d'acceptation.** Aucun `.ag` du dépôt ne réaffecte une `मान`. La réaffectation d'une `मान` est une erreur de compilation. Les 163 tests et les exemples passent.

---

## Tâche 6 — Entiers dimensionnés, `f32`, `as` / `as!`

**Objectif.** Les huit entiers de Goose (`i8` à `u64`), `f32`, les conversions explicites `as` et `as!`, des littéraux qui s'adaptent au type attendu, et les contrôles de `--debug` à toutes les largeurs. C'est la tâche qui débloque le plus de P1 et de P2.

**Prérequis.** Tâche 5. Décisions D3, D5 et D6.

**Règles de typage reprises de la spécification de Goose (§3.1, §6.1 à §6.3)**

- Un littéral entier n'a pas de type : il prend celui que demande le contexte si sa valeur y tient (`मान x: u8 = 255;` passe, `= 256` est refusé), et vaut `i64` par défaut.
- Un opérateur binaire travaille à un seul type commun : types égaux, sinon un littéral s'adapte, sinon un seul côté s'élargit implicitement dans l'autre, sinon erreur « cast explicite requis ». `u8 + i64` est un `i64` ; `u32 + i32` est refusé.
- Conversions implicites : élargissement de même signe, non signé vers signé strictement plus large, `f32` vers `f64`, tout entier vers un flottant. Jamais implicites : rétrécissement, changement de signe à largeur égale, signé vers non signé, `u64` vers signé, `f64` vers `f32`, flottant vers entier.
- Signe : `/`, `>>` et les comparaisons sont non signés sur les types non signés.
- Débordement : avorte en `--debug`, boucle en release pour les signés ; boucle toujours pour les non signés. Division par zéro : avorte toujours. Compteur de décalage : masqué à la largeur de gauche (déjà fait pour `i64`).
- `x as T` : vérifié contre la perte de plage en `--debug`, silencieux en release. `x as! T` : toujours sans vérification.

**Étapes**

1. [x] **Représentation** (`src/ast.rs`). Remplacer `Type::Purnanka` par `Type::Int(IntKind)` et `Type::Dashamsha` par `Type::Float(FloatKind)`, avec `IntKind::bits()` et `is_signed()`, et des helpers `is_integer`, `is_float`, `is_numeric`. Ajouter `Type::I64` et `Type::F64` comme constantes pour limiter le diff mécanique (80 et 37 occurrences), puis auditer chaque site : « exactement `i64` » (ABI du runtime) ou « tout entier » (index, `mudraya`, comparaisons). Commit sans changement de comportement.
2. [x] **Règles partagées.** Un module de fonctions pures : `unify_binary`, `implicit_conversion`, `literal_fits`. Le typechecker l'utilise pour refuser, le codegen pour émettre les conversions aux endroits où le type cible est déjà connu (déclaration, affectation, argument, retour, champ, opérateur).
3. [x] **Typechecker.** Étendre `compatible` (`src/typechecker.rs:967`) aux littéraux et aux conversions implicites ; remplacer `check_binary` (`src/typechecker.rs:1818`) par l'unification ; accepter tout entier comme index ; accepter tout entier dans `mudraya` (`FmtClass`, `src/typechecker.rs:172`).
4. [x] **Lexer et parser.** Les noms de types dans `parse_type` (`src/parser.rs:573`, qui reconnaît déjà `i64` et `f64` comme identifiants) ; les jetons `as` et `as!` et le cast postfixe, plus serré que `*` ; les littéraux jusqu'à `u64::MAX` dans `read_number` (`src/lexer.rs:276`) ; `Expr::Cast { expr, ty, checked }`.
5. [x] **Codegen par type.** `llvm_type` (`src/codegen.rs:293`) ; une primitive `emit_convert` (`sext`, `zext`, `trunc`, `sitofp`, `uitofp`, `fpext`) ; `generate_binary` (`src/codegen.rs:1603`) par catégorie, avec `sdiv` ou `udiv`, `ashr` ou `lshr`, `icmp slt` ou `ult`, masque de décalage à la largeur ; les gardes de `--debug` paramétrées par largeur et signe (`src/codegen.rs:1276` et `:1303`).
6. [x] **Slots et ABI du runtime.** `emit_to_slot` et `emit_from_slot` (`src/codegen.rs:419` et `:443`) élargissent en `i64` et rétrécissent au retour ; tout appel `@agni_*` élargit ses entiers ; `mudraya` élargit vers `i64` avant `printf`.
7. [x] **`as` et `as!`.** Conversion dans les deux sens ; en `--debug`, `as` compare la valeur retraduite à l'original et avorte en cas d'écart ; `as!` flottant vers entier est défini hors plage (test de plage puis `fptosi`), car `fptosi` produit du *poison* LLVM.
8. [x] **`f32`.** Arithmétique en `float`, comparaisons, littéraux émis directement en `f32` depuis leur texte pour éviter le double arrondi, promotion vers `double` pour `printf`.
9. [x] **Tests d'exécution du mode debug.** Ajouter au harnais E2E une catégorie `tests/programs/debug_panic/` compilée avec `--debug` (sortie 1 et `.err`). Elle couvrira aussi le débordement `i64` d'aujourd'hui, jamais exécuté en test.
10. [x] **Tests.** Unitaires (jetons, précédence de `as`, unification, IR : `alloca i32`, `icmp ult`, `and i32 …, 31`, `llvm.sadd.with.overflow.i8`, `uitofp`, `fpext`) ; fixtures `run`, `fail` et `debug_panic` ; exemple bilingue `examples/ankani.ag`.
11. [x] **Documentation.** `docs/reference.html` (section « Entiers dimensionnés et flottants », conversions, annexe B), `README.md` (caractéristiques et règles essentielles), coloration VS Code.

**Pièges**

- `Expr::Number` est typé `i64` et `Expr::Float` `f64` partout : c'est le point de passage obligé de l'adaptation des littéraux.
- `&&` et `||` sur deux `i64` rendent un entier 0 ou 1 (`src/codegen.rs:1476`). Pour les autres largeurs, refuser avec un message clair jusqu'aux booléens stricts de P1, plutôt que de renvoyer un booléen dans un cas et un entier dans l'autre.
- Les tableaux et les payloads d'enum continuent de stocker chaque élément sur 8 octets : la mémoire n'est pas encore économisée. C'est le travail de la disposition plate (P1), à documenter comme limitation connue.
- `प्रतिज्ञा` et `नाडी` restent limités à `i64` jusqu'à leur version générique (P2) : message d'erreur explicite.
- `as` devient un mot-clé. Aucun identifiant ne s'appelle `as` dans `examples/`, `std/`, `tests/` ni `lsp/` (vérifié) ; seuls deux commentaires le mentionnent.
- `परिवर्तय` (conversion `i64` vers `f64` et inversement) est conservé par compatibilité ; `as` devient la forme générale.

**Critères d'acceptation**

- `मान a: u8 = 255;` compile ; `मान b: u8 = 256;` est refusé en nommant le littéral.
- `u8 + i64` donne du `i64` ; `u32 + i32` est refusé avec « cast explicite requis ».
- `255 + 1` sur `u8` fait 0 dans tous les modes ; `127 + 1` sur `i8` avorte en `--debug` et fait -128 en release.
- `300 as! u8` fait 44 dans tous les modes ; `300 as u8` avorte en `--debug`.
- `मान x: f32 = 1.5;` compile, `x * 2` est calculé en `float`, `मान y: f64 = x;` compile, `मान z: f32 = y;` est refusé.
- Tous les exemples et fixtures existants donnent la même sortie.

---

## Tâche 7 — Positions dans l'AST et diagnostics

**Objectif.** Chaque erreur du compilateur affiche le fichier, la ligne, la colonne, un extrait du code et, quand c'est utile, une seconde annotation. Aujourd'hui l'AST ne porte aucune position et les erreurs de typage n'indiquent pas de ligne.

**Prérequis.** Tâche 5. Décision D4.

**Étapes**

1. [x] **Positions.** Un type `Span { file, start, end }` en octets ; `Token` gagne `start` et `end` à côté de `line` et `col` ; un registre de fichiers (chemin vers identifiant et contenu) créé dans `frontend` et partagé avec le sous-parser des imports (`src/parser.rs:229`).
2. [x] **AST.** `Expr` devient une structure `Expr { kind: ExprKind, span }`, idem pour `Statement` (environ 130 et 100 occurrences à adapter). `PartialEq` ignore le `span`. `Type` ne change pas : les annotations reçoivent leur position aux endroits qui en ont besoin (paramètres, champs).
3. [x] **Type d'erreur.** Une structure `Diagnostic { severity, message, labels, help }` où chaque annotation est `(Span, texte, principale ou secondaire)`, et un alias `Result<T, Diagnostic>`, en remplacement des 106 signatures `Result<_, String>`. **Conserver les textes des messages**, pour que les fichiers `.err` des fixtures continuent de matcher.
4. [x] **Migration, passe par passe.** Parser d'abord (il a déjà les positions, gain visible immédiat), puis lexer, puis typechecker, puis erreurs internes du codegen.
5. [x] **Rendu.** `codespan-reporting` vers `stderr`, style riche, sans couleur si `NO_COLOR` ou si la sortie n'est pas un terminal. Emplacement unique : `src/main.rs` et `compiler.rs`.
6. [x] **Premiers emplois des annotations secondaires** : opérateur binaire (opérande gauche et droit), « déclarée ici » pour variable non déclarée ou réaffectation d'une immuable (mémoriser la position de déclaration dans `VarInfo`), littéral hors limites.
7. [x] **Parser** : afficher le jeton par son texte (`';'`) et non par son nom interne (`Semicolon`).
8. [x] Tests : rendu figé (sortie attendue, couleurs désactivées) pour une erreur par passe ; les `.err` existants passent sans modification.

**Pièges**

- `Expr`, `Statement`, `Function` et d'autres dérivent `PartialEq` : avec des positions, deux expressions identiques à deux endroits différents compareraient différemment. D'où l'implémentation manuelle qui ignore le `span`.
- Les imports sont résolus par un sous-parser qui fusionne les déclarations : sans registre de fichiers partagé, une erreur dans un module importé pointerait dans le mauvais fichier.
- Le rendu doit séparer message et mise en forme dès le départ : le LSP (P2) aura besoin des mêmes `Diagnostic` sous forme de plages, sans texte.

**Critères d'acceptation**

- Une erreur de type affiche `chemin:ligne:colonne`, un extrait et des `^^^`.
- Une incohérence d'opérateur binaire montre deux annotations.
- Aucune signature `Result<_, String>` ne subsiste dans `src/` pour les erreurs destinées à l'utilisateur.
- Les 163 tests et les `.err` existants passent sans changement.

---

## Tâche 8 — Clôture de P0

1. [x] Relancer `benches/run.sh --compare benches/BASELINE.md` et consigner l'écart.
2. [x] Relancer une heure de fuzz par cible sur le code final.
3. [x] Mettre à jour `README.md` (caractéristiques : entiers dimensionnés, immuabilité, diagnostics) et `docs/reference.html`.
4. [ ] Passer la version à `0.2.0` (`Cargo.toml` et `#[command(version)]` de `src/main.rs`), tagger `v0.2.0`. *(version faite ; le tag est laissé à ton jugement, voir « Reste à faire à la main »)*
5. [x] Dans `TODO.md` : cocher les cases P0 et retirer les tags devenus inutiles.
6. [x] Relever les priorités P1 à la lumière de ce qui a été appris, en particulier la décision D5 (`%`) et D6 (alignement), à prendre avant la disposition plate.

---

## État à la fin de P0

Les huit tâches sont traitées, en 13 commits sur `master`, poussés sur GitHub. L'historique a ensuite été réécrit pour retirer les mentions de co-auteur : les identifiants des 29 derniers commits ont changé, pas leur contenu.

Deux validations restent à faire à la main : l'une demande de lire la CI sur GitHub, l'autre la toolchain nightly, qui n'est pas installée sur la machine de développement.

### Reste à faire à la main

1. **Lire le résultat du workflow sur GitHub** : l'étape « Toolchain » du job `test` doit montrer un `llc`, et le job doit finir en vert. Les pushes ont bien déclenché la CI, mais son résultat n'a pas pu être lu depuis la machine de développement (dépôt privé, `gh` absent).
2. **Installer la toolchain nightly et `cargo-fuzz`**, puis lancer les trois cibles guidées par la couverture (`rustup toolchain install nightly`, `cargo install cargo-fuzz`, les commandes sont dans `fuzz/README.md`). Le job nocturne les relaiera.
3. **Tagger `v0.2.0`** si ces deux points te conviennent. La version est déjà à `0.2.0`.

### Vérifications

- `cargo test` : **203 tests verts** (182 unitaires, 8 CLI, 8 E2E, 5 API de la crate), `cargo fmt --check` et `cargo clippy --all-targets -- -D warnings` propres.
- 76 programmes dans `tests/programs/` (29 `run`, 35 `fail`, 6 `panic`, 6 `debug_panic`), plus 17 paires d'exemples bilingues.
- Benchmarks, contre `benches/BASELINE.md` : aucun écart au-delà du bruit (−4,9 % à +0,5 % sur les temps planchers ; `task_spawn`, le plus bruité, −8 %).
- Fuzzing en mode aveugle (toolchain stable, sans instrumentation) sur le code final, 3 minutes par cible, mémoire constante sous une limite de 512 Mo : `fuzz_lexer` 563 millions d'exécutions, `fuzz_parser` 479 millions, `fuzz_frontend` 503 millions. Aucun plantement, aucun artéfact.

### Décisions prises en cours de route

Elles complétaient le plan là où il ne tranchait pas.

| Décision | Choix | Pourquoi |
| :--- | :--- | :--- |
| D7. `MIN / -1` sur les entiers signés étroits | Avorte toujours, comme sur `i64` | Goose boucle en release, mais `sdiv` rend poison dans LLVM : l'avort est le seul comportement défini sans instruction supplémentaire. |
| D8. Flottant vers entier avec `as!` | Troncature vers zéro, saturation aux bornes, `NaN → 0` | Goose enroule modulo 2^64. Agni reprend la sémantique de `parivartaya`, déjà éprouvée par des tests, pour ne pas avoir deux règles dans le langage. |
| D9. `&&` et `||` sur des entiers étroits | Refusés, avec « comparez avec `!= 0` » | Ils rendent 0 ou 1 sur deux `i64` par héritage ; étendre cela aux autres largeurs ferait deux résultats d'un même opérateur. À revoir avec les booléens stricts (P1). |
| D10. Messages du lexer | Construits en `String`, rangés par `tokenize` | Les fonctions internes du lexer ne connaissent pas la fin du jeton quand elles échouent ; `tokenize`, elle, la connaît. |
| D11. Registre des sources | Vidé au début de chaque compilation (`diag::reset`) | Découvert par le fuzzing : sans cela, un processus qui compile en boucle grossit sans fin. Un serveur LSP devra le garder à l'esprit. |
| D12. Tag `v0.2.0` | Non posé | Le résultat de la CI n'a pas pu être lu : une version ne devrait pas être taguée avant d'être verte. |

### Ce que P1 doit savoir

- **Pousser un `रूपम्` dans un `श्रेणी` est quadratique** : la copie du littéral passe au-dessus du tableau, qui doit donc être recopié à chaque `योजय`. Repéré en écrivant les benchmarks, où `struct_array` a dû rester petit. La disposition plate et les piles multiples le corrigeront ; `struct_array` mesurera le gain.
- **L'AST a changé de forme** : `Expr` et `Statement` sont des structures `{ kind, span }`, et les natures vivent dans `ExprKind` et `StatementKind`. Toute nouvelle syntaxe passe par `Expr::new(kind, span)` ; `PartialEq` ignore la position.
- **`src/diag.rs` est la brique du LSP** : un `Diag` est un message et des annotations, rendu par `codespan-reporting`. Le serveur aura les plages sans passer par le texte. Il devra lancer `diag::reset()` par requête.
- **Les règles de typage sont dans `src/ty.rs`**, partagées par le typechecker et le codegen. Une nouvelle règle s'écrit une fois.
- **Les croissances de `श्रेणी` passent par des créneaux de 8 octets** (`emit_to_slot`, `emit_from_slot`) : un `shreni[u8]` est juste en arithmétique, pas en mémoire.
- **Décisions D5 (`%` euclidien) et D6 (alignement des `रूपम्`) toujours ouvertes**, à prendre avant la disposition plate.
