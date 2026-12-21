# 5. Structs

## 5.1. Declaring and instantiating

A struct is declared with `रूपम्` / `rupam` and instantiated
literally, field by field:

```agni
rupam bindu {
    x: purnanka,
    y: purnanka
}

karyam mukhyam() -> purnanka {
    mana p: bindu = bindu { x: 10, y: 20 };
    mudraya("%ld %ld\n", p.x, p.y);
    p.x = 30;                          // field mutation
    pratigaccha 0;
}
```

```text
10 20
```

A field may declare a default value (`= expr`): at instantiations
that omit it, the expression is evaluated and checked against the
type of the field. Omitting a field without a default remains an
error.

```agni
nityam base: purnanka = 100;
rupam Pt { x: purnanka = 7, s: vakyam = "defaut", y: purnanka = base + 1 }

karyam mukhyam() -> purnanka {
    mana a = Pt { x: 1 };              // s = "defaut", y = 101
    mudraya("%s %ld\n", a.s, a.y);
    pratigaccha 0;
}
```

```text
defaut 101
```

## 5.2. Value semantics

A `रूपम्` (like a `जाति`) **owns** its value — that is the central
difference with a pointer:

- `mana q = p;` and `q = p;` **copy** all the fields; modifying `q`
  does not touch `p`;
- a parameter receives a **copy**: its modifications are not visible
  to the caller — except `idam` in a method (chapter 7);
- the return hands back a copy valid independently of the callee's
  locals;
- a `रूपम्` field is **embedded by value** in the enclosing struct (no
  hidden pointer), and storing a struct into a `श्रेणी` embeds it
  inline at its real size.

```agni
rupam antah { b: purnanka }
rupam bahya { i: antah, n: purnanka }

karyam nirmaya(v: purnanka) -> bahya {
    pratigaccha bahya { i: antah { b: v }, n: 1 };
}

karyam mukhyam() -> purnanka {
    mana o = nirmaya(5);
    mana copie = o;                    // copy by value
    o.i.b = 6;
    mudraya("%ld %ld\n", o.i.b, copie.i.b);
    pratigaccha 0;
}
```

```text
6 5
```

Immediate consequence: a recursive-by-value type (a struct containing
itself, directly or through another one) has no finite size and is
rejected. For a tree-shaped data structure, store the nodes in a
`श्रेणी` and designate them by index — or by relative reference
(section 4.4).
