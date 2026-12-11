# Agni: a natively compiled language with Sanskrit keywords — and a memory model worth stealing

> **Brouillon** — article de fond pour un blog ou dev.to (version anglaise,
> audience internationale). À relire, personnaliser (anecdotes, motivations)
> et compléter avec les chiffres de `benches/results/` du jour de publication.
> Publier le même jour que le « Show HN » (voir `show-hn.md`).

*Reading time: ~10 minutes. Code samples use the Latin transliteration; every
keyword also exists in Devanāgarī and both scripts mix freely.*

---

## Why another language?

Because building one teaches you things no amount of *using* languages does —
and because the constraint I chose made every design decision concrete.

Agni (अग्नि, "fire") is a small statically-typed language whose keywords are
written in Sanskrit: `karyam` declares a function, `mana` an immutable binding,
`parivartya` a mutable one, `kshetram` a memory scope, `yadi` a conditional,
`pariksha` a pattern match. It compiles to LLVM IR, then to a native 64-bit
binary via `llc` and `gcc`, with a ~1 100-line C runtime. No interpreter, no
transpilation to C, no JavaScript.

The Sanskrit part is the surface. Under it, Agni is a serious attempt at a
memory model I have wanted for years: **stack allocation everywhere, a GC
nowhere, and no lifetime annotations** — while still allowing multiple
references, mutation, and returning heap-free values by move.

This post is about that model, about the milestone I just landed (flat enum
layout — the last hidden pointers are gone), and about what building it taught
me. It is v0.2.0, ~30 000 lines of Rust, 281 tests, and 165 sample programs
run through four harness families — the 70 `run` programs are compiled at
`-O0` *and* `-O2` with byte-exact output, the 80 `fail` ones must be rejected
with the expected error, and the 9 `panic` / 6 `debug_panic` ones pin runtime
checks.

## The model: data stacks with rollback

Every thread owns 64 MB `mmap`'d **data stacks** with a guard page. Allocation
is a pointer bump. A scope block — `kshetram`, literally "container" — saves
the stack top and rolls it back at exit, *including* abnormal exits (`break`,
`continue`, `return` from nested blocks):

```ag
karyam filtrer(xs: shreni[purnanka]) -> purnanka {
    kshetram {
        mana tmp: shreni[purnanka] = [];
        prati v anu xs {
            yadi (v % 2 == 0) { tmp.yojaya(v); }   // O(1) push
        }
        pratigaccha somme(tmp);   // tmp is promoted before the rollback
    }
}
```

The hard part is the word *promoted*. If you return a value that was allocated
inside the scope, rolling the stack back would leave the caller with a dangling
pointer. So a static escape analysis — interprocedural, computed to a fixpoint
— finds every value that survives its scope, and the codegen emits a
**two-phase promotion**: copy the value (and everything it points to) into a
staging area, rewind the stack to the function's entry level, then move the
staging area down. The returned value is valid; everything else is reclaimed in
one instruction.

No GC. No borrow checker. No `'a` annotations. The trade-offs are real and I
will come back to them.

## Flat by default: the last hidden pointers are gone

A value in Agni is *inline*: structs embed their fields, fixed arrays embed
their elements at one byte per element when the type says so, slices are two
words, and enums are a tag followed by their largest payload — stored inline,
never behind a hidden pointer. `sizeof(Option<u8>)` is 16 bytes; an enum whose
payload is a two-field struct is 24; recursive types are rejected (build trees
over arrays of indices instead — the same constraint GNU/Goose-style runtimes
embrace).

The milestone I just shipped removed the last exception. Enums used to carry a
slot holding either a widened scalar or a pointer to a Data-Stack copy of the
payload; constructing a value with a struct payload silently allocated and
copied. Now the payload is embedded, a benchmark building and matching 10
million values got ~30% faster and ~4× less memory, and the compiler functions
that existed only to serve the slot (`emit_to_slot` and friends) are deleted.

Async captures got the same treatment: when a task captures variables by value,
they are laid out in a typed struct passed to the spawned thread — a struct
field of type `Option<Pt>` is 24 bytes in the environment, not a pointer into
the parent's stack.

