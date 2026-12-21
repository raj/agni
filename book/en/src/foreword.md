# Preface

Welcome to Agni (अग्नि) — "fire" in Sanskrit.

Agni is a compiled language, bilingual Devanāgarī/Latin, inspired by two
sources that would seem to have nothing to do with each other: Pāṇini's
formal grammar of Sanskrit, and the Goose memory model — compiler-managed
data stacks, transparent references, and structured concurrency with no
surprises. The compiler, `agnic`, is written in Rust and produces LLVM IR
assembled into a native binary.

This book is the long, unhurried path to learning the language. It
assumes you can already program — in any imperative language — and it
explains what Agni does *differently* and *why*: variables immutable by
default, arrays whose address never moves when you push, memory
reclaimed by handing back the top of a stack rather than by a garbage
collector, and tasks that never outlive the scope that spawned them.

Each chapter closes with complete programs you can compile and run. The
examples use the Latin transliteration (`karyam`, `mana`, `yavat`);
every keyword also exists in Devanāgarī (`कार्यम्`, `मान`, `यावत्`), and
both scripts mix freely within the same file. Appendix C explains how
to type Devanāgarī with a Latin keyboard.

This book does not replace the [reference documentation](https://github.com/raj/agni/blob/master/docs/reference.html)
— it remains the exhaustive, fine-grained description of the language.
The book explains; the reference describes. The [step-by-step tutorial](https://github.com/raj/agni/blob/master/docs/tutoriel.md)
is a shorter path for your first steps.

Happy learning — and happy fire. 🔥

The same fire in other tongues: this book is also available in
[French](https://github.com/raj/agni/tree/master/book) and
[Hindi](https://github.com/raj/agni/tree/master/book/hi).
