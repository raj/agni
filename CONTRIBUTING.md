# Contribuer à Agni (अग्नि)

Merci pour votre intérêt pour **Agni** ! Avant de proposer une modification, consultez [`README.md`](README.md), la [référence du langage](docs/reference.html), [`FAQ.fr.md`](FAQ.fr.md) et la [feuille de route](TODO.md).

---

## Prérequis et compilation

Le compilateur `agnic` est écrit en Rust et génère du LLVM IR assemblé et lié en binaire natif :
- **Rust** (`cargo`, `rustc`)
- **LLVM** (`llc`) et un compilateur C (**`gcc`**)

Vérifiez l'installation et la chaîne d'outils :

```bash
cargo build --release
./target/release/agnic toolchain
```

Si vous exécutez `agnic` hors de la racine du dépôt, indiquez le chemin vers `std/` via `AGNI_STD_DIR=/chemin/vers/agni/std`.

---

## Lancer les tests et vérifications

Chaque contribution doit garder toutes les vérifications vertes :

```bash
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

Selon les zones touchées :
- **Runtime C ([`runtime/runtime.c`](runtime/runtime.c))** : vérifier la compilation sans avertissement :
  ```bash
  gcc -Wall -Wextra -Wpedantic -c runtime/runtime.c -o /dev/null
  ```
- **Fuzzing ([`fuzz/`](fuzz/))** :
  ```bash
  (cd fuzz && cargo check)
  ```
- **LSP écrit en Agni ([`lsp/mukhyam.ag`](lsp/mukhyam.ag))** :
  ```bash
  cargo build --release && ./target/release/agnic check lsp/mukhyam.ag
  ```

---

## Les quatre familles de fixtures (`tests/programs/`)

Les tests de bout en bout ([`tests/e2e.rs`](tests/e2e.rs)) compilent et exécutent automatiquement tous les programmes de `tests/programs/` selon quatre répertoires :

| Dossier | Fichiers attendus | Comportement vérifié |
| :--- | :--- | :--- |
| `tests/programs/run/` | `<nom>.ag` + `<nom>.stdout` *(optionnels : `<nom>.exit`, `<nom>.stdin`)* | Compilé avec `agnic compile` en `-O0` **et** en `-O2`, exécuté ; `stdout` doit correspondre exactement et le code de sortie valoir `<nom>.exit` (défaut `0`). |
| `tests/programs/fail/` | `<nom>.ag` + `<nom>.err` | `agnic check` doit échouer (code `1`) et `stderr` contenir au moins une des lignes non vides de `.err` (insensible à la casse). |
| `tests/programs/panic/` | `<nom>.ag` + `<nom>.err` | Compilé en `-O0` et `-O2`, s'exécute puis échoue (code `1`) avec une des sous-chaînes de `.err` sur `stderr`. |
| `tests/programs/debug_panic/` | `<nom>.ag` + `<nom>.err` | Compilé avec `--debug`, panique (code `1` + `.err`) ; sans `--debug`, le même programme se termine normalement. |

> Règle importante : ne modifiez jamais un fichier attendu (`.stdout`, `.err`, `.expected`) pour faire passer un test existant sans justifier ce changement dans le message de commit.

---

## Exemples bilingues (`examples/`)

Agni prend en charge le devanāgarī et la translittération latine à égalité (voir [le guide de saisie](docs/reference.html#d)). En conséquence, **tout exemple va par paire** :
- `examples/<nom>.ag` en devanāgarī ;
- `examples/<nom>_latin.ag` avec exactement la même logique en translittération latine.

S'il lit l'entrée standard, ajoutez `examples/<nom>.stdin` (et `<nom>_latin.stdin` le cas échéant). Tous les exemples sont compilés et exécutés automatiquement par `cargo test --test e2e` (`examples_check_compile_and_run`).

---

## Conventions de commit

- Format : `type(portée): résumé` en **français** (ex. `feat(typechecker): …`, `fix(codegen): …`, `refactor(runtime): …`, `test(e2e): …`, `docs(reference): …`), accompagné d'un corps expliquant le *pourquoi*.
- Passez les messages contenant des backticks par `git commit -F - <<'EOF' … EOF` pour éviter l'expansion par le shell.
- Un commit correspond à une étape cohérente et laisse l'arbre vert (`cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`).

---

## Benchmarks

Avant et après une modification sensible aux performances ou à la mémoire :

```bash
cargo build --release && ./benches/run.sh --compare benches/BASELINE.md
```

Les programmes de mesure se trouvent dans `benches/programs/` (`<nom>.ag` et `<nom>.expected`) et l'outillage est détaillé dans [`benches/README.md`](benches/README.md).

---

## Documentation à tenir à jour

Si votre modification touche au langage visible (syntaxe, types, erreurs, modèle mémoire, stdlib) :
- mettez à jour [`docs/reference.html`](docs/reference.html) et, si besoin, [`README.md`](README.md) ;
- vérifiez la coloration syntaxique dans [`editors/vscode-agni`](editors/vscode-agni) et l'autocomplétion dans [`lsp/mukhyam.ag`](lsp/mukhyam.ag) ;
- ajustez [`TODO.md`](TODO.md) (et les plans dans `docs/` le cas échéant) si un chantier avance ou change de statut.

---

## Idées de « good first issues » proposées

Ces sujets autonomes sont de bons points d'entrée pour une première contribution (à ouvrir / étiqueter `good first issue` par le mainteneur) :

1. **`vakya` — Prédicats `starts_with` et `ends_with`** : ajouter `वाक्य_प्रारम्भ` / `vakya_starts_with` et `वाक्य_अन्त` / `vakya_ends_with` dans [`std/vakya.ag`](std/vakya.ag) (comparaison d'octets `u8[:]`, gestion du cas où le motif est plus long que la chaîne) avec fixtures `tests/programs/run/`.
2. **`vakya` — Suppression des espaces de bord (`trim`)** : ajouter `वाक्य_शुद्धि` / `vakya_trim` dans `std/vakya.ag` (espaces, tabulations, `\r`, `\n`), avec tests couvrant chaîne vide, chaîne sans blancs et blancs seuls.
3. **`vakya` — Conversions ASCII `to_lower` et `to_upper`** : implémenter `वाक्य_लघु` / `vakya_to_lower` et `वाक्य_गुरु` / `vakya_to_upper` retournant une nouvelle `वाक्यम्` depuis un `क्षेत्र`, sans muter l'entrée.
4. **`ganita` (`math`) — `min`, `max` et `clamp`** : enrichir [`std/ganita.ag`](std/ganita.ag) (qui fournit actuellement `sqrt`, `pow` et `abs`) avec `लघुतम` / `ganita_min`, `महत्तम` / `ganita_max` et `सीमा` / `ganita_clamp`, accompagnés d'une fixture `run/`.
5. **`ganita` (`math`) — Division euclidienne (`div_euclid`, `rem_euclid`)** : compléter [`std/ganita.ag`](std/ganita.ag) par une division euclidienne à reste positif (les opérateurs `/` et `%` tronquent vers zéro, voir [`docs/reference.html#s4`](docs/reference.html#s4)), tirant parti des retours multiples `-> पूर्णाङ्कः, पूर्णाङ्कः`.
6. **`examples` — Exemple bilingue sur les `जाति` en ligne et la concurrence structurée** : écrire une nouvelle paire `<nom>.ag` / `<nom>_latin.ag` illustrant les enums à payload `रूपम्` combinés à des tâches `असमकालिक` et des canaux `नाडी`, vérifiée par `tests/e2e.rs`.
