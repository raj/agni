# Show HN: Agni – a natively compiled programming language in Sanskrit

> **Brouillon** — à relire et personnaliser avant publication. Le titre est
> celui retenu dans `TODO.md` (Phase 9). Poster un mardi ou mercredi matin
> (heure US), après que les prérequis P0 sont faits (licence, README anglais,
> binaires, dépôt public) et que `docs/reference.html` est en ligne sur Pages.

---

**Titre** : `Show HN: Agni – a natively compiled programming language in Sanskrit`

**Lien** : le dépôt GitHub (ou la page Pages si elle est en ligne).

**Texte d'accompagnement** :

Hi HN! I spent the last months building Agni (अग्नि), a small programming
language whose keywords are written in Sanskrit — and which compiles to real
native 64-bit binaries through LLVM. No interpreter, no transpilation to
another language: `agnic` lexes, parses, typechecks, monomorphizes and emits
LLVM IR, then `llc` and `gcc` produce the binary, with a ~1000-line C runtime.

Repo: https://github.com/raj/agni (v0.2.0, Rust, MIT/Apache-2.0)
Docs: https://raj.github.io/agni/reference.html

```ag
// examples/namaste_latin.ag
karyam mukhyam() -> purnanka {
    mudraya("Namaste, Agni!\n");
    pratigaccha 0;
}
```

The syntax exists in Devanāgarī and in Latin transliteration, and you can mix
both in the same file — every keyword, type and builtin has both forms
(`कार्यम्`/`karyam`, `श्रेणी`/`shreni`), Sanskrit numerals work too.

What I would most like feedback on is the memory model, because it is the part
that is *not* just translated keywords:

- **Data stacks instead of a GC or a borrow checker.** Each thread owns 64 MB
  `mmap`'d stacks; allocation is a pointer bump, and a scope block (`क्षेत्रम्`)
  rolls it back instantly. A static escape analysis (interprocedural, computed
  to a fixpoint) finds values that outlive their scope and automatically
  promotes them with a two-phase copy. No GC pauses, no lifetime annotations,
  and no aliasing restrictions like Rust's: multiple references, no `mut` bolts.
- **Flat value layout.** Structs, fixed arrays, slices, enum payloads and async
  captures are embedded inline at their real size and alignment — the recent
  work removed the last hidden pointers: an enum is a `i64` tag followed by its
  largest payload, stored inline, and a benchmark building/matching 10M enum
  values got ~30% faster and ~4× less memory when the indirection died.
- **Growth can never silently move an array.** Growable arrays live on their
  own stack, so `push` is O(1) with stable element addresses (a reference to
  the first element survives a million pushes). The compiler rejects growth
  through parameters, references or elements — the one place where a move was
  still possible (struct fields on the common stack) is guarded when a live
  reference exists, with the remainder tracked on the roadmap.
- **Structured concurrency.** Tasks launched in a scope are joined
  automatically at its exit (normal return, break, or panic), channels are
  typed, and the whole thing is deadlock-free by construction within a scope.

It is checked: division by zero panics in all modes, integer overflow and
lossy casts in `--debug`, `printf` format strings are verified at compile time,
281 tests, and 165 sample programs — the 70 `run` ones are compiled at
`-O0` and `-O2` with byte-exact output, the rest pin compile errors, runtime
panics and debug behavior.

Honest limits: channels carry 64-bit integers for now, no closures yet, no
visibility modifiers, the LSP is a prototype (written in Agni itself!), and
the runtime still has a handful of `malloc`s that the roadmap removes. On the
Sanskrit side: this is a cultural homage to a linguistic heritage and to
Pāṇini's formal grammar (the FAQ addresses the "NASA said Sanskrit is ideal
for computers" myth — it did not), never a claim that one natural language is
better for programming.

Ask: what would you want from a stack-based memory model like this before
trusting it? And if you read the docs — what is unclear?

---

**Premier commentaire à préparer** (poster soi-même en réponse) :

- Une démo de 60 secondes en ASCII (build → run → binaire de 60 Ko).
- Le programme de concurrence structurée (tâches + canaux + jointure
  automatique) avec sa sortie.
- La réponse courte au « pourquoi le sanskrit » avec le lien vers la FAQ.
- Les benchmarks avant/après du layout en ligne (`benches/results/`).
