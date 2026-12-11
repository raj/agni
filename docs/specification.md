# Agni — formal specification

Normative summary of the Agni language as implemented by `agnic` (v0.2.0),
to check the implementation against. Sources: `docs/reference.html`
(examples and prose), `src/lexer.rs`, `src/parser.rs`, `src/ast.rs`,
`src/ty.rs` (sizes/layout), `src/typechecker.rs` (roots, stores, narrowing),
`runtime/runtime.c` (Data Stack). Where this document and the code disagree,
the code wins — known drifts are called out in §8.

Keywords are bilingual: each keyword is one token whether written in
Devanāgarī (`कार्यम्`) or Latin transliteration (`karyam`), and the two may be
mixed freely in one file. This grammar writes the Latin form. The full
Devanāgarī/Latin/alias list is Annex A of `docs/reference.html`
(`src/token.rs`, `src/lexer.rs`). A few Latin words are *contextual*
identifiers, not reserved keywords: `extern`, `bahyam`, `fn`, `from`,
`const`, `fields`, `variants`, `as`, `as!` (recognised only where the
grammar expects them); `बाह्यम्` (extern) is reserved.

Conventions: EBNF in `(* … *)`-free ISO style — `a | b`, `[ a ]` optional,
`{ a }` repetition, `"lit"` terminal, `;` means the statement terminator
token, which is spelled `;`, `।` (U+0964) or `॥` (U+0965) interchangeably.

## 1. Lexical level

- A source file is UTF-8 text (`.ag`). Identifiers and string literals are
  NFC-normalised at lexing; diagnostics keep the original text.
- Comments: `//` to end of line; `/* … */` block, non-nesting. An unclosed
  `/*` is an error positioned at its opening.
- Identifier: `[A-Za-z_][A-Za-z0-9_]*` (Latin) or a run of Devanāgarī
  characters; the families mix. The lone `_` is the wildcard token, never an
  identifier (`_x`, `a_b` are identifiers). Dandas are never part of an
  identifier: `क॥` lexes as `क` then terminator.
- Integer literals: decimal digits 0–9 or ०–१…९ (U+0966–U+096F), mixed
  freely; hex `0x`/`0X` with ASCII digits only; `_` separators only between
  two digits (`1__0`, `1_`, `0x_1` are errors). Range `0 … 2^64−1`;
  `> i64::MAX` is a `u64` constant, and `9223372036854775808` alone is `u64`
  but `-9223372036854775808` folds to `i64::MIN`. A character literal
  (`'A'`, `'\n'`, `'\x1B'`) is an integer: the byte value, one ASCII char or
  one escape.
- Float literals: decimal point and/or exponent, either digit set
  (`3.14159`, `१e३`, `2.5e-3`). An exponent without digits (`1e+`) is an
  error; `3.` is not a float (the dot is a separate token).
- String literals: `"…"`, UTF-8. Escapes: `\n \t \r \\ \" \' \0` and `\xNN`
  (exactly two hex digits). Any other escape is an error at the backslash.
- Every statement terminator (`;`, `।`, `॥`) is the same token. A statement
  ending in `}` needs no terminator; one stray terminator after `}` is
  tolerated (§3).

## 2. Grammar (EBNF)

