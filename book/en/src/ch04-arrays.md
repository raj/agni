# 4. Arrays and own stacks

## 4.1. `श्रेणी`: the dynamic array

A `श्रेणी` / `shreni[T]` is a dynamic array allocated on the data
stack: a contiguous block `[size | element 0 | element 1 | …]`, each
element at its real size according to its type.

```agni
karyam mukhyam() -> purnanka {
    mana ankani = [1, 2, 3, 4, 5];       // literal, inferred type
    mana x = ankani[2];                  // read: 3
    ankani[0] = 100;                     // write
    mudraya("%ld %ld %ld\n", x, ankani[0], ankani.dairghyam());
    pratigaccha 0;
}
```

```text
3 100 5
```

Elements are homogeneous (`[1, 2.5]` is an error), of any type —
including nested arrays (`shreni[shreni[purnanka]]`) and structs
(chapter 5). Any out-of-bounds access panics at runtime with the
position:

```text
🔥 [अग्नि-प्रमाद / Agni Panic] : Index hors limites : index 7 pour une taille de 3
```

The empty literal `[]` needs an annotation (`shreni[T]`): with no
element, the type comes from the annotation.

## 4.2. Pushing without copying (`योजय`)

`योजय` / `yojaya` / `push` appends an element at the end of an array.
On a **growing local variable**, it is a plain advance of the top of
*its own stack*: O(1), never a copy, even interleaved with other
arrays — and the address of the elements is stable until the variable
goes out of scope.

```agni
karyam mukhyam() -> purnanka {
    mana carres: shreni[purnanka] = [];
    parivartya i = 1;
    yavat (i <= 5) {
        carres.yojaya(i * i);
        i = i + 1;
    }
    mudraya("%ld %ld\n", carres.dairghyam(), carres[4]);   // 5 25
    pratigaccha 0;
}
```

The target of a `योजय` must be a growing local variable or a `श्रेणी`
field of a struct. Pushing onto a parameter, a reference (`T&`), an
array element or a temporary value is rejected at compile time —
otherwise the array would have to be copied and the references to its
elements would become wrong. Struct fields live on the common stack:
their `योजय` may copy (copy fallback if the field is not at the top),
and it is rejected if a view (`&…[…]`, slice) targets its elements in
the same function.

The read-modify counterparts: `pop()` removes and returns the last
element (panic on empty), `clear()` empties, `resize(n)` sets the
length (filled in with default values), `cap()` reads the capacity.
These three operations belong to the `T[>..<]` type (growing *and*
shrinking); a `T[>..]` rejects them at type check. The same blocking of
active views applies as for all families (section 4.3).

**Explicit copies.** Declaring or reassigning a growing variable from
a location of the same type (`mana b = a;`) is rejected — an O(n)
implicit copy: use `copy(a)` for an explicit deep copy. Literals,
calls and parameters (shared handles) are not copies.

## 4.3. Array families

Beyond the `श्रेणी` (`T[>..]`, growing), Agni keeps length and capacity
as two separate things:

- **`T[k]` — fixed array.**_exactly_ `k` elements in a row, in the
  variable or the field. Index checked against `k`. No `योजय`.
- **`T[..k]` — bounded.** `k` elements in a row preceded by a current
  length: `push` bounded by the capacity (panic when full),
  `pop`/`clear`/`resize` in place, `cap()` is `k`.
- **`T[..]` — runtime capacity.** Allocated at construction for its
  exact capacity; the length varies underneath without ever moving the
  address.
- **`T[]` — frozen.** Sized at construction, fixed length:
  `push`/`pop`/`clear`/`resize` rejected, elements mutable.
- **`u8[varint]`** (and `T[varint]` in general): the element count is
  encoded in LEB128 in front of the data — 1 header byte for small
  lengths instead of 8. Length frozen at construction.

```agni
karyam mukhyam() -> purnanka {
    parivartya b: purnanka[..4] = [10, 20];
    b.yojaya(30);                 // length 3, fixed storage
    mana x = b.pop();             // 30
    b.resize(4);                  // [10, 20, 0, 0]
    mudraya("%ld %ld %ld\n", b.dairghyam(), b.cap(), x);
    pratigaccha 0;
}
```

```text
4 4 30
```

All families share the same block: `pop`/`clear`/`resize` are rejected
on a container whose element is targeted by a reference or a slice
created *before* the operation in the same function — a view created
after targets the new content and stays valid.

## 4.4. References and slices

A reference `T&` (or `const T&`) is a pointer to the designated
storage, with **transparent access**: fields, indexing, methods and
operands see the designated storage. `&location` (variable, field or
element — never a temporary value) creates one; `r = v` writes
**through** it; `r .= &x` reassigns the reference itself; `.==`/`.!=`
compare identities.

```agni
karyam mukhyam() -> purnanka {
    parivartya x: purnanka = 10;
    parivartya r = &x;
    r = 32;                       // x is 32
    mana v = r + 8;               // 40: transparent access
    mudraya("%ld %ld\n", x, v);
    pratigaccha 0;
}
```

```text
32 40
```

A slice `T[:]` is a **view** `(address, length)` over a `shreni`, a
fixed array or another slice: indexing and writes pass through it, no
`योजय`, bounds checked at creation (`a[1..4]`, `a[..2]`, `a[2..]`,
`a[:]`, inclusive form `a[1..=2]`).

References and slices are **rooted**: each designates the storage of a
root variable, and cannot outlive it. Storing (variable, return) a
reference in a location whose scope is shorter than its root is a
compile-time error that names both positions; returning a view into a
function's local variable is rejected. Chapter 8 gives the complete
root rules.

References can also be **optional** (`T?`, the `null`/`रिक्तम्` literal)
or **compact relative** (`T&<u32 in pool>`: an element offset instead
of a pointer) — see section 6 of the language reference.
