# 14. Testing, debugging, benchmarking

## 14.1. Checking before running

`agnic check file.ag` runs the complete frontend — lexing, parsing,
typing, escape analysis — without producing a binary. It is the tool
of the edit loop: fast, with diagnostics underlined in French (file,
line, column, code excerpt, secondary annotations when two places are
involved).

```text
❌ error: Incohérence de type pour l'opérateur Add : 'u32 (entier 32 bits, non signé)' et 'i32 (entier 32 bits, signé)' n'ont pas de type commun ; un cast explicite (`as` ou `as!`) est requis
  ┌─ exemple.ag:3:14
  │
3 │ mana c = g + i ;
  │              ^^^^^
  │              │   │
  │              │   opérande droit : 'i32 (entier 32 bits, signé)'
  │              opérande gauche : 'u32 (entier 32 bits, non signé)'
```

On a terminal, the message is colored; `NO_COLOR=1` or a redirected
output gives the plain text. An error in an imported module names its
own file.

The language is small and strict, which makes the typing very
satisfying: lifetime errors (orphaned references, `क्षेत्र` escapes),
arity errors, pattern bound errors, task capture errors are all
static. What remains at runtime — indices, divisions — panics with the
source position.

## 14.2. End-to-end tests

The repository tests the compiler with real Agni programs, in
`tests/programs/`:

- `run/<name>.ag` (+ optional `<name>.stdout`): compiled at `-O0`
  **and** `-O2`, executed, output compared exactly (default exit code
  0, overridden by `<name>.exit`);
- `fail/<name>.ag` (+ `<name>.err`): `agnic check` must fail, stderr
  containing one of the substrings of `.err`;
- `panic/<name>.ag`: compiles, runs, exits with code 1 and the
  expected message;
- `debug_panic/<name>.ag`: same, but only in `--debug` (overflow,
  lossy conversions) — the same program must finish normally without
  `--debug`.

This is the format to copy for your own suites: a named program, its
expected output next to it, and the harness takes care of the rest.
To measure a mechanism (for instance the stack reclamation of chapter
8), the program prints `smriti_upayogah() - m0` and the expected
`.stdout` is `0` — a test that fails if the mechanism regresses.

```shell
cargo test            # everything: Rust unit tests + Agni e2e
agnic run tests/programs/run/reclaim_loop_vakya.ag   # 0
```

## 14.3. Debug mode and benchmarks

- `--debug` (implied at `-O0`): signed integer overflows (`+`, `-`,
  `*`, negation) and lossy `as` conversions panic; the position
  markers feed the per-frame traces of panics. When optimized, these
  operations wrap — divisions by zero panic **in every mode**.
- `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`
  are the quality gates of the compiler itself.
- The benchmarks live in `benches/`: each program prints a control
  line (whose value must not change), compiled at `-O2` and measured
  by floor time; `benches/run.sh --compare benches/BASELINE.md` gives
  the delta against the baseline. Protocol: two passes within ±5% —
  beyond that, the machine is noisy, not the code.
