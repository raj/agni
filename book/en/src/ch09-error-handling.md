# 9. Error handling

Agni has three paths, complementary and all explicit: panicking for
bugs (there is no way to continue correctly), returning an `Option` or
a `Result` for expected absences and errors, and — for well-marked
cases — the long-distance return.

## 9.1. Panicking cleanly

Many situations are detected at runtime and stop the program with a
located message (file, line, column) rather than undefined behavior:
division by zero (always, even optimized), index out of bounds, signed
overflow in debug mode, reading an unparseable string with
`anka_patha`, insertion of an invalid regex pattern rejected at
compile time rather than at runtime…

```agni
karyam mukhyam() -> purnanka {
    mana t: shreni[purnanka] = [1, 2, 3];
    mudraya("%ld\n", t[7]);      // panic: Index out of bounds
    pratigaccha 0;
}
```

```text
🔥 [अग्नि-प्रमाद / Agni Panic] : Index hors limites : index 7 pour une taille de 3
```

`निश्चयम्` / `assert(cond)` is your explicit panic, with the source
position:

```agni
nishchayam(x > 0);   // or assert(x > 0);
```

The discipline of the language means that most *lifetime* errors
cannot happen at runtime: they are rejected at compile time (chapter
8). What panics are the invariants of values (indices, divisions,
conversions checked in debug mode).

## 9.2. `Option` and `Result`

The stdlib (`std/vikalpa.ag`, via the umbrella `std/mula.ag`) provides
`Option<T>` — `option_some`/`option_none`, `.is_some()`,
`.unwrap_or(d)`, `.map(f)`, `.filter(p)`, `.and_then(f)`,
`.or_else(fallback)`, `.expect(msg)`, `.ok_or(err)` — and
`Result<T, E>` — `result_ok`/`result_err`, `.is_ok()`, `.unwrap_or(d)`,
`.map(f)`, `.map_err(g)`, `.and_then(f)`, `.or_else(g)`, `.expect(msg)`,
`.unwrap_or_else(f)`, `.ok()`, `.err()`. A complete example:

```agni
aayaata "std/mula.ag";

karyam diviser(a: purnanka, b: purnanka) -> Result<purnanka, vakyam> {
    yadi (b == 0) {
        pratigaccha result_err<purnanka, vakyam>("division par zero");
    }
    pratigaccha result_ok<purnanka, vakyam>(a / b);
}

karyam mukhyam() -> purnanka {
    mudraya("%ld %s\n", diviser(100, 4).unwrap_or(-1), diviser(1, 0).err().unwrap_or("ok"));
    pratigaccha 0;
}
```

```text
25 division par zero
```

`?`-like propagation does not exist: you compose with `map`/`and_then`,
or you branch explicitly. The APIs that fail "normally" (`json_parse`,
`csv_parse`, `base64_decode`, binary reads) return `Option`s — never a
panic for a malformed input (chapter 10).

## 9.3. Long-distance return

For code that must abandon several call frames (a parser failing deep
down, an interpreter exiting a block), Agni has the **long-distance
return**: `pratigaccha valeur from cible;` returns `valeur` directly
to the function named `cible` — unwinding the intermediate frames
(with their `defer`s and stack restorations), with no intermediate
value to propagate from return to return.

```agni
karyam cherche() -> purnanka {
    boom();
    pratigaccha 0;
}

karyam boom() -> shunyam {
    pratigaccha 42 from cherche;
}

karyam mukhyam() -> purnanka {
    mudraya("%ld\n", cherche());   // 42, with boom returning nothing at all
    pratigaccha 0;
}
```

```text
42
```

The constraints are statically checked: the target must be an ancestor
in the *possible* call chain (if no caller can provide it, that is a
typing error), the transported type is a flat value (a 256-byte buffer
at runtime), and the return is caught at the target like an ordinary
return — promotion included.
