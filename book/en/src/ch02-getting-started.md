# 2. Getting started

## 2.1. Building the compiler

The `agnic` compiler is written in Rust. To build it from the
repository sources:

```shell
cargo build --release
./target/release/agnic --version
```

It then needs three tools when it comes to producing a native binary:
`llc` (assembles the LLVM IR) and `gcc` (links with the bundled C
runtime), plus the `std/` directory of the standard library.
`agnic toolchain` diagnoses all of this in one shot (section 2.4).

The repository also ships ready-to-run examples in `examples/` — each
exists in Devanāgarī and in Latin (`ankani.ag`, `ankani_latin.ag`, …).

## 2.2. Hello, अग्नि

Create a file `bonjour.ag`:

```agni
karyam mukhyam() -> purnanka {
    mudraya("नमस्ते, अग्नि !\n");
    mudraya("fib(10) = %ld\n", fib(10));
    pratigaccha 0;
}

karyam fib(n: purnanka) -> purnanka {
    yadi (n < 2) { pratigaccha n; }
    pratigaccha fib(n - 1) + fib(n - 2);
}
```

The entry point is `karyam mukhyam()` (or `main`): it returns a
`purnanka` (a signed 64-bit integer), which becomes the process exit
code. `mudraya` is Agni's typed `printf`: the format is a string
literal, and the compiler checks each specification against the
corresponding argument; `print` and `format` are covered in chapter 3.

Run it:

```shell
agnic run bonjour.ag
```

```text
नमस्ते, अग्नि !
fib(10) = 55
```

The same thing in Devanāgarī — both scripts are the same language,
down to a single expression:

```agni
कार्यम् मुख्यम्() -> पूर्णाङ्कः {
    मुद्रय("नमस्ते, अग्नि !\n");
    प्रतिगच्छ ० ।
}
```

## 2.3. `compile`, `run`, `check`

Three subcommands cover most of the daily work:

```shell
agnic run bonjour.ag              # compile in memory and executes
agnic run bonjour.ag -- arg1 arg2 # program arguments (read by args())
agnic compile bonjour.ag -o bonjour
./bonjour
agnic check bonjour.ag            # syntax + typing + escape analysis, no binary
```

`compile` produces a native binary through `llc` + `gcc`;
`-O 0|1|2|3|s|z` picks the optimization level (default: 2); `--emit-llvm`
keeps the intermediate `.ll` — very useful to understand what the
compiler generated, and to check that a mechanism is (or is not) in the
code. `--debug` (implied at `-O0`) turns on overflow checks and
position markers.

`run` adds `--jit` (execution through `lli`, no `llc` and no linking)
and `--debug`.

## 2.4. Diagnosing your environment

```shell
agnic toolchain
```

prints the tools it found (`llc`, `gcc`), the resolved standard-library
directory and their versions. It is the first reflex when a compilation
fails for an obscure reason: a missing `llc`, a `std/` that cannot be
found.

The default compilation assumes `llc` and `gcc` are in the `PATH`; the
C runtime is embedded in the `agnic` binary and written to a temporary
file at link time. The standard library resolves to `AGNI_STD_DIR` if
it is set, otherwise to the `std/` of the compiler sources (see
chapter 13).