```ebnf
Program        = [ NamespaceDecl ] { TopDecl } ;
NamespaceDecl  = "namespace" Ident ";" ;
TopDecl        = ImportDecl | [ Visibility ] Decl | ";" ;
Visibility     = "gupta" | "prakata" ;                     (* private | public *)

ImportDecl     = "aayaata" StringLit ";"
               | "aayaata" Ident "from" StringLit ";" ;    (* versioned form *)

Decl           = StructDecl | EnumDecl | TraitDecl | ImplDecl
               | FuncDecl | ExternDecl | ConstDecl
               | TypeAliasDecl | GlobalDecl ;

StructDecl     = "rupam" Ident [ TypeParams ] "{"
                   { [ Visibility ] Ident ":" Type [ "=" Expr ]
                     [ "," | ";" ] }
                 "}" [ ";" ] ;
EnumDecl       = "jati" Ident [ TypeParams ] "{"
                   [ Ident [ "(" Type ")" ]
                     { "," Ident [ "(" Type ")" ] } ]
                 "}" [ ";" ] ;
TraitDecl      = "dharma" Ident "{"
                   { "karyam" Ident "(" TypedParams ")" [ RetSep ] ";" }
                 "}" [ ";" ] ;
ImplDecl       = "sadhayati" Ident [ TypeParams ] [ Ident ]
                 "{" { FuncDecl } "}" [ ";" ]
               | Ident [ TypeParams ] "sadhayati" [ Ident ]
                 "{" { FuncDecl } "}" [ ";" ] ;
FuncDecl       = [ Visibility ] "karyam" FnName [ TypeParams ]
                 "(" Params ")" [ RetSep ] Block ;
FnName         = Ident | "mukhyam" ;                (* mukhyam = main *)
ExternDecl     = "extern" ExternFn | "extern" StringLit "{"
                   { ExternFn } "}" [ ";" ] ;
ExternFn       = ( "fn" | "karyam" ) Ident "(" TypedParams ")" [ RetSep ] ";" ;
ConstDecl      = "nityam" Ident [ ":" Type ] "=" Expr ";" ;
TypeAliasDecl  = "prakara" Ident "=" Type ";" ;
GlobalDecl     = "global" ( "mana" | "parivartya" ) Ident
                 [ ":" Type ] "=" Expr ";" ;

TypeParams     = "<" Ident { "," Ident } ">" ;      (* non-empty *)
TypedParams    = Param { "," Param } ;              (* every param typed *)
Params         = Param { "," Param } ;
Param          = Ident [ ":" Type ] ;   (* untyped only in FuncDecl/lambda *)
RetSep         = "->" | ":" ;
RetType        = Type { "," Type } ;    (* multiple return, see §6 *)

Block          = "{" { Statement } "}" ;
```

Types:

```ebnf
Type           = [ "const" ] PrimaryType { Suffix } ;
PrimaryType    = ScalarName | "shreni" [ "[" Type "]" ] | "[" Type "]"
               | "nadi" [ "<" Type ">" ]
               | "pratijna" [ "<" Type ">" ]
               | "vidhi" "[" [ Type { "," Type } ] "]" "->" Type
               | [ "::" ] QName [ TypeArgs ] ;     (* custom / type param *)
QName          = Ident [ "::" Ident ] ;
TypeArgs       = "<" Type { "," Type } ">" ;
ScalarName     = "purnanka" | "i64" | "int" | "ankah"        (* i64 *)
               | "dashamsha" | "f64" | "float" | "double"   (* f64 *)
               | "i8" | "i16" | "i32" | "u8" | "u16" | "u32" | "u64"
               | "f32" | "varint"
               | "satyam" | "bool" | "boolean"              (* bool *)
               | "vakyam" | "string" | "str"   (* alias of shreni[u8] *)
               | "shunyam" | "void" ;                       (* return only *)
Suffix         = "&" [ "?" ] | "?"                  (* T&, const T&?, T? *)
               | "[" ":" "]"                       (* slice T[:] *)
               | "[" ">" ".." "]"                  (* = shreni[T] *)
               | "[" ">" ".." "<" "]"              (* grow-shrink *)
               | "[" ".." "]"                      (* runtime capacity *)
               | "[" ".." IntLit "]"               (* static capacity k *)
               | "[" "]"                           (* frozen *)
               | "[" "varint" "]"                  (* LEB128 length *)
               | "[" IntLit "]" ;                  (* fixed, exactly k *)
```

Suffixes compose left-to-right (`i32[2][3]`, `const T&`). `const` is only
meaningful on a reference suffix. Bare `shreni`/`नाडी`-without-args read as
`shreni[i64]`; bare `pratijna` reads as `pratijna[i64]`; bare `nadi` is the
integer channel (§7). A bare type parameter name is an `Ident` here;
primitives are not generic (`i64<T>` is an error).

