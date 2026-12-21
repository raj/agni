# 1. Introduction

Agni is a small compiled language designed as a laboratory: a place to
test, with no garbage collector and no runtime subtleties, an
alternative memory model built on **data stacks** (*Data Stacks*)
managed statically by the compiler.

An Agni program looks like C or Rust without their usual pitfalls:

```agni
karyam fib(n: purnanka) -> purnanka {
    yadi (n < 2) { pratigaccha n; }
    pratigaccha fib(n - 1) + fib(n - 2);
}

karyam mukhyam() -> purnanka {
    mudraya("fib(%ld) = %ld\n", 10, fib(10));
    pratigaccha 0;
}
```

```text
fib(10) = 55
```

Three ideas structure the whole language — the rest of the book is
merely their unfolding:

1. **Memory is a stack, not a heap.** Allocating is advancing a
   pointer; freeing is rewinding it — one instruction, with no reference
   counting and no GC pauses. The compiler statically proves that no
   pointer outlives its stack (chapter 8).
2. **Growing variables get their own stack.** Pushing onto a local
   array is an `O(1)` with no copying, and the address of the elements
   is stable — references to elements remain valid after any number of
   `योजय` (chapter 4).
3. **Concurrency is structured.** A task never outlives the scope that
   spawned it; it is joined automatically. No haphazard shared mutable
   variables: you communicate over channels (chapter 12).

To which is added a peculiarity visible from the very first line: Agni
is written in **two scripts**. Keywords, types and native functions
exist in authentic Devanāgarī (`कार्यम् मुख्यम्()`) as well as in Latin
transliteration (`karyam mukhyam()`), and the two mix freely, even
within a single expression.

## 1.1. What Agni is not

Agni is not a general-purpose production language, and it does not
claim to replace Rust, C or Go on their home ground. It is a research
and learning language, small and complete: a compiler shipped as a
single binary, a standard library delivered with the sources, and a
memory model you can hold entirely in your head. Even if you are
looking for a language for your systems, read the book anyway: chapter
8 explains a memory discipline that transfers elsewhere.

## 1.2. The Goose model in one page

The Goose model, of which Agni is the implementation, comes down to
three rules:

- **Every thread owns data stacks** reserved with `mmap` (1 GiB of
  virtual address space, pages committed on demand, a guard page): a
  common stack, plus one own stack per growing variable (`T[>..]`) and
  per growing field of a root struct.
- **The compiler assigns every allocation to a stack and proves the
  lifetimes.** No garbage collector, no destructors, no manual `free`:
  exiting a `क्षेत्र` (a memory *scope*) or a loop iteration brings the
  top of the stack back down, and that is all.
- **References are transparent but rooted.** `r + 1` with `r: T&` reads
  the designated storage, `r.x = 5` writes into it — but a reference
  cannot outlive the variable that owns its storage, and the compiler
  rejects it at compile time.

Chapter 8 walks through all of this with measurable examples, including
automatic reclamation per iteration and at function return.