## Growth that cannot move memory

Growable arrays (`श्रेणी`/`shreni`, grow-only) are the reason the model works.
Each local growable variable owns a dedicated stack: `push` is an 8-byte
pointer bump, and *element addresses are stable for the variable's whole
lifetime* — a reference to element 0 survives a million pushes. This is
verified by a fixture: take a reference, push a million values, compare.

The interesting rule is what the compiler *refuses*. Growth is only allowed on
a local growable variable or on a struct field (the common stack). Pushing
through a parameter, a reference, or an element of another array is a compile
error — because those arrays may have to move, and a move would silently
invalidate references taken earlier. Before this rule, such a push existed and
worked by copying; the copy made pre-existing references stale, in a way the
documentation honestly called a "frozen view". Now it cannot happen at all. The
two cases the analysis cannot see (a method growing a field whose owner is
referenced by the caller) are tracked as P2 items in the roadmap.

## Checked where it matters

`/` by zero panics in every mode. Integer overflow and lossy casts panic in
`--debug` (and at `-O0`). Bounds are checked on every index. `printf` format
strings are verified at compile time against the argument types. And the
runtime is 1 100 lines of C you can read in one sitting.

Every sample program in `tests/programs/` is compiled at `-O0` *and* `-O2`,
executed, and its output compared byte-for-byte. There are 165 of them, plus
281 unit/integration tests.

## Why Sanskrit?

Two honest reasons and one dishonest one I explicitly refuse.

The first reason is the constraint. A bilingual syntax — every keyword in
Devanāgarī *and* in Latin transliteration, mixable in one file — forced the
lexer, the error messages, the LSP and the docs to treat the surface as data,
not as hardcoded strings. That discipline paid off everywhere else.

The second is the homage. Pāṇini formalized Sanskrit in the *Aṣṭādhyāyī*:
~4 000 rules, meta-rules, recursive derivation — a generative grammar that
anticipates by two millennia the formal systems we use to describe programming
languages (the BNF connection is real enough that people call it
*Pāṇini–Backus Form*). Agni is a tribute to that heritage.

The refused reason is the internet myth that "NASA declared Sanskrit the ideal
language for computers". It traces to a 1985 *AI Magazine* paper about
knowledge representation, not about programming languages, and Agni's FAQ
addresses it directly. A compiler stands on its semantics, not on the language
its keywords come from — and I claim no superiority for Sanskrit beyond the
pleasure of its precision.

## What exists, what does not

Today: integers `i8`–`u64`, `f32`/`f64` with checked casts; growable and fixed
arrays, slices; structs and enums with methods and traits (`धर्म`); generics by
monomorphization with untyped polymorphic parameters; multiple returns;
references and slices with escape analysis; async tasks with typed joins and
channels; a standard library (math, strings, I/O, `Option`/`Result`); a CLI
(`agnic run`, `check`, `compile`, `toolchain`); a language-server *prototype
written in Agni itself* — the plan is for the self-hosted compiler to power it.

Not yet: closures and higher-order functions, `T?` optionals with
flow-sensitive narrowing, `defer`/`guard`, `extern fn` FFI, visibility
modifiers, typed channels, `varint` and binary serialization, a complete LSP.
Recursive data structures must go through arrays of indices (by-value recursion
is rejected — see the FAQ), which is the same arena style the self-hosting plan
uses.

## Try it

```bash
git clone https://github.com/raj/agni && cd agni
cargo build --release
./target/release/agnic run examples/namaste_latin.ag
./target/release/agnic toolchain        # checks llc + gcc + stdlib
```

You need `llc` (rustup component `llvm-tools` or a system LLVM) and `gcc`.
The roadmap is in the repository: next is reference-safety inference, `extern
fn` for FFI, and removing the last `malloc`s from the runtime.

If the memory model resonates — or if you see a hole in it — I genuinely want
to hear from you. The whole thing is ~30 000 lines of Rust and a weekend of
reading.
