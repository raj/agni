# Brouillons Reddit — r/ProgrammingLanguages, r/sanskrit, r/developersIndia

> **Brouillons** — à relire et adapter avant publication (ton, anecdotes,
> chiffres du jour). Poster après le « Show HN » et la mise en ligne de la
> référence sur GitHub Pages. Les règles des subreddits priment sur ces
> brouillons : vérifier leurs consignes d'autopromotion avant de poster.

---

## r/ProgrammingLanguages — post de conception

**Titre** : *Agni: stack-based memory management (no GC, no borrow checker), flat value layout, and a compiler that refuses to move memory under references*

**Corps** :

I have been building Agni, a small statically-typed language that compiles to
native code through LLVM. The keywords are in Sanskrit (with a full Latin
transliteration — the surface is the least interesting part), but this post is
about the memory model, because I would like this community's opinion on its
trade-offs.

**The model.** Each thread owns 64 MB `mmap`'d data stacks. Allocation is a
pointer bump; a scope block (`kshetram`) saves the stack top and rolls it back
at exit, even on abnormal exits. A static escape analysis — interprocedural,
computed to a fixpoint — detects values that outlive their scope and emits a
two-phase promotion (copy to a staging area, rewind, move down) so returned
values survive. There is no GC, no borrow checker, no lifetime annotations, and
no aliasing restrictions: multiple references to the same object are fine.

**Flat layout.** Structs, fixed arrays, slices, enum payloads and async-task
captures are embedded inline at their real size and alignment. Enums are a
tag followed by their largest payload — the recent milestone removed the last
hidden pointer (an indirect slot that silently heap-copied struct payloads).

**Growth without moves.** Growable arrays (`श्रेणी`) each get a dedicated
stack: `push` is a pointer bump and element addresses are stable for the
variable's lifetime (a fixture takes a reference to element 0 and pushes a
million values). To guarantee that, the compiler *refuses* growth through
parameters, references, array elements or temporaries — those arrays may have
to move, and a move would invalidate references taken earlier. For struct
fields (which live on a common stack), a conservative guard refuses a push
when a reference or slice into that field exists in the same function.

**The trade-offs I know about**, and how you would handle them:

1. By-value recursion is impossible in a flat layout (infinite size). Agni
   rejects it and points at the arena style: store nodes in a growable array
   of structs, reference them by index. Is that acceptable ergonomics, or does
   it push people back to pointer-heavy designs?
2. Struct fields that own growable arrays still live on a common stack; when
   the field is not at the stack top, growth copies (O(n)). Assigning dedicated
   stacks per field is on the roadmap ("root structs"), but it interacts with
   value semantics: a copied struct currently *shares* its field arrays. How
   would you spec copy semantics for containers inside values?
3. The escape analysis is interprocedural but flow-sensitive parts (a method
   growing a field the caller holds a reference into) are not caught yet. What
   is the cheapest sound approximation you have seen in real compilers?

Repo and docs in the comments. Everything above is verified by fixtures: a
reference to element 0 surviving a million pushes, byte-exact outputs at two
optimization levels, and the compiler refusing each growth form that would
move memory.

---

## r/sanskrit — post court (anglais, ton patrimonial)

**Titre** : *I built a programming language whose keywords are in Sanskrit (compiled to native code via LLVM)*

Namaste! I have been building Agni, a small programming language that pays
homage to Sanskrit's grammatical tradition: keywords like `कार्यम्` (function),
`मान` (immutable binding) and `क्षेत्रम्` (scope) exist in Devanāgarī and in
Latin transliteration, and you can mix both freely. Sanskrit numerals
(`०`–`९`) and the danda (`।`) work as well.

The language itself is real: it compiles to native binaries through LLVM, with
a memory model inspired by the Goose language design (stack allocation, instant
scope rollback, no garbage collector), generics, pattern matching, structured
concurrency, and a standard library. There is a reference manual and a
prototype language-server written in Agni itself.

I would love feedback from Sanskrit readers: are the chosen terms
(`क्षेत्रम्` for a memory scope, `परीक्ष` for pattern matching, `प्रतिज्ञा` for
a task handle) natural to you? What would better words be? (The roadmap
includes extensible keyword tables for other languages and scripts.)

Link and docs in the comments. Dhanyavāda!

---

## r/developersIndia — post court

**Titre** : *I built a programming language with Sanskrit keywords that compiles to native binaries via LLVM (open source, feedback welcome)*

Hi! Sharing Agni, a hobby language I have been building for a while: keywords
in Sanskrit or Latin transliteration (mixable), compiled to native binaries via
LLVM (no interpreter), with a stack-based memory model (no GC), generics,
pattern matching, structured concurrency and a small standard library. ~30k
lines of Rust, 281 tests, v0.2.0.

Repo + docs in the comments. I would especially value feedback from folks who
have built compilers or runtimes: the memory model (data stacks, escape
analysis, value promotion) is the part I would like reviewed. The FAQ explains
what the Sanskrit choice is and is *not* — it is a cultural homage to Pāṇini's
formal grammar, not a technical superiority claim.

---

## Notes de diffusion (à ne pas publier)

- **Ordre conseillé** : GitHub Pages en ligne → article blog/dev.to → Show HN
  le même jour → r/ProgrammingLanguages 24–48 h après (post distinct, orienté
  conception) → r/sanskrit et r/developersIndia la semaine suivante →
  diffusion ciblée (Samskrita Bharati, Maurice) ensuite.
- **Prérequis P0** avant toute publication : licence, README anglais, dépôt
  public, binaires téléchargeables (sinon le Show HN se solde par « no build »).
- **Réponses à préparer** pour HN : (1) « why Sanskrit? » → FAQ ; (2) « GC vs
  borrow checker » → le paragraphe *trade-offs* de l'article ; (3) « is this
  just translated keywords? » → la FAQ et le modèle mémoire ; (4) « self
  hosting? » → Phase 10 (arène, portage passe par passe).
- **Mesurer** : étoiles, referrers, retours techniques (issues), et relire les
  threads sous 24 h — les questions non traitées le premier jour coûtent le
  plus.
