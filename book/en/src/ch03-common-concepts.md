# 3. Common concepts

## 3.1. Variables: immutable by default

A variable is declared with `मान` / `mana`, with inference or
annotation:

```agni
karyam mukhyam() -> purnanka {
    mana age = 42;                    // inferred: purnanka
    mana nom: vakyam = "agni";        // annotated
    mana ville = "Paris";
    // mudraya checks each specifier against its argument:
    // a bad match is a compile-time error.
    mudraya("%ld %s %s\n", age, nom, ville);
    pratigaccha 0;
}
```

```text
42 agni Paris
```

A `mana` variable is **immutable**: you cannot reassign it. For a
variable you intend to modify, `परिवर्त्य` / `parivartya`:

```agni
parivartya compteur = 10;
compteur = compteur + 5;              // compteur = 15
compteur += 1;                        // 16 (compound assignment)
// compteur = "x";                    // error: type and immutability are checked
```

Immutability is **shallow**: `mana` freezes the binding, not the
content. Writing to a field (`p.x = 30`) or an element (`t[0] = 99`)
of an immutable variable remains legal — it is mutations of the
binding itself that are rejected. Parameters, for their part, stay
reassignable in the body.

Every declaration must initialize; an empty literal `[]` is accepted
only with a `shreni[T]` annotation.

**Per-thread globals.** `global parivartya compteur: purnanka = 0;`
declares a global of which every thread — `main` as well as each task —
owns its own copy, initialized once at the thread's first use. A
`mana` global cannot be reassigned.

## 3.2. Types and real widths

Agni's scalar types are as wide as they announce:

| Type | Spelling | Representation |
| :--- | :--- | :--- |
| 64-bit integer | `पूर्णाङ्कः` / `purnanka` (`i64`, `int`) | `i64` |
| Sized integers | `i8`, `i16`, `i32`, `u8`, `u16`, `u32`, `u64` | their width |
| Double-precision float | `दशांशः` / `dashamsha` (`f64`) | `double` |
| Single-precision float | `f32` | `float` |
| Boolean | `सत्यम्` / `satyam` (`bool`) | `i1` |
| String | `वाक्यम्` / `vakyam` | alias of `shreni[u8]` (section 3.4) |
| Void (return only) | `शून्यम्` / `shunyam` (`void`) | — |

There is no `char` — a character literal (`'A'`, `'\n'`) is an integer
— and no storable tuples: multiple returns are internal aggregates
(section 7.1).

```agni
parivartya v: u8 = 250;
v = v + 10;                           // 4: unsigned wraps modulo 256
mana s: i32 = -8;
mana k = s << 28 >> 1;                // -1073741824: arithmetic >>
mana l = (s as! u32) >> 28;           // 15: same value, read unsigned
mudraya("%ld %ld %ld\n", v, k, l);
```

```text
4 -1073741824 15
```

Arithmetic happens at the **width of the operands**. Signed values
overflow in debug mode (explicit abort) and wrap in release; unsigned
values always wrap. Integer division truncates toward zero (C
semantics) and always panics on division by zero or `i64::MIN / -1`,
even optimized.

## 3.3. Scalars, operators, conversions

Binary operators have Rust's precedence — bitwise operators bind
tighter than comparisons:

```agni
mana drapeaux = 1 | 4 | 8;            // 13
mana test = drapeaux & 4 != 0;        // (drapeaux & 4) != 0 → satyam
mana champ = (492 >> 4) & 15;         // 14
mana signe = -8 >> 1;                 // -4: arithmetic shift
mana inverse = ~21;                   // -22: two's complement
mudraya("%ld %ld %ld %ld %ld\n", drapeaux, test, champ, signe, inverse);
```

```text
13 1 14 -4 -22
```

Comparisons do not chain (`a < b < c` is an error); unary operators
bind tighter than everything (`-a * b` = `(-a) * b`, `-p.x` =
`-(p.x)`).

**Common type.** A binary operator works at a single type: equal
types, or a literal taking the other operand's type, or a single
implicit widening (integer or unsigned toward a wider type of the same
family, `f32 → f64`, integer → float). Everything else requires an
explicit cast — there is **no** implicit numeric conversion other than
these widenings.

**Conversions.** `x as T` converts; in debug mode it aborts if the
value changes. `x as! T` truncates without ever checking. Toward a
float, never checked; from a float toward an integer: truncation
toward zero, saturation at the bounds, `NaN → 0` — always defined,
never undefined. `परिवर्तय` / `parivartaya(x)` is the directional
conversion between `purnanka` and `dashamsha`:

```agni
mana a = parivartaya(22) / parivartaya(7);   // dashamsha: 3.142857…
mana b = parivartaya(3.99);                  // purnanka: 3
mudraya("%f %ld\n", a, b);
```

```text
3.142857 3
```

## 3.4. Strings

A string is a **byte array**: `वाक्यम्` / `vakyam` is an exact alias of
`श्रेणी[u8]`. The whole `u8` family (`u8[>..]`, `u8[k]`, `const u8[:]`,
…) is accepted wherever a string is expected, with a copy into the
array when the destination is a `shreni[u8]`. Literals are static
`const u8[:]` — seen without a copy. `+` concatenates two values of
the family; `==`/`!=` compare the bytes, length included.

```agni
mana s1: vakyam = "नमस्ते ";
mana s2: vakyam = "अग्नि !";
mana sandesha = s1 + s2;
mudraya("%s\n", sandesha);
mudraya("%ld\n", vakya_dairghyam(sandesha));   // length in bytes
```

```text
नमस्ते अग्नि !
36
```

("नमस्ते अग्नि !" in UTF-8 is 36 bytes.) The string natives
(`vakya_sankhya`, `vakya_tulana`, `anka_patha`, `dashamsha_patha`,
`patha_pankti`) are detailed in appendix B; strict parsing (`"12x"`
panics in `anka_patha`) and the stdlib utilities (casing, splitting,
searching) in chapter 10.
