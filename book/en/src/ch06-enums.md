# 6. Enums and pattern matching

## 6.1. Variants and `परीक्ष`

A `जाति` / `jati` is an algebraic type: unit variants or
payload-carrying ones. You construct with `::`, you match with
`परीक्ष` / `pariksha`:

```agni
jati vikalpah {
    asti(purnanka),
    shunyam
}

karyam mukhyam() -> purnanka {
    mana v1: vikalpah = vikalpah::asti(42);
    mana v2: vikalpah = vikalpah::shunyam;
    pariksha v1 {
        vikalpah::asti(mulyam) => {
            mudraya("valeur : %ld\n", mulyam);
        },
        vikalpah::shunyam => {
            mudraya("vide\n");
        }
    }
    pariksha v2 {
        vikalpah::asti(mulyam) => { mudraya("valeur : %ld\n", mulyam); },
        vikalpah::shunyam => { mudraya("vide\n"); }
    }
    pratigaccha 0;
}
```

```text
valeur : 42
vide
```

Unit variants are written without parentheses; the wildcard `_` (or
`अन्यथा`) captures everything else. Several variants can share an arm
(`A::x | A::y => …`), with no payload binding in the alternatives.
Like structs, `जाति` have value semantics. In memory: an `i64`
discriminant followed by the zone of the largest payload — a payload
carrying a Data Stack is stored there by pointer.

`परीक्ष` is also an **expression**: an arm can be a bare expression
(`=> x + 1`), and the match returns the value of the first arm that
produces one — an arm ended by `प्रतिगच्छ`/`त्यज`/`पुनः` produces no
value and does not take part in the result's type.

## 6.2. Patterns on scalars and structs

`परीक्ष` also matches an integer directly: literals, ranges `a..b` /
`a..=b`, alternatives. On an integer, the wildcard is mandatory
(exhaustiveness cannot be proven) and must stay the last arm.

```agni
karyam classe(n: purnanka) -> vakyam {
    pratigaccha pariksha n {
        0 => "zéro",
        1..10 => "petit",
        10..=99 => "moyen",
        100 | 200 => "rond",
        _ => "grand"
    };
}

karyam mukhyam() -> purnanka {
    mudraya("%s %s %s\n", classe(0), classe(42), classe(100));
    pratigaccha 0;
}
```

```text
zéro moyen rond
```

**Struct deconstructions** bind the named fields (the others are
ignored) and the sub-patterns recurse freely — the match must then
contain a total arm. On a scrutinee `T&`/`T?`, a pattern can go
through the reference with `&` (or `const &`); bindings copy the
values, and the `null` case of an optional requires the wildcard.

```agni
rupam Pt { x: purnanka, y: purnanka }

karyam somme(p: Pt) -> purnanka {
    pratigaccha pariksha p {
        Pt { x: 0, y: v } => v,
        Pt { x: a, y: b } => a + b
    };
}

karyam mukhyam() -> purnanka {
    mudraya("%ld %ld\n", somme(Pt { x: 0, y: 7 }), somme(Pt { x: 3, y: 4 }));
    pratigaccha 0;
}
```

```text
7 7
```
