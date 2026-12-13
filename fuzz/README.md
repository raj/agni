# 🎲 Fuzzing du compilateur

Trois cibles vérifient qu'aucune entrée ne fait planter le compilateur :

| Cible | Ce qu'elle exécute | Ce qui est vérifié |
| :--- | :--- | :--- |
| `fuzz_lexer` | `agni::lexer` | Aucun panic sur aucune entrée UTF-8 |
| `fuzz_parser` | lexer puis `agni::parser` | Analyse ou erreur, jamais un panic |
| `fuzz_frontend` | lexer, parser, typechecker, puis codegen en release et en debug | Un programme bien typé ne tombe jamais sur un `unreachable!` |

Les entrées qui ne sont pas de l'UTF-8 valide sont écartées : `agnic` lit ses
sources avec `fs::read_to_string`, qui les refuse avant le lexer. Les imports
sont résolus depuis un répertoire vide, pour que le fuzzing ne lise aucun
fichier du dépôt. Chaque cible exécute son corps sur un thread ouvrier
persistant doté d'une pile de 512 Mio (identique au pilote `agnic` dans
`src/main.rs`), afin que le comportement du harnais face aux entrées
profondément imbriquées reflète celui du compilateur CLI.

## Lancer avec guidance par la couverture (recommandé)

```bash
rustup toolchain install nightly
cargo install cargo-fuzz
fuzz/seed.sh                      # remplit fuzz/corpus/ avec les .ag du dépôt

cargo +nightly fuzz run fuzz_lexer    -- -dict=fuzz/fuzz.dict fuzz/corpus/fuzz_lexer
cargo +nightly fuzz run fuzz_parser   -- -dict=fuzz/fuzz.dict fuzz/corpus/fuzz_parser
cargo +nightly fuzz run fuzz_frontend -- -dict=fuzz/fuzz.dict fuzz/corpus/fuzz_frontend
```

`fuzz/fuzz.dict` donne à libFuzzer les mots-clés des deux écritures, les dandas
et les chiffres sanskrits, pour qu'il produise des programmes plus souvent
valides. `fuzz/corpus/` et `fuzz/artifacts/` ne sont pas versionnés.

## Lancer sans nightly (fuzzing aveugle)

Les trois binaires se construisent et se lancent avec la toolchain stable :

```bash
cargo build --manifest-path fuzz/Cargo.toml
fuzz/target/debug/fuzz_parser -max_total_time=120 fuzz/corpus/fuzz_parser
```

Sans instrumentation de couverture, libFuzzer garde le corpus de départ et
mute ses graines au hasard. La plupart des mutations sont rejetées dès le
lexer, donc ce mode explore mal les états profonds : c'est un test de
robustesse, pas un remplacement du mode guidé.

## En cas de plantement

1. Réduire le cas : `cargo +nightly fuzz tmin <cible> fuzz/artifacts/<fichier>`.
2. Ajouter un test de régression qui contient l'entrée réduite : test unitaire
   du module fautif, ou programme dans `tests/programs/fail/`.
3. Corriger, puis relancer la cible.

## CI

`.github/workflows/ci.yml` lance les trois cibles quinze minutes chacune la
nuit, et à la main (*Run workflow*). Un plantement est déposé en artefact
`fuzz-artifacts`.
