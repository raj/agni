# Agni playground

A tiny, dependency-free online playground: a textarea in the browser, an
`agnic check` + `agnic run` behind it. No build step, no third-party packages
(Python 3 standard library only).

## Run locally

```bash
# build the compiler once (from the repository root)
cargo build            # produces target/debug/agnic

# start the playground (from the repository root)
python3 playground/server.py
# open http://127.0.0.1:8000/
```

`llc` and `gcc` must be on `PATH` (the same toolchain `agnic` needs);
`agnic toolchain` checks for them. If your `agnic` lives elsewhere, point
`AGNIC` at it (below).

## API

| Request | Response |
|---|---|
| `GET /` | `index.html` (the editor page) |
| `POST /compile` with JSON `{"source": "…"}` | JSON `{ok, stage, stdout, stderr, exit_code}` |

`stage` is `"check"` when static checking failed, `"run"` when the program
stage ran (successfully or not), `"request"` for a malformed/oversized
request (HTTP 400/404/413), and `"server"` when `agnic` itself could not be
executed (HTTP 500). `exit_code` is the stage's exit code, or `null` on
timeout/request/server errors. On a successful run, `stdout`/`stderr` are
the program's own streams (the `check` banner is discarded).

```bash
curl -s -X POST localhost:8000/compile \
  -H 'Content-Type: application/json' \
  -d '{"source": "karyam mukhyam() -> purnanka { mudraya(\"hi\\n\"); pratigaccha 0; }"}'
```

## Environment variables

| Variable | Default | Meaning |
|---|---|---|
| `AGNIC` | `<repo>/target/debug/agnic`, else `agnic` on `PATH` | compiler binary to invoke |
| `HOST` | `127.0.0.1` | bind address (**keep loopback**, see below) |
| `PORT` | `8000` | bind port |

The server passes only a minimal allowlist of toolchain and locale variables
(`PATH`, `TMPDIR`, `HOME`, `XDG_CACHE_HOME`, `RUSTUP_HOME`, `RUSTUP_TOOLCHAIN`,
`LANG`, `LC_ALL`, `LC_CTYPE`, `AGNI_STD_DIR`, `AGNI_LLC`, `AGNI_OPT`,
`AGNI_CLANG`, `AGNI_LLVM_LINK`, `AGNI_LLI`, `AGNI_KEYWORDS_FILE`) to `agnic`
and the executed binary, and forces `NO_COLOR=1` and `AGNI_NO_CACHE=1`.
All other variables in the server's environment are stripped.

## Limits

- Source: at most **64 KiB** (UTF-8 bytes); request body at most 1 MiB.
- Output: `stdout` and `stderr` are each capped at **64 KiB** (truncated
  with a `...[output truncated]` marker).
- Time: **5 s per stage** (`agnic check`, then `agnic run`), enforced with
  `subprocess` timeouts.
- At most **4 concurrent compilations** (further requests get HTTP 503);
  client sockets time out after 10 s. The request body is read and validated
  *before* acquiring a compilation slot, so slow clients cannot hold slots
  during upload. Output is drained with a hard in-memory cap, so a flooding
  program cannot grow the server's RAM.
- Each request gets a fresh temporary directory with a single `main.ag`;
  `agnic` itself compiles in its own private temp dir and cleans up.
  Commands are run as argv lists — no shell anywhere. The server forces
  `AGNI_NO_CACHE=1`, so runs leave no binary in the server user's cache.

## Security — read this before exposing it

This is a **same-user sandbox, not a security boundary**. Submitted Agni
code is compiled to a native binary and executed **with the privileges of
the server process**: it can read/write files the server user can access,
use the network, spawn subprocesses, and allocate memory until the timeout
kills it (timeouts do not cap RAM, CPU forks, or disk writes). The size and
time caps above only bound the obvious accidents.

- **Minimal child environment (allowlist).** `agnic` and the compiled binary
  it runs do *not* inherit the full server environment: only the toolchain and
  locale variables listed above (plus `NO_COLOR=1` and `AGNI_NO_CACHE=1`) are
  forwarded, so secrets present in the server's environment cannot be read via
  `os_env(...)`. This does not prevent a submitted program from reading files
  on disk that the server user can access.
- **Local / trusted use only.** The default bind is loopback for a reason.
  `POST /compile` additionally requires `Content-Type: application/json`,
  a loopback `Host` name (DNS-rebinding guard; extend with
  `AGNI_PLAYGROUND_ALLOWED_HOSTS=a,b`), and compares the full `Origin`
  (scheme + host + port) against `http://<Host>` — rejecting other schemes
  (e.g. `https://`), `Origin: null`, and pages on another local port (e.g.
  `http://localhost:3000`). These are seatbelts, not isolation (see below).
- For any shared or public deployment, run it inside a real isolation
  boundary: an unprivileged dedicated user, a container/VM with no network
  egress and read-only or ephemeral filesystem, `ulimit`/cgroup CPU+memory
  caps, and a reverse proxy with its own rate limits. Do not serve it
  directly to the internet as-is.
- There is no authentication and no per-user quota beyond the global
  concurrency cap (4 simultaneous compilations) and per-stage timeout.
