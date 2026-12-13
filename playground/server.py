#!/usr/bin/env python3
"""Agni online playground server (standard library only).

GET  /         -> index.html
POST /compile  -> JSON {"source": "..."} in,
                  {"ok", "stage", "stdout", "stderr", "exit_code"} out.

The source is written to a fresh temporary directory and compiled/run with
`agnic check` then `agnic run` (argv lists only, never a shell), each with a
timeout. See README.md for the security limits: this runs untrusted native
code as the server user and is meant for local use only.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
from collections.abc import Mapping
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlparse

MAX_SOURCE_BYTES = 64 * 1024          # 64 KiB of Agni source
MAX_BODY_BYTES = 1024 * 1024          # hard cap on the whole request body
MAX_OUTPUT_BYTES = 64 * 1024          # per stream (stdout / stderr)
STAGE_TIMEOUT = 5.0                   # seconds, for check and for run alike
MAX_CONCURRENT = 4                    # simultaneous compilations (semaphore)
SOCKET_TIMEOUT = 10.0                 # seconds for a client to send its request

# Defense against drive-by pages and DNS rebinding: POST /compile runs
# untrusted native code, so a browser page from another origin must not
# be able to reach it, and the Host header must name this machine.
ALLOWED_HOSTS = {"localhost", "127.0.0.1", "::1"}
_extra = os.environ.get("AGNI_PLAYGROUND_ALLOWED_HOSTS", "")
ALLOWED_HOSTS.update(h.strip().lower() for h in _extra.split(",") if h.strip())

# Liste blanche des variables d'environnement transmises à `agnic` et, par
# héritage (`agnic run`), au binaire compilé exécuté. Tout le reste de
# `os.environ` est filtré afin qu'un programme soumis ne puisse pas lire de
# secrets du serveur via `os_env(nom)` (`std/os.ag`).
ALLOWED_CHILD_ENV_VARS = (
    "PATH",
    "TMPDIR",
    "HOME",
    "XDG_CACHE_HOME",
    "RUSTUP_HOME",
    "RUSTUP_TOOLCHAIN",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "AGNI_STD_DIR",
    "AGNI_LLC",
    "AGNI_OPT",
    "AGNI_CLANG",
    "AGNI_LLVM_LINK",
    "AGNI_LLI",
    "AGNI_KEYWORDS_FILE",
)

COMPILE_SLOTS = threading.Semaphore(MAX_CONCURRENT)

HERE = Path(__file__).resolve().parent
INDEX_HTML = HERE / "index.html"


def child_env(source_env: Mapping[str, str] | None = None) -> dict[str, str]:
    """Construit l'environnement minimal en allowlist pour `agnic` et le binaire."""
    base = os.environ if source_env is None else source_env
    env = {
        k: base[k]
        for k in ALLOWED_CHILD_ENV_VARS
        if k in base and base[k] != ""
    }
    # Forcées : diagnostics sans séquences ANSI et désactivation du cache
    # (`agnic run` laisserait sinon un binaire par source distincte dans le
    # cache utilisateur du serveur).
    env["NO_COLOR"] = "1"
    env["AGNI_NO_CACHE"] = "1"
    return env


def _parse_host_header(host_header: str) -> tuple[str, int] | None:
    """Extrait (hostname, port) d'un en-tête HTTP Host (port 80 par défaut)."""
    raw = host_header.strip()
    if not raw or any(c in raw for c in "/\\@?# \t\r\n"):
        return None
    try:
        parsed = urlparse(f"//{raw}")
        port = parsed.port
    except ValueError:
        return None
    if (
        not parsed.hostname
        or parsed.username is not None
        or parsed.password is not None
        or parsed.netloc.endswith(":")
        or (port is not None and port == 0)
        or parsed.path
        or parsed.params
        or parsed.query
        or parsed.fragment
    ):
        return None
    return (parsed.hostname.lower(), 80 if port is None else port)


def _parse_origin(origin_header: str) -> tuple[str, str, int] | None:
    """Extrait (scheme, hostname, port) d'un en-tête Origin (RFC 6454)."""
    raw = origin_header.strip()
    if not raw or raw == "null" or any(c in raw for c in " \t\r\n"):
        return None
    try:
        parsed = urlparse(raw)
        port = parsed.port
    except ValueError:
        return None
    scheme = parsed.scheme.lower()
    if scheme not in ("http", "https"):
        return None
    if (
        not parsed.hostname
        or parsed.username is not None
        or parsed.password is not None
        or parsed.netloc.endswith(":")
        or (port is not None and port == 0)
        or parsed.path
        or parsed.params
        or parsed.query
        or parsed.fragment
    ):
        return None
    default_port = 80 if scheme == "http" else 443
    return (scheme, parsed.hostname.lower(), default_port if port is None else port)


