# 7. Functions, methods and traits

## 7.1. Functions and multiple returns

A function is declared with `कार्यम्` / `karyam`, named and typed
parameters, and a return type after `->` (with no return type: it
returns `शून्यम्`). A function that returns a value must do so on every
path; calls and recursion are statically checked (arity, types,
existence).

Parameters without an annotation are **polymorphic** (monomorphized) —
see chapter 11. In a trait signature (`धर्म`), by contrast, the
explicit type is mandatory.

**Multiple returns.** Several values after `->`, destructured by
`mana q, r = f();` (the wildcard `_` ignores one value):

```agni
karyam divmod(a: purnanka, b: purnanka) -> purnanka, purnanka {
    pratigaccha a / b, a % b;
}

karyam mukhyam() -> purnanka {
    mana q, r = divmod(17, 5);        // q = 3, r = 2
    mana _, reste = divmod(9, 4);     // reste = 1
    mudraya("%ld %ld %ld\n", q, r, reste);
    pratigaccha 0;
}
```

```text
3 2 1
```

A multiple-return aggregate is not a storable value: it is
destructured at the declaration, and is neither passed as an operand
nor as an argument. The types returned are scalars, `रूपम्` and
`जाति` — a `श्रेणी`/`वाक्यम्` is returned **alone** (it is promoted on
return, chapter 8).

The entry point is `mukhyam`/`main`, returning `purnanka` (the exit
code).

## 7.2. Methods, `इदम्` and UFCS

In a `साधयति` / `sadhayati` block, a method implicitly receives
`इदम्` / `idam`: the caller's instance, by reference (like
`&mut self`). `idam.x = 5;` does modify the object; an ordinary
parameter, on the other hand, is a copy (section 5.2).

```agni
rupam bindu { x: purnanka, y: purnanka }

sadhayati bindu {
    karyam somme() -> purnanka { pratigaccha idam.x + idam.y; }
    karyam translate(d: purnanka) -> shunyam { idam.x = idam.x + d; }
}

karyam mukhyam() -> purnanka {
    mana p = bindu { x: 1, y: 2 };
    p.translate(10);
    mudraya("%ld %ld\n", p.x, p.somme());
    pratigaccha 0;
}
```

```text
11 13
```

**UFCS.** If the receiver's type has no method `f`, `x.f(a)` resolves
to the function `f(x, a)` in the namespace of the receiver's type — a
genuine method still takes precedence. The receiver becomes the first
argument: copied for a value parameter, borrowed (like `idam`) for a
`T&`. This is the mechanism that lets you write `p.somme()` for a free
function `somme(p: Pt)` stored in the type's module.

## 7.3. Traits (`धर्म`/`साधयति`)

A trait — an interface — is declared with `धर्म` / `dharma`,
signatures without bodies:

```agni
dharma pradarshaka {
    karyam darshaya() -> shunyam;
}

bindu sadhayati pradarshaka {
    karyam darshaya() -> shunyam {
        mudraya("bindu(%ld, %ld)\n", idam.x, idam.y);
    }
}
```

`bindu sadhayati pradarshaka { … }` binds the struct to the trait: the
compiler checks that all the methods of the trait are implemented,
with the right signatures. There are no dynamic trait objects: traits
serve as compile-time-checked contracts and documentation — the call
always stays static (`p.darshaya()`).

## 7.4. Functions as values (`vidhi`)

The type `विधिः` / `vidhi[T1, …] -> R` designates a function: a named
function converts to it implicitly, and a lambda `(params) => expr`
produces one. The values are function pointers **without capture** in
wave 1: a lambda sees only its parameters (and the global constants).

```agni
karyam double(x: purnanka) -> purnanka { pratigaccha x * 2; }
karyam applique(f: vidhi[purnanka] -> purnanka, v: purnanka) -> purnanka {
    pratigaccha f(v) + f(v + 1);
}

karyam mukhyam() -> purnanka {
    mana g: vidhi[purnanka] -> purnanka = double;
    mana i = applique((x) => x + 100, 1);      // inferred lambda
    mana j = ((x: purnanka) => x * 3)(5);      // immediate call: 15
    mudraya("%ld %ld %ld\n", g(21), i, j);
    pratigaccha 0;
}
```

```text
42 203 15
```

A `vidhi` variable is called like a function, checked against its
type; generic functions accept `vidhi` parameters.
