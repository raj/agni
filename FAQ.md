# FAQ — Agni (अग्नि)

> 🌍 *Lire en [français](FAQ.fr.md) · Documentation : [README (FR)](README.md) · [Référence du langage](docs/reference.html)*

---

## Is Agni just a programming language with translated keywords?

**On the surface, keywords are translated — in the architecture, no.**

From a lexical perspective, Agni lets you write programs in either Devanāgarī (`कार्यम्`, `मान`, `यदि`) or Latin transliteration (`karyam`, `mana`, `yadi`), and freely mix both in the same file. Sanskrit also contributes directly to Agni's syntax and conventions:
- **Punctuation**: statements can end with the traditional *danda* (`।`) or *double danda* (`॥`) just like `;`.
- **Numerals**: Devanāgarī digits (`०`–`९`) work alongside ASCII digits (`0`–`9`).
- **Naming & morphology**: concepts reflect Sanskrit roots (`मान` / *māna* for immutable bindings, `परिवर्त्य` / *parivartya* for mutable ones, `क्षेत्रम्` / *kshetram* for memory scopes, `साधयति` / *sādhayati* for trait implementations, `परीक्ष` / *parīkṣa* for pattern matching, `प्रतिज्ञा` / *pratijñā* and `नाडी` / *nāḍī* for async tasks and channels), with future plans to allow extensible multi-script keyword tables (`TODO.md`).

Under the hood, Agni is not a macro wrapper or preprocessor over another language:
- **Native compiler in Rust → LLVM**: `agnic` lexes, parses, typechecks, monomorphizes generics, and emits LLVM IR compiled via `llc` and linked with `gcc` and a small C runtime (`runtime/runtime.c`) into native 64-bit ELF binaries.
- **Goose-inspired Data Stack memory model**: thread-local 64 MB bump stacks with instant block-level rollback (`क्षेत्रम्`), interprocedural static escape analysis, automatic two-phase value promotion on return, dedicated stacks for local growable arrays (`श्रेणी`) with $O(1)$ pointer-stable `योजय`, and **zero garbage collection or manual lifetime annotations**.
- **Flat inline value layout**: structs (`रूपम्`), enums (`जाति`), fixed arrays (`T[k]`), slices (`T[:]`), and async captures are laid out inline by actual size and alignment.
- **Checked runtime & structured concurrency**: checked division (panic on `/ 0` and overflow in `--debug`), structured `असमकालिक` tasks joined automatically at scope exit, and a prototype LSP (`lsp/mukhyam.ag`) written in Agni itself.

---

## Wait — didn't NASA say Sanskrit is the "ideal language for computers and AI"?

**No. That is a widespread internet myth, and Agni makes no such claim.**

The rumour typically traces back to a 1985 article by Rick Briggs in *AI Magazine* (*"Knowledge Representation in Sanskrit and Artificial Intelligence"*), which examined how classical Sanskrit grammatical analysis (especially *kāraka* semantic role theory) can inspire semantic networks in natural-language processing research. It did **not** say NASA adopted Sanskrit for programming, nor that Sanskrit is technically superior for building compilers or computers.

Agni's choice of Sanskrit is a **cultural and aesthetic homage** to a linguistic heritage and to the history of formal grammar — **not a technical claim that Sanskrit (or any natural language) is superior to others** for computation. A compiler stands on its type system, memory semantics, diagnostics, and code generation, not on the natural language used to spell its keywords.

---

## Why Pāṇini? How does Sanskrit relate to formal computer science?

In the **history of science**, Pāṇini's *Aṣṭādhyāyī* (*"Eight Chapters"*, c. 5th–4th century BCE) is widely recognized as one of the earliest known formal **generative grammars**.

In nearly 4,000 compact rules (*sūtras*), Pāṇini formalized the morphology and phonology of Sanskrit using mechanisms strikingly familiar to compiler engineers:
- **Context-sensitive rewrite rules** ordered with precedence and meta-rules (*paribhāṣā*).
- **Symbolic class abbreviations (*pratyāhāra*)** for compact sets of phonemes.
- **Recursive rule application** and **zero-morphemes (*lopa*)** acting as explicit elision markers.

Several modern computer scientists have noted this historical parallel — for example, **Backus–Naur Form (BNF)**, used to specify modern programming language grammars, has sometimes been nicknamed **Pāṇini–Backus Form** in recognition of Pāṇini's notation.

Agni salutes that scientific milestone by pairing formal systems engineering with bilingual Devanāgarī and Latin syntax.

---

## Do I have to install a Devanāgarī keyboard to try Agni?

No. Every keyword, built-in function, number, and statement separator has an exact Latin transliteration (`karyam`, `mana`, `0`–`9`, `;`), and `examples/` ships paired versions (`<name>.ag` in Devanāgarī and `<name>_latin.ag` in Latin). If you would like to type Devanāgarī anyway, see the input guide in **[Annexe D of `docs/reference.html`](docs/reference.html#d)**.

---

## Why can I return a reference to my argument, but not to a local variable?

Because every reference has a **root** — the variable that owns the targeted storage — and a reference cannot outlive its root. In `karyam g(b: Boite&) -> purnanka& { pratigaccha &b.v; }`, the root of `&b.v` is not the local parameter `b`: extraction walks through the reference up to the caller's object. `g`'s summary says "root = argument 0", and the call site substitutes the real root — so the returned reference may legitimately be stored or returned while the caller's object lives.

Conversely, `&x` on a function local has `x` itself as its root, and `x` dies at return: the compiler refuses, naming both positions ("reference rooted at `x`… its root is shorter than the destination (the return of …)"). The same substitution catches the indirect case: returning `g(&b)` where `b` is a local of a `क्षेत्र` is refused, because the substituted root `b` dies at block exit, before the return. See the "Racines et extraction" section of the [reference](docs/reference.html#s6-ref-roots).

Note that Agni does **not** enforce Rust-style exclusivity: two writable references to the same root are legal. Only lifetimes are checked.

---

## What can a C function called via `extern fn` break?

The boundary is **raw on the C side, checked on the Agni side**. On the Agni side, everything is verified before the call: only wave-1 types cross (scalars, `T&`, `वाक्यम्` as a parameter), and escape and capture rules apply to arguments exactly as for an ordinary call. On the C side, nothing is analyzed: the function may write through a `T&` (including corrupting a `रूपम्` if its layout assumption is wrong), read or write a `वाक्यम्` buffer up to the first NUL byte, retain a pointer handed in by the caller, or crash the process. Choosing signatures whose contract you know is your responsibility.

What C **cannot** do through a declared signature: receive a forged Agni handle (`श्रेणी`, slices, `नाडी` and task handles are refused at the boundary), return a string whose lifetime would be untrackable (`वाक्यम्` in return position is refused), or slip past the linker — a missing library is an explicit `-l…` error, not silence. See the "Fonctions externes C" section of the [reference](docs/reference.html#s10-ffi).

---

## What is `T?` for, and why can't I dereference an optional reference?

`T?` is a reference that may hold `null` (address 0) — for example "the optional result of a lookup" — at zero cost, with no allocation or discriminant. The price of that freedom: the compiler refuses any dereference until the flow has proved the value non-null. The proof comes from a non-null initialization or `.=`, an `r != null` test (true branch), or an abrupt exit (`if r == null { return … }` proves the rest). It is the same principle as roots: safety is static and path-local, with no lifetime annotations. See the "Références optionnelles" section of the [reference](docs/reference.html#s6-optref).
