# 8. The memory model

This is the chapter that makes Agni something other than C with
Sanskrit words. Everything in it is measurable with a single native
function: `smriti_upayogah()` returns the bytes used on the common
stack.

## 8.1. The Data Stack

Every thread owns a reserved **data stack** (1 GiB of virtual address
space, pages committed on demand, a guard page), isolated by TLS.
Allocating a `श्रेणी` or a built string is advancing the top of a
pointer (*pointer bump*); the variables themselves live on the call
stack (allocas). There is no garbage collector, no destructors, no
manual `free`: freeing is rewinding the top back to an earlier mark.

Several stacks coexist per thread:

- the **common stack** (id 0): the allocations of the called
  functions, the fields of structs, the built strings (locals,
  concatenations by value);
- an **own stack per growing local variable** (`T[>..]` / `T[>..<]`)
  and per growing field of a root struct: `योजय` there is an advance of
  the top, in O(1) with no copy, and the addresses are stable.

Capacity exhaustion panics explicitly — the guard page is only a
safety net, never the nominal mechanism.

## 8.2. `क्षेत्र`: freeing in one instruction

A `क्षेत्र` / `kshetram` block saves the top on entry and restores it
on exit, including through `त्यज`/`पुनः`/`प्रतिगच्छ` (with joining of
the tasks spawned inside and running of the `defer`s):

```agni
karyam mukhyam() -> purnanka {
    mana m0 = smriti_upayogah();
    kshetram {
        mana t: shreni[purnanka] = [10, 20, 30];
        mana s: vakyam = "bonjour" + " monde";
        mudraya("%s %ld\n", s, smriti_upayogah() - m0);   // > 0
    }
    mudraya("%ld\n", smriti_upayogah() - m0);             // 0
    pratigaccha 0;
}
```

The variables declared in the block disappear on exit, mirroring the
rollback of the stack. It is the explicit tool; the two automatic
boundaries of sections 8.3–8.4 cover most cases without writing it.

## 8.3. Static escape analysis and promotion

The compiler guarantees the absence of dangling pointers through an
interprocedural escape analysis (summaries computed to a fixed point:
a function can be *fresh* — it returns an allocation — or *leaky* —
it stores an allocation or an argument into an object of its caller).

**Promotion on return.** A function can build a `श्रेणी`, a `वाक्यम्`,
a `रूपम्`, a `जाति` or a fixed array containing allocations, then
return them: at the `प्रतिगच्छ`, the value and all its reachable
sub-allocations are **recursively copied** to the caller's stack level
before the rollback of the `क्षेत्र`. They therefore survive all the
`क्षेत्र` of the function *and* of the caller — returning is the legal
way to take an allocation out of a scope:

```agni
karyam rachaya() -> shreni[purnanka] {
    kshetram {
        mana t: shreni[purnanka] = [1, 2, 3];
        t.yojaya(4);
        pratigaccha t;            // promoted: copied at the caller's level
    }
}

karyam mukhyam() -> purnanka {
    mana t = rachaya();
    mudraya("%ld %ld\n", t.dairghyam(), t[3]);
    pratigaccha 0;
}
```

```text
4 4
```

**Sideways escapes: rejected.** Assigning a fresh allocation to a
variable declared outside the `क्षेत्र`, pushing it into an external
array from the block, or storing it in an argument that survives the
block, is a compile-time error that names the destination and the
declaration of the root: since freshness is interprocedural, calling a
"fresh" function counts as an allocation at the current level, while a
"borrowing" function (one that passes its parameter through) remains
free to use.

## 8.4. Automatic reclamation per iteration and at return

Two additional boundaries make the stack give back without your
writing a `क्षेत्र` — provided the compiler can prove it:

- **End of every loop turn** (and on `पुनः`, and at exit): the mark is
  taken before the first condition (`यावत्`) or after the iterable
  (`प्रति`). A loop that allocates per turn and stores nothing outside
  the turn leaves no residue anymore — 20,000 turns of `vakya_sankhya`
  drop from 479,998 bytes to **0**; 5,000 calls to `regex_find` with
  literal arguments, from 2.36 MB to **0**;
- **Return of a clean function** that does not return a Data Stack
  value: the stack is given back at the entry top — an isolated call
  leaves no residue, even outside a loop.

The proof is a **probe**: the compiler replays the check of the body
one scope level higher, as if it were inside a virtual `क्षेत्र`. Any
fresh allocation that would reach surviving storage is rejected there,
and the loop is then simply not reclaimed — with no diagnostic, with
no visible semantic change other than the memory consumed. Bodies
entirely enclosed in explicit `क्षेत्र` blocks do not need the mark:
the scope exit already takes care of it.

Not reclaimed (and therefore leaking per turn, until the next
boundary): loops that store into an outer variable, that push into an
outer container (directly or through a callee that extends the
caller), that spawn a task, or that pass to a "leaky" callee an
argument whose storage does not belong to the iteration — a parameter,
a variable built by `yojaya` or by concatenation. This is the most
surprising case, because it does not depend on what the loop does but
on the *provenance* of its arguments; section 10.3 measures it on
`regex_find`. Measure with `smriti_upayogah()` rather than assume.

The complete mechanism (the `agni_stack_reclaim` runtime, the hint
channel, the rejection conditions) is documented in
`docs/PLAN_CORR_PILE_PAR_APPEL.md`.

## 8.5. Roots and references

Every reference and every slice has a **root**: the variable that owns
the targeted storage, resolved transitively (a `T&` variable has the
root of its target; `&b.v`, `&m[i][j]`, `&idam.v` go up to the owner).
A function returning a view expresses its root in the caller's
vocabulary ("argument k", `idam`, "local"), substituted at the call
site, recursively.

The single rule: **a reference does not outlive its root**. Storing it
in a location whose scope is shorter than its root, or returning it
where its root dies before the destination, is rejected with both
positions named. There is, on the other hand, **no** Rust-style
exclusivity check: two writable `T&` on the same root are legal, a
view can coexist with the write of the field it views, and a reference
to an element of a growing local variable survives any number of
`योजय` (own stack, never a copy).

The only limit to promotion: a value containing a **local view** (a
reference or slice into local storage) cannot leave a `क्षेत्र`.