Statements:

```ebnf
Statement      = VarDecl | TupleDecl | AssignStmt | CompoundStmt
               | "kshetram" Block [ ";" ]                    (* memory scope *)
               | "yadi" IfRest | "const" "yadi" IfRest       (* expr-stmt *)
               | MatchExpr [ ";" ]
               | Block [ ";" ]                               (* bare block *)
               | WhileStmt | ForStmt | ConstForStmt
               | GuardStmt | DeferStmt | AsyncStmt
               | ChanSendStmt | ReturnStmt
               | "tyaj" ";" | "punah" ";"                    (* break/continue *)
               | AssertStmt | ExprStmt ;

VarDecl        = ( "mana" | "parivartya" ) Ident [ ":" Type ] "=" Expr ";"
               | ( "mana" | "parivartya" ) Ident ":" "pratijna" [ "<" Type ">" ]
                 "=" AsyncBlock ";" ;                        (* task handle *)
TupleDecl      = ( "mana" | "parivartya" )
                 Binding { "," Binding } "=" Expr ";" ;      (* no annotation *)
Binding        = Ident | "_" ;
AssignStmt     = Place ( "=" Expr | ".=" Expr ) ";" ;        (* .= : refs only *)
CompoundStmt   = Place ( "+="|"-="|"*="|"/="|"%="|"&="|"|="|"^="
                       | "<<="|">>=" ) Expr ";"
               | Place ( "++" | "--" ) ";" ;
Place          = Ident | Expr "." Ident | Expr "[" Expr "]" ;
                 (* in practice: variable, field chain, index chain *)

IfRest         = "(" Expr ")" [ "tarhi" ] Block
                 [ "anyatha" ( Block | IfExpr ) ] ;
                 (* parentheses around the condition optional *)
WhileStmt      = "yavat" "(" Expr ")" Block [ ";" ] ;
ForStmt        = "prati" Ident "anu" Expr Block [ ";" ] ;
ConstForStmt   = "const" "prati" Ident "anu"
                 ( "fields" | "variants" ) "(" Type ")" Block [ ";" ] ;
GuardStmt      = "guard" "(" Expr ")" ( "else" | "anyatha" ) Block [ ";" ] ;
DeferStmt      = "defer" Block [ ";" ] ;
AsyncStmt      = "asamakalika" Block [ ";" ] ;                (* no handle *)
ChanSendStmt   = "preshaya" "(" Expr "," Expr ")" ";" ;
ReturnStmt     = "pratigaccha" [ Expr { "," Expr } ] ";" ;
AssertStmt     = "nishchayam" "(" Expr ")" ";" ;
ExprStmt       = Expr ";" ;
```

The last statement of a block used as an *expression* may omit `;` and then
is the block's value. `IfRest`/`MatchExpr`/bare `Block` as statements also
may omit the terminator.

Expressions, loosest binding first. Binary precedence (Rust order), all
left-associative except comparisons, which are non-associative
(`a < b < c` is a syntax error):

| Level | Operators |
|---|---|
| range (top level only, §6) | `..` `..=` |
| 1 | `\|\|` |
| 2 | `&&` |
| 3 | `==` `!=` `<` `<=` `>` `>=` `.==` `.!=` (non-assoc.) |
| 4 | `\|` |
| 5 | `^` |
| 6 | `&` |
| 7 | `<<` `>>` |
| 8 | `+` `-` |
| 9 | `*` `/` `%` |
| cast | `as Type` / `as! Type` (chainable, below unary) |
| unary prefix | `-` `~` `!` `&place` |
| postfix | `.field`, `.method[<…>](args)`, `(args)`, `[index-or-range]` |

