# 10. Collections and the standard library

The standard library lives in `std/` and is imported through the
umbrella `std/mula.ag` (or directly, module by module). It adds no new
primitive type — everything is built on `श्रेणी`, `रूपम्` and `जाति` —
but it provides the structures and algorithms of everyday work.

## 10.1. Dictionaries

`std/dictionnaire.ag` provides two open-addressing dictionaries
(×2 growth, tombstones on deletion):

- `dictionary_new<V>()` → `Dictionary<V>` with `purnanka` keys;
- `dictionary_str_new<V>()` → `DictionaryStr<V>` with `u8[:]` keys —
  keys are **copied** when stored (zero-copy on the caller's side,
  ownership on the dictionary's side).

```agni
aayaata "std/dictionnaire.ag";

karyam mukhyam() -> purnanka {
    mana d = dictionary_str_new<purnanka>();
    d.update("pomme", 10);
    d.update("poire", 20);
    d.update("pomme", 11);                       // overwriting
    mudraya("%ld %ld %ld\n", d.len(),
        d.lookup("pomme").unwrap_or(-1), d.lookup("poire").unwrap_or(-1));
    mudraya("%ld %ld\n", d.remove("pomme"), d.contains_key("pomme"));
    mana ks = d.keys();
    mudraya("%s\n", ks[0]);
    pratigaccha 0;
}
```

```text
2 11 20
1 0
poire
```

The full API (`update`, `lookup`, `remove`, `contains_key`, `len`,
`dairghyam`, `capacity`, `clear`, `keys`) is identical for both.

## 10.2. Algorithms and strings

`std/algo.ag`: `sort(a)` (in-place selection sort) and
`binary_search(a, key)`. `std/vakya.ag` (via `mula.ag`): index search
(`string_find`, −1 if absent), prefix/suffix, comparison,
`string_trim`/`replace`/`split`/`words`/`join`, Unicode casing
(`string_to_lower`/`upper`, `string_nfc`/`nfd`), non-panicking parsing
(`string_parse_int`, `string_parse_float` → `(value, success)`) and
formatting (`string_format_int`, `string_format_float`).

```agni
aayaata "std/mula.ag";

karyam mukhyam() -> purnanka {
    mana t = [5, 2, 9, 1, 7];
    sort(t);
    mudraya("%ld %ld %ld %ld %ld\n", t[0], t[1], t[2], t[3], t[4]);
    mudraya("%ld %ld\n", binary_search(t, 9), binary_search(t, 4));
    mudraya("%s %s\n", string_to_upper("agni"), string_trim("  feu  "));
    pratigaccha 0;
}
```

```text
1 2 5 7 9
4 -1
AGNI feu
```

## 10.3. JSON, CSV, regex

- **JSON** (`std/json.ag`): a `Json` enumeration recursive by handles,
  `json_parse(s) -> Option` (failure without panic, without a heap),
  `json_stringify` (the shortest faithful form; `null` for non-finite
  floats), access with `json_get`, `json_as_int/float/str/bool`.
- **CSV** (`std/csv.ag`): `csv_parse(s) -> Option` — fixed comma,
  quoted/escaped fields, CRLF; malformed input = `none`, valid empty
  input = zero rows; `csv_write(rows)`.
- **Regex** (`std/regex.ag`): patterns compiled to instructions, a
  backtracking VM — classes, groups, alternation, `{m,n}`,
  greedy/lazy quantifiers, anchors. `regex_find(pattern, text)` returns
  the start of the match or −1, `regex_is_match` a boolean; an invalid
  pattern never matches.

```agni
aayaata "std/regex.ag";

karyam mukhyam() -> purnanka {
    mudraya("%ld %ld\n",
        regex_find("[0-9]+", "abc123def"),
        regex_is_match("^a.*z$", "abz"));
    pratigaccha 0;
}
```

```text
3 1
```

A memory detail worth knowing (chapter 8), measured over 5,000 calls
in a loop with `smriti_upayogah()`:

| The `regex_find` arguments in the loop | Residue |
| :--- | ---: |
| literals, or local variables initialized from a literal | **0** |
| a parameter of the function, or a variable built by `yojaya`/concatenation | ≈ 2 MB |

The cause is the *provenance* of the arguments, not the loop itself:
`regex_find` has a conservative "leaky" summary, and the reclamation
probe rejects the loop as soon as a received argument designates
storage that does not belong to the iteration. A literal designates
nothing of the sort; a parameter or a fresh allocation does. Three
verified consequences: the loop reclaims in `mukhyam` with literals,
but no longer as soon as you isolate it in a function that receives
them as parameters; a `क्षेत्र` around the call does not help (it is
rejected for the same reason); and the temporaries then accumulate
until the host function returns — which, for its part, gives the
stack back if it is clean. The residue therefore stays bounded by the
lifetime of that function: keep search loops in a dedicated function,
and measure.