def find_agnic() -> str:
    """$AGNIC, else <repo>/target/debug/agnic, else `agnic` on PATH."""
    env = os.environ.get("AGNIC")
    if env:
        return env
    debug_build = HERE.parent / "target" / "debug" / "agnic"
    if debug_build.exists():
        return str(debug_build)
    found = shutil.which("agnic")
    if found:
        return found
    return str(debug_build)  # default path; the error will say what is missing


AGNIC = find_agnic()


def cap_output(data: bytes) -> str:
    """Decode output bytes (lossy UTF-8), capped at MAX_OUTPUT_BYTES."""
    if len(data) > MAX_OUTPUT_BYTES:
        text = data[:MAX_OUTPUT_BYTES].decode("utf-8", errors="replace")
        return text + "\n...[output truncated]"
    return data.decode("utf-8", errors="replace")


def _drain(stream, sink: dict, key: str) -> None:
    """Read a pipe to EOF keeping only the first MAX_OUTPUT_BYTES bytes.
    Draining past the cap (instead of stopping) lets the child finish or
    hit its timeout; memory stays bounded no matter how much it prints."""
    kept = bytearray()
    try:
        while True:
            chunk = stream.read1(8192) if hasattr(stream, "read1") else stream.read(8192)
            if not chunk:
                break
            room = MAX_OUTPUT_BYTES - len(kept)
            if room > 0:
                kept += chunk[:room]
            if len(chunk) > room:
                sink[key] = True
    except (OSError, ValueError):
        pass
    sink[key + "_data"] = bytes(kept)


def run_stage(stage: str, source_path: Path) -> dict:
    """Run one agnic stage; returns the /compile result dict (no HTTP code)."""
    import signal

    try:
        proc = subprocess.Popen(
            [AGNIC, stage, str(source_path)],
            cwd=str(source_path.parent),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            # Environnement minimal en allowlist : ni `agnic` ni le binaire
            # exécuté n'héritent des secrets présents dans l'environnement du
            # serveur (NO_COLOR=1 et AGNI_NO_CACHE=1 forcés).
            env=child_env(),
            start_new_session=True,
        )
    except OSError as exc:
        return {
            "ok": False,
            "stage": "server",
            "stdout": "",
            "stderr": f"cannot execute agnic ({AGNIC!r}): {exc}",
            "exit_code": None,
        }
    sink: dict = {}
    threads = [
        threading.Thread(target=_drain, args=(proc.stdout, sink, "stdout"), daemon=True),
        threading.Thread(target=_drain, args=(proc.stderr, sink, "stderr"), daemon=True),
    ]
    for t in threads:
        t.start()
    timed_out = False
    try:
        proc.wait(timeout=STAGE_TIMEOUT)
    except subprocess.TimeoutExpired:
        timed_out = True
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        proc.wait()
    for t in threads:
        t.join(timeout=2.0)
    stdout_b = sink.get("stdout_data", b"")
    stderr_b = sink.get("stderr_data", b"")
    overflow = sink.get("stdout") or sink.get("stderr")
    if timed_out:
        note = f"\n[agnic {stage} timed out after {STAGE_TIMEOUT:g}s]\n"
        return {
            "ok": False,
            "stage": stage,
            "stdout": cap_output(stdout_b) + ("\n...[output truncated]" if sink.get("stdout") else ""),
            # Note ajoutée après `cap_output` : elle doit rester visible
            # même quand le flux tronqué atteint le plafond.
            "stderr": cap_output(stderr_b) + note + ("\n...[output truncated]" if sink.get("stderr") else ""),
            "exit_code": None,
        }
    return {
        "ok": proc.returncode == 0,
        "stage": stage,
        "stdout": cap_output(stdout_b) + ("\n...[output truncated]" if sink.get("stdout") else ""),
        "stderr": cap_output(stderr_b) + ("\n...[output truncated]" if sink.get("stderr") else ""),
        "exit_code": proc.returncode,
    }