```ebnf
Expr           = BinaryExpr [ RangeTail ] ;
RangeTail      = ( ".." | "..=" ) [ BinaryExpr ] ;
BinaryExpr     = CastExpr { BinOp CastExpr } ;      (* per table above *)
CastExpr       = UnaryExpr { ( "as" | "as!" ) Type } ;
UnaryExpr      = ( "-" | "~" | "!" ) UnaryExpr | "&" UnaryExpr | PostfixExpr ;
PostfixExpr    = PrimaryExpr { "." Ident [ TypeArgs ] [ "(" Args ")" ]
                             | "(" Args ")" | "[" IndexOrRange "]" } ;
PrimaryExpr    = Literal | Ident | "::" Ident | "idam" | "null"
               | "(" Expr ")" | Lambda
               | "[" [ Expr { "," Expr } ] "]"          (* [] list *)
               | "[" Expr ";" Expr "]"                  (* [val; count] *)
               | QName [ TypeArgs ] "::" Ident [ "(" Expr ")" ]
               | QName [ TypeArgs ] "{" FieldInits "}"  (* struct init *)
               | QName [ TypeArgs ] "(" Args ")"        (* call *)
               | "mudraya" "(" Args ")"                 (* format-checked *)
               | BuiltinCall
               | "matra" "(" Type ")" | "visthapanam" "(" Type "," Ident ")"
               | "pratikshasva" "(" Expr ")" | "svikuru" "(" Expr ")"
               | IfExpr | MatchExpr | BlockExpr | "const" "yadi" IfRest ;
IfExpr         = "yadi" "(" Expr ")" [ "tarhi" ] Block
                 [ "anyatha" ( Block | IfExpr ) ] ;
Lambda         = "(" Params ")" "=>" Expr ;
MatchExpr      = "pariksha" [ "(" Expr ")" ] Expr "{" { Arm [ "," ] } "}" ;
Arm            = Pattern "=>" ( BlockExpr | Expr ) ;
Pattern        = PatternAtom { "|" PatternAtom } ;
PatternAtom    = "_" | "anyatha"
               | [ "-" ] IntLit [ ( ".." | "..=" ) [ "-" ] IntLit ]
               | [ "const" ] "&" PatternAtom
               | QName [ TypeArgs ] "::" Ident [ "(" ( Ident | "_" ) ")" ]
               | Ident [ "(" ( Ident | "_" ) ")" ]       (* bare variant/binding *)
               | StructName [ TypeArgs ] "{" FieldPatterns "}" ;
FieldPatterns  = Ident ":" Pattern { "," Ident ":" Pattern } ;
Literal        = IntLit | FloatLit | StringLit | CharLit
               | "satyam" | "mithya" ;                  (* true | false *)
```

Parser lookahead (the grammar is not pure LL(1)): `<…>` after a name is a
type-argument list only if followed by `(`, `::` or a struct-init `{`
(else it is `<`); `Name { … }` is a struct init only if the brace content
looks like `ident:`/`}` (else a block); `(params) =>` is a lambda with full
backtracking; `a::b(x)` is ambiguous between a namespaced call and an enum
variant construction and is resolved after name resolution (a variant
payload takes exactly one argument). `samarpana` may be written with or
without `()`.

## 3. Size classes and layout

`sizeof(T)` (`matra(T)`) and `offsetof(T, f)` (`visthapanam`) are compile-time
constants of type `i64`, computed from this table (`src/ty.rs`):

