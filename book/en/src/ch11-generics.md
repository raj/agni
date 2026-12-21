# 11. Generics

Functions, methods, `रूपम्`, `जाति` and `साधयति` blocks accept type
parameters in angle brackets: `<T>`, `<T, E>`. Genericity is resolved
by **monomorphization** before the type checker and LLVM: zero cost at
runtime (each instantiation is a concrete function/​type), and the
escape rules of chapter 8 apply to each copy as if it had been written
by hand.

```agni
rupam Boite<T> { valeur: T }

sadhayati Boite<T> {
    karyam lire() -> T { pratigaccha idam.valeur; }
}

jati Choix<T> { Plein(T), Vide }

karyam defaut<T>(c: Choix<T>, d: T) -> T {
    pratigaccha pariksha c {
        Choix::Plein(v) => v,
        Choix::Vide => d
    };
}

karyam mukhyam() -> purnanka {
    mana a = Boite<purnanka> { valeur: 42 };
    mana b = Boite<vakyam> { valeur: "feu" };
    mudraya("%ld %s %ld\n", a.lire(),
        defaut(Choix::Vide, "rien"), defaut(Choix::Plein(7), 0));
    pratigaccha 0;
}
```

```text
42 rien 7
```

Inference happens at the call site: the type arguments are deduced
from the arguments, then if necessary from the expected type; literals
(`42`, `[]`) let concrete types take precedence, and are then refined
in a second pass. Nested angle brackets (`Box<Choix<i32>>`) read
without ambiguity — the `>>` splits into two `>`.

Two guards:

- **Termination.** Finite permutations (`f<A, B>` → `f<B, A>`)
  terminate; a specialization whose types grow endlessly (`f<T>` →
  `f<Box<T>>`, or `Bad<T> { x: Wrap<Bad<Wrap<T>>> }`) is rejected at
  compile time.
- **Forbidden.** `मुख्यम्` (`main`) and `प्रकार` aliases cannot be
  generic.

A function or method parameter **without an annotation** automatically
declares a polymorphic type parameter (chapter 7):
`karyam egaux(a, b) -> satyam { pratigaccha a == b; }` is a generic
function in `a` and `b`. In a `धर्म` signature, by contrast, the
explicit type is mandatory.

Generic functions also accept `vidhi[T] -> T` parameters specialized
by the monomorphization — for instance the `map`/`filter`/`and_then`
combinators of `Option` and `Result` (chapter 9), which take typed
lambdas.
