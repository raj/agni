# 13. Modules, FFI and libraries

## 13.1. Imports and namespaces

The import is done with `आयात` / `aayaata` / `import`, path in quotes.
Imports are deduplicated, cycles detected, and names resolved **only
once** over the whole program (imports included). A relative path
resolves relative to the directory of the file containing the import;
a `std/…` path designates the standard library (`AGNI_STD_DIR`,
otherwise the `std/` of the compiler sources); an absolute path is
used as is.

```agni
aayaata "std/mula.ag";          // standard library
aayaata "outils/ganana.ag";     // relative to the current file
```

A file can declare a **namespace** at the top (`namespace image;`):
its declarations are stored there, and another file designates them
qualified (`image::Pixel`). In such a file, a bare name looks up the
current namespace then the global one; `::name` designates **the
global namespace only**.

The `गुप्त` / `gupta` prefix makes a declaration **private to its
file** — functions, structs, enums, traits, constants and external
functions are usable only from the declaring file. `प्रकट` / `prakata`
/ `pub` marks the explicit public (the default is already public). The
private fields and methods of a struct are in addition accessible from
the methods of that same struct.

```agni
// module.ag
gupta karyam cache() -> purnanka { pratigaccha 40; }
karyam pubfn() -> purnanka { pratigaccha cache() + 2; }
// importing file: an error for cache(), 42 for pubfn()
```

## 13.2. Versioned packages (`agnic fetch`)

A versioned form exists: `aayaata gfx from "verlib@v1";`. In direct
local resolution, it designates `verlib/gfx.ag` relative to the
importing file (the version is validated syntactically, ignored in
resolution). To install from a registry:

```shell
agnic fetch prog.ag              # versioned packages → .agni-packages/
agnic fetch prog.ag --update-lock
```

The local registry lives in `AGNI_PACKAGES_DIR` (default
`<dir>/packages`); resolution falls back to it when the direct path
does not exist. A remote import freezes the resolved commit of each
package in `agni.lock` (to be committed): a tag or a branch that has
moved since is rejected — `--update-lock` explicitly accepts the new
commits, and a transitive remote dependency is reported on stderr.

There is **no fallback to the current directory**: a program compiles
the same way no matter where you launch `agnic` from. And `agnic` is a
local compiler, with no sandbox: an import reads a local file (`../`
and absolute paths allowed) — do not compile a source of unknown
origin.

## 13.3. External C functions (`extern`)

A native C function is declared at the top level, **without a body**,
and called like an Agni function:

```agni
extern fn strlen(s: vakyam) -> purnanka;
extern "m" {
    fn fmod(x: dashamsha, y: dashamsha) -> dashamsha;
}

karyam mukhyam() -> purnanka {
    mudraya("%ld %f\n", strlen("abc"), fmod(7.5, 2.0));
    pratigaccha 0;
}
```

```text
3 1.500000
```

The `extern "name" { … }` block adds `-lname` to the link, in
declaration order; a bare `extern` assumes an already linked library
(libc, libm). The declared name **is** the C symbol: ASCII Latin,
declared only once, distinct from the Agni functions, the builtins and
the runtime symbols.

**Types allowed at the boundary.** The scalars (`i8`…`u64`, `f32`,
`dashamsha`, `satyam`), `shunyam` as a return, the references `T&`
(raw pointer to the designated storage), and `vakyam` **as a parameter
only** (first byte, NUL-terminated). Any aggregate by value is
rejected — the compiler does not lower an aggregate to the C ABI:
pass a `T&`. Also rejected, with their reason: `shreni` and slices
(Agni-specific layout and lifetime), `जाति` by value (Agni-specific
`{tag, zone}`), multiple returns, `नाडी`, `pratijna`, and `vakyam` as
a return (an untrackable C string lifetime).

**Raw boundary.** What C does with the received pointers is not
analyzed: the Agni rules apply to the arguments on the caller's side,
and then C is taken on trust. A body, a local `extern` or an external
method are rejected.

## 13.4. Exposing Agni to C (`export`, `--shared`)

`export karyam …` exposes an Agni function to the C ABI (scalars and
`T&` only), compiled as a shared library:

```shell
agnic compile --shared -o libmonprog.so prog.ag
```

The C symbol is the raw name (no mangling). A shared library
initializes its globals with an `llvm.global_ctors` constructor, and
an `export` function called from a host thread that has never seen the
runtime initializes that thread on demand (`agni_init` idempotent per
thread: data stack and global initializers of the thread). The globals
stay **specific to each thread**, by design — a C thread sees its
copy, `main` sees its own.