| Type | Size (bytes) | Align | Notes |
|---|---|---|---|
| `i8`/`u8`/`satyam` (bool) | 1 | 1 | |
| `i16`/`u16` | 2 | 2 | |
| `i32`/`u32`/`f32` | 4 | 4 | |
| `i64`/`u64`/`f64`/`varint` (in register/field) | 8 | 8 | `varint` value is u64; LEB128 is only its array encoding |
| handle: `T&`, `T?`, `vidhi[…]`, `nadi`, `pratijna[T]`, `nadi[T]`, `shreni[T]`, `T[>..<]`, `T[]`, `T[..]`, `u8[varint]` | 8 | 8 | one pointer; storage is on the Data Stack (§4) |
| slice `T[:]` | 16 | 8 | `{ T*, i64 len }` view, owns nothing |
| fixed array `T[k]` | `k·sizeof(T)` | `alignof(T)` | inline, no header |
| bounded array `T[..k]` | `align_up(8, a) + k·sizeof(T)`, rounded up to `max(8,a)` | `max(8, a)` | `a = alignof(T)`; leading `i64` current length |
| struct `rupam` | fields in declaration order, each at `align_up(offset, alignof(field))`, total rounded up to max field align | max field align | natural (LLVM) layout, no packing/reordering |
| enum `jati` | `round_up(8 + zone, 8)` | 8 | `zone` = size of the largest payload type (first wins ties; 0-byte payloads ignored); `{ i64 tag }` = 8 when no positive payload |

No layout (error): `shunyam`, a multiple-return tuple, and any type
parameter / generic application before monomorphisation. A struct/enum
that contains itself *by value* (directly or transitively) has no finite
size and is rejected; a by-value inline type over 64 MiB
(`MAX_INLINE_TYPE_BYTES`) is also rejected. Pointer-sized handles are the
only way to hold recursive or large structures (via `shreni` + index).

Numeric rules that interact with layout: arithmetic is at the width of the
operands (`u8 + u8` wraps mod 256); a literal adopts the other operand's
type if it fits; the only implicit widenings are int→wider int of the same
sign, unsigned→strictly wider signed, `f32→f64`, any int→float. Everything
else needs `as` (checked in `--debug`/`-O0`, abort on value change) or
`as!` (truncate/saturate, never checked). Float→int saturates, NaN→0.
Shift counts mask to the left operand's width; `>>` is arithmetic on
signed types. Integer `/`/`%` by zero (and `i64::MIN / -1`) always panic,
in every optimisation mode; signed overflow panics only in debug mode,
otherwise wraps.

## 4. Data Stack memory model

Per thread (the main thread and each `asamakalika` task thread), the
runtime keeps TLS Data Stacks (`runtime/runtime.c`):

- Stack 0, the *common stack*: string literals (static `const u8[:]`
  views), concatenations, conversions, promotions at return, temporaries,
  and the storage of arrays held in struct fields.
- One *own stack* per growable local `shreni[T]`/`T[>..<]` variable
  (ids ≥ 1): `yojaya`/push is a pure pointer bump, O(1), never recopies,
  element addresses are stable for the variable's lifetime. Push on a
  parameter, reference, element, slice or temporary is rejected; push on a
  struct *field* array lives on the common stack and may recopy (§5).

Each stack reserves 1 GiB of virtual address space (`mmap`, pages on
demand) plus a `PROT_NONE` guard page; overflow panics explicitly
(exit 1). Allocation is bump-only: no GC, no destructors, no free. A
`kshetram { … }` block saves the common-stack top (and the task count) on
entry and restores it on *every* exit — normal, `tyaj`, `punah`,
`pratigaccha` — freeing everything allocated inside in one store. At most
1024 scope marks may be live per stack. `defer` bodies run LIFO at any
exit of their lexical scope (including abrupt exits), reading variables at
their exit-time values; `pratigaccha`/`tyaj`/`punah` are forbidden directly
inside a `defer` body. `smriti_upayogah()` reports the common stack's
used bytes.

Array storage (all handle types point at a header on some Data Stack;
element size is `sizeof(T)`, inline):

| Family | Storage |
|---|---|
| `shreni[T]`, `T[>..<]`, `T[]` | `[i64 len][elems…]`, exactly `len` elements for `T[]`; capacity == length for the growing families (growth is by bump on own stacks, by recopy on the common stack) |
| `T[..]` (runtime capacity) | `[i64 len][i64 cap][cap elems]`, allocated exactly at construction; length varies in place, address stable |
| `u8[varint]` | 10-byte reserved header holding the LEB128 length, then the bytes; length frozen at construction |
| `vakyam` (= `shreni[u8]`) | as `shreni[u8]`; literals are static views, `+` concatenates into a fresh allocation, `==`/`!=` compare bytes |

