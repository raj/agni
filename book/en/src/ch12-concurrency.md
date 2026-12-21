# 12. Structured concurrency

Agni borrows from Kotlin coroutines and CSP channels a model that is
simple to reason about: **no task outlives the scope that spawned
it**. At the exit of a `क्षेत्र`, at every `प्रतिगच्छ` (including
through `त्यज`/`पुनः`) and before the return of the host function or
task, all the tasks spawned from it are **joined**. There is therefore
never an orphan task, nor unsynchronized concurrent access to the
memory of the caller.

## 12.1. Tasks and joining

An `असमकालिक` / `asamakalika` block spawns a task on its own thread,
with its own data stacks. Without a handle, it is simply spawned and
then joined, at the latest at the end of its scope:

```agni
karyam mukhyam() -> purnanka {
    mana ca: nadi = nadi_new(2);
    mana t = asamakalika {
        preshaya(ca, 41);
        preshaya(ca, 1);
    };
    mudraya("%ld\n", svikuru(ca) + svikuru(ca));
    pratigaccha 0;
}
```

With a `प्रतिज्ञा` handle, the task returns a flat result (chapter 9)
that `प्रतीक्षस्व` / `pratikshasva` waits on — waiting twice returns
the same result:

```agni
karyam mukhyam() -> purnanka {
    mana t: pratijna = asamakalika {
        parivartya yogah = 0;
        parivartya i = 1;
        yavat (i <= 10) { yogah = yogah + i; i = i + 1; }
        pratigaccha yogah;
    };
    mudraya("%ld\n", pratikshasva(t));    // 55
    pratigaccha 0;
}
```

The `pratigaccha` of a task ends the **task**, not the enclosing
function, and its type is independent of the latter's.

## 12.2. Channels and typed queues

The `नाडी` / `nadi` channel carries `purnanka` values (or whatever
widens into them without loss): `nadi_new(n)`, `preshaya(ch, v)`
(blocking send), `svikuru(ch)` (blocking receive). For other flat
values, the `queue[T]` type (a compiler native, appendix B) carries
any flat `T` value by thread-safe byte copy: `queue_new<T>(cap)`,
blocking `queue_send`, blocking `queue_recv(q, default)` (default if
closed and empty), non-blocking `queue_try_recv(q, default) -> (value,
received)`, `queue_close`, `queue_len`, `queue_capacity`.

```agni
karyam mukhyam() -> purnanka {
    mana q = queue_new<purnanka>(4);
    queue_send(q, 42);
    mana v = queue_recv(q, -1);
    queue_close(q);
    mudraya("%ld\n", v);
    pratigaccha 0;
}
```

```text
42
```

`virama(ms)` sleeps, `samarpana()` yields to the scheduler.

## 12.3. Captures and handles

The body of a task sees every variable visible at the spawn point,
**copied by value** — scalars, handles of `श्रेणी`/`नाडी`, and
`रूपम्`/`जाति`/slices/fixed arrays copied inline into the environment
of the task. A captured variable — including `idam` — is **read-only**
in the task: assignment, field or element write, and `योजय` are
rejected there at compile time. To communicate, use a channel or the
task's result.

It is the structured join that makes this safe: if a captured value
contains a reference or a slice pointing into the parent, the parent
stays alive until the join. `त्यज`/`पुनः` are forbidden in the body of
a task, even one spawned from a loop.

The `pratijna<T>` handle lives with its host function: it can be
stored in a field of a `रूपम्`, a payload of a `जाति` or an element of
a **local** fixed array — never as a parameter, in a return, in a
global, nor as an element of a `श्रेणी`. It is not reassignable and
cannot be captured by another task. `T` must be flat (chapter 9):
never a reference, slice, `श्रेणी` nor a nested task in the result.