def compile_and_run(source: str) -> tuple[int, dict]:
    """Returns (HTTP status, result dict)."""
    with tempfile.TemporaryDirectory(prefix="agni-playground-") as tmp:
        src = Path(tmp) / "main.ag"
        src.write_text(source, encoding="utf-8")

        checked = run_stage("check", src)
        if checked["stage"] == "server":
            return 500, checked
        if not checked["ok"]:
            return 200, checked

        ran = run_stage("run", src)
        if ran["stage"] == "server":
            return 500, ran
        # On success, surface the program's own output; check's banner is noise.
        return 200, ran


class Handler(BaseHTTPRequestHandler):
    server_version = "AgniPlayground/1.0"

    def log_message(self, fmt, *args):  # keep the console quiet
        pass

    def _send_json(self, status: int, payload: dict) -> None:
        body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _request_error(self, status: int, message: str) -> None:
        self._send_json(status, {
            "ok": False,
            "stage": "request",
            "stdout": "",
            "stderr": message,
            "exit_code": None,
        })

    def do_GET(self) -> None:
        if self.path in ("/", "/index.html"):
            try:
                body = INDEX_HTML.read_bytes()
            except OSError as exc:
                self._request_error(500, f"index.html unavailable: {exc}")
                return
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            self._request_error(404, f"not found: {self.path}")

    def _check_post_headers(self) -> bool:
        """Content-Type / Host / Origin gate for POST /compile."""
        ctype = (self.headers.get("Content-Type") or "").split(";")[0].strip().lower()
        if ctype != "application/json":
            self._request_error(415, "Content-Type must be application/json")
            return False
        parsed_host = _parse_host_header(self.headers.get("Host") or "")
        if parsed_host is None or parsed_host[0] not in ALLOWED_HOSTS:
            self._request_error(403, "Host not allowed")
            return False
        origin = self.headers.get("Origin")
        if origin is not None:
            parsed_origin = _parse_origin(origin)
            # Comparer l'origine complète (schéma + hôte + port) à celle ciblée
            # par Host : une page locale sur un autre port ou un autre schéma
            # (ex. https:// ou http://localhost:3000) est refusée.
            expected_origin = ("http", parsed_host[0], parsed_host[1])
            if parsed_origin != expected_origin:
                self._request_error(403, "cross-origin request refused")
                return False
        return True

    def do_POST(self) -> None:
        if self.path != "/compile":
            self._request_error(404, f"not found: {self.path}")
            return
        self.connection.settimeout(SOCKET_TIMEOUT)
        if not self._check_post_headers():
            return
        # Lire et valider le corps avant d'acquérir un slot de compilation :
        # un client lent ou une requête invalide ne monopolise pas le sémaphore.
        source = self._read_source()
        if source is None:
            return
        if not COMPILE_SLOTS.acquire(blocking=False):
            self._request_error(503, "playground busy (too many concurrent compilations)")
            return
        try:
            status, result = compile_and_run(source)
        finally:
            COMPILE_SLOTS.release()
        self._send_json(status, result)

    def _read_source(self) -> str | None:
        try:
            length = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            self._request_error(400, "invalid Content-Length")
            return None
        if length < 0:
            self._request_error(400, "invalid Content-Length")
            return None
        if length > MAX_BODY_BYTES:
            self._request_error(413, f"request body too large (max {MAX_BODY_BYTES} bytes)")
            return None

        try:
            raw = self.rfile.read(length) if length else b""
        except TimeoutError:
            self._request_error(408, "request body timed out")
            return None
        if len(raw) < length:
            self._request_error(400, "incomplete request body")
            return None

        try:
            request = json.loads(raw.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            self._request_error(400, f"invalid JSON body: {exc}")
            return None

        source = request.get("source") if isinstance(request, dict) else None
        if not isinstance(source, str):
            self._request_error(400, 'expected JSON object with a string "source" field')
            return None
        if len(source.encode("utf-8")) > MAX_SOURCE_BYTES:
            self._request_error(413, f"source too large (max {MAX_SOURCE_BYTES} bytes)")
            return None
        return source


def main() -> int:
    host = os.environ.get("HOST", "127.0.0.1")
    port = int(os.environ.get("PORT", "8000"))
    server = ThreadingHTTPServer((host, port), Handler)
    print(f"Agni playground on http://{host}:{server.server_address[1]}/  (agnic: {AGNIC})",
          file=sys.stderr, flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