Declaring or reassigning a growing-array variable from another
growing-array place is refused (implicit O(n) copy); `copy(x)` is the
explicit deep copy. Ordinary `=` on structs/enums copies fields inline —
but a struct field of handle type copies the *handle*, so the two structs
share the array until `copy` detaches it.

## 5. Roots, stores, writability, lifetimes

### 5.1 Lifetime levels and the store rule

Seen from one function, storage lives at a *level*: `0` = caller-owned
(parameters, `idam`, the caller's Data Stack region), `1` = this function's
body outside any `kshetram` (allocations here live in the caller's current
region — no rollback at return), `k+1` = inside `k` nested `kshetram`
blocks (freed at that block's exit). Each value carrying Data Stack
storage has a provenance `Prov { hi, top, all, dies }`: `hi` = deepest
level reachable from the value, `top`/`all` = shallowest level of the
directly/indirectly pointed-to object, `dies` = the value reaches storage
that dies at this function's return (a local alloca or an own stack).

**Store rule** (`store_check` in `src/typechecker.rs`): storing a value
with provenance `v` into a place of level `c` requires `v.hi ≤ c`, with
two exceptions at `c = 0`: `v.hi == 1` (fresh function-level allocation)
and `v.all == 0` (a received argument) are allowed but mark the function
*leaky* (`leak_fresh`/`leak_args` in its summary); call sites of a leaky
callee are then checked against the arguments' levels. `v.dies` into a
level-0 place is always rejected. Inside a task the rule is stricter: any
`hi > 0`, or `all == 0` into a captured (level-0) object, is rejected.

Freshness is interprocedural, computed by fixed point: a call to a
function whose summary has `fresh` counts as a fresh allocation at the
caller's current level; a "borrowing" function (returns its parameter)
does not. Diagnostics name both the value's span/root declaration and the
destination.

**Promotion at return**: returning a value built inside a `kshetram`
(struct, enum, array, string — including nested allocations) is legal:
the value and its reachable sub-allocations are deep-copied to the
caller's level before scopes roll back, recursively. What may *not*
escape is a view: a returned value containing a `T&`/`T[:]` to local
storage, or any lateral store of a fresh allocation into an outer
variable/field/element, or a push into an outer array from inside the
`kshetram`, is a compile error. Scalars, string literals and non-fresh
call results are never affected.

### 5.2 Roots (references and slices)

Every `T&`, `T?` and `T[:]` has a *root*: the variable (or `idam`) that
owns the pointed-to storage. Extraction is transitive: `&b.v`, `&m[i][j]`
root at `b`/`m`; through a reference variable the root is the target's
root (`r .= &z` changes `r`'s root); `&idam.v` roots at `idam`. A view may
only be stored/returned into a place whose lifetime is ≥ the root's level,
and never returned if the root dies at the function's return — a view to
a local returned by value is an error naming both spans. Two branches
with different roots join to "unknown root" and fall back to provenance.

Functions declare their returned views' roots in caller vocabulary
(`RetRoot`: argument `k`, `idam`, or `locale`); the call site substitutes
the actual argument roots (recursively). Hence `g(&b) -> T&` stored over
`b` is legal, but the same call inside a `kshetram` that declares `b` and
returns the view out of the function is not. There is no exclusivity:
two mutable `T&` to one root coexist legally; only lifetime is checked.

Views are frozen snapshots: a slice/`&a[i]` created before a field-array
recopy (push on the common stack) or a shrinkage (`pop`/`clear`/`resize`)
would dangle, so push/shrink on a container with a live view created
earlier in the same function is rejected (intra-procedurally, and across
calls via `push_fields`/`shrink_fields` summaries). A view created *after*
the operation is fine. References to elements of an own-stack local
survive any number of pushes on that local.

### 5.3 Writability

- `mana` bindings are immutable, `parivartya` bindings reassignable;
  parameters are reassignable. Loop variables, pattern bindings and
  `pratijna` handles are immutable. Immutability is *shallow*: fields and
  elements of a `mana` struct/array remain writable. Shadowing is allowed.
- `&place` yields `T&`, or `const T&` when `place` is an immutable scalar
  variable or is reached through a `const T&` (constness propagates along
  field/index chains). Writing through a `const T&` — assignment, compound
  assignment, field/element write, method calls other than length/capacity
  reads — is rejected. `const T&` accepts `T&` and `const T&`; `T&` accepts
  only `T&`. Reassigning the reference itself needs `r .= &other;` (plain
  `r = v` writes *through*). `.==`/`.!=` compare identity (same storage),
  not values. References to temporaries, and `&&x`, are rejected.
- Task captures: everything visible at launch is copied by value into the
  task and is read-only there — assignment, field/element writes, compound
  assignment, push/shrink, `memcpy`/`memset` on a captured root are all
  rejected. Communicate via `nadi`/typed queues or the task result.
  `pratijna[T]` exists only as a local handle variable: not a parameter,
  return type, field, element or variant payload; not reassignable; not
  capturable by another task.
- Globals (`global mana|parivartya`) are per-thread: initialised once per
  thread at first use; a `mana` global's binding is immutable, fields and
  elements are not. Locals shadow globals.

## 6. Flow narrowing

The only flow-sensitive refinement is *non-nullness of optional
references* (`T?`, representation: the pointer, `0` = `null`). State: a
per-variable `nonnull` flag plus a set of proven pure field places
(`b.r` — field-access chains from a variable/`idam` root, no indices).

Proofs arise from:

- initialisation or `.= ` with a definitely-non-null value (`&place`, a
  proven variable/place, a call returning non-optional `T&`);
- tests `x == null` / `x != null` (also `.==`/`.!=`, either operand order):
  the `!=` then-branch, the `==` else-branch, and a `yavat` body guarded by
  `!= null` are proven; the opposite branch is proven *null* (unusable);
- abrupt exit: after `yadi (r == null) { pratigaccha …; }` (or
  `break`/`continue`) the fall-through path is proven, as is the path after
  `guard (r != null) else { …abrupt…; }` and after `nishchayam(r != null);` /
  `assert(r != null);`;
- copying a proven place (`mana q = b.r;` inherits the proof).

Use requires proof: dereferencing a `T?` transparently (field, index,
method, arithmetic operand, write-through) is allowed only for a proven
variable or proven pure place; a proven `T?` also accepts where a `T&` is
expected. Unproven `T?` values may be compared with `null`, stored,
passed, returned and `.=`-reassigned as `T?`.

Invalidation: complete assignment to the root variable, `.=` on the root,
or any method call on the root drops all proofs rooted there (and the
place's own reassignment drops its proof). Joins (after `yadi`, loop
heads/bodies) take the *conjunction*: a proof held on only one branch does
not survive the join.

Not narrowed (wave-1 limits): places containing an index (`a[i].r`),
temporaries and call results, and anything inside `pariksha` arms. There
is no enum-variant, range or numeric narrowing — `pariksha` exhaustiveness
is checked separately (on `jati`: all variants or a final `_`; on scalars:
a final `_` is mandatory) but does not refine variable types afterwards.
`const yadi`/`const prati` are compile-time branch/loop elimination, not
narrowing: only the taken branch is typed and generated.

## 7. Static well-formedness (beyond the grammar)

- A function returning a value returns on all paths; a multi-return
  function (`-> T1, T2`) returns exactly that many scalar/`rupam`/`jati`
  values — the only place a tuple aggregate may appear is
  `pratigaccha a, b;` into a `TupleDecl`. Entry point: `karyam mukhyam()`
  (also `main()`), returning `i64`.
- `tyaj`/`punah` only inside `yavat`/`prati` bodies (parser-enforced;
  `pariksha` arms and task bodies reset the loop depth, so break/continue
  there is a parse error). A `guard` else-block must end in an abrupt exit.
- `yadi` without `anyatha`, and blocks ending in `pratigaccha`/`tyaj`/
  `punah`, have no value; using them where a value is expected is an error.
  Value-producing branches must agree in type.
- Ranges are not first-class: valid only as a `prati` iterable, a slice
  index, or a pattern. `prati` over integers iterates `0..n`/`0..=n`
  (bare `n` = `0..n`); over a collection it copies each element into the
  immutable loop variable.
- Generics (`<T>` on functions, methods, `rupam`, `jati`, impl blocks;
  untyped parameters are implicit type parameters) are monomorphised
  statically; type arguments are inferred from arguments then expected
  type; infinitely-growing specialisations are rejected. `main` and type
  aliases cannot be generic.
- `mudraya(fmt, …)`: `fmt` must be a string literal and is checked at
  compile time — `%d%i%u%x%X%o%c` (optional length modifiers) take
  int/bool, `%f%e%g…` take floats, `%s` takes the `u8` family, `%%` none;
  `*`, `%n`, `%p` forbidden; exact argument count. `format(...)` checks
  identically and returns a `vakyam`; `print(...)` infers specs from types.
- Extern (FFI) declarations are top-level only, ASCII C symbols, no body;
  wave-1 boundary types: scalars, `shunyam` return, `T&` to scalar/`rupam`,
  and `vakyam` as parameter only (NUL-terminated view). Everything else is
  rejected with its reason.
- Imports are deduplicated; cycles are errors. Relative paths resolve from
  the importing file; `std/…` resolves under `$AGNI_STD_DIR` or the
  repository `std/`; versioned imports (`aayaata nom from "src@v1";`)
  resolve `src`-relative with `agnic fetch` support. Names are resolved
  once, on the whole program; `ns::name` qualifies, leading `::name` means
  the global namespace.
- User functions may not shadow any builtin name or alias
  (`mudraya`, `sanchika_patha`, …; §B of the reference).

## 8. Implemented vs. documented subset

This document describes the implemented surface (compiler v0.2.0). Points
where prose/reference material lags the code, and therefore where this
specification follows the code:

- **Data Stack size**: `docs/reference.html` §12 says 64 MiB per thread.
  The runtime reserves 1 GiB of *virtual* space per stack (common + one
  per growable local), pages committed on demand, plus a guard page
  (`runtime/runtime.c:29`). The 64 MiB figure is stale.
- **Tasks/channels**: Annex C of the reference still says tasks return only
  `i64` and channels carry only `i64`. Implemented: `pratijna[T]` returns
  arbitrary `T` via `pratikshasva`, and typed queues `nadi[T]`
  (`queue_new`/`queue_send`/`queue_recv`/…) carry any flat `T` by value.
  The bare `nadi` channel remains `i64`-only.
- **Arrays**: the reference's §6 defines `shreni`/`T[k]`/`T[..k]`/`T[..]`/
  `T[]`/`u8[varint]`; all are implemented as in §3–§4, including
  grow-shrink `T[>..<]` (`pop`/`clear`/`resize`, refused on plain
  `shreni[T]`).
- **Flow narrowing scope**: §6 is the *entire* narrowing implemented today
  (optional-reference nullness on variables and pure field places).
  Index places, temporaries, match arms, and any enum/numeric refinement
  are unimplemented — programs needing them are rejected, not mistyped.
- **Promotion limits**: return-promotion (§5.1) does not apply to views,
  to task results (flat values only), or through `extern` boundaries.
- **Guard analysis limits**: the live-view guards (§5.2) are
  intra-procedural plus summaries; a view held by a caller across a call
  that pushes via an alias the summaries cannot see is a documented blind
  spot (creating the view after the call is the safe idiom).

Everything else in §§1–7 is implemented and exercised by `tests/` and
`examples/`; `agnic check` enforces §§5–7 statically, before any binary is
produced.
