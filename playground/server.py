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
ALLOWED_HOSTS.update(h.strip() for h in _extra.split(",") if h.strip())

COMPILE_SLOTS = threading.Semaphore(MAX_CONCURRENT)

HERE = Path(__file__).resolve().parent
INDEX_HTML = HERE / "index.html"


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
            # AGNI_NO_CACHE: `agnic run` would otherwise leave one cached
            # binary per distinct source in the server user's cache dir.
            env={**os.environ, "NO_COLOR": "1", "AGNI_NO_CACHE": "1"},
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

    def _host_name(self) -> str:
        host = (self.headers.get("Host") or "").strip()
        return urlparse(f"//{host}").hostname or ""

    def _check_post_headers(self) -> bool:
        """Content-Type / Host / Origin gate for POST /compile."""
        ctype = (self.headers.get("Content-Type") or "").split(";")[0].strip().lower()
        if ctype != "application/json":
            self._request_error(415, "Content-Type must be application/json")
            return False
        if self._host_name() not in ALLOWED_HOSTS:
            self._request_error(403, "Host not allowed")
            return False
        origin = self.headers.get("Origin")
        if origin is not None:
            origin_host = urlparse(origin).hostname or ""
            if origin_host != self._host_name():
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
        if not COMPILE_SLOTS.acquire(blocking=False):
            self._request_error(503, "playground busy (too many concurrent compilations)")
            return
        try:
            self._handle_compile()
        finally:
            COMPILE_SLOTS.release()

    def _handle_compile(self) -> None:

        try:
            length = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            self._request_error(400, "invalid Content-Length")
            return
        if length < 0:
            self._request_error(400, "invalid Content-Length")
            return
        if length > MAX_BODY_BYTES:
            self._request_error(413, f"request body too large (max {MAX_BODY_BYTES} bytes)")
            return

        raw = self.rfile.read(length) if length else b""
        try:
            request = json.loads(raw.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            self._request_error(400, f"invalid JSON body: {exc}")
            return

        source = request.get("source") if isinstance(request, dict) else None
        if not isinstance(source, str):
            self._request_error(400, 'expected JSON object with a string "source" field')
            return
        if len(source.encode("utf-8")) > MAX_SOURCE_BYTES:
            self._request_error(413, f"source too large (max {MAX_SOURCE_BYTES} bytes)")
            return

        status, result = compile_and_run(source)
        self._send_json(status, result)


def main() -> int:
    host = os.environ.get("HOST", "127.0.0.1")
    port = int(os.environ.get("PORT", "8000"))
    server = ThreadingHTTPServer((host, port), Handler)
    print(f"Agni playground on http://{host}:{server.server_address[1]}/  (agnic: {AGNIC})",
          file=sys.stderr)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
