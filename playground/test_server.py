#!/usr/bin/env python3
"""Tests du serveur playground Agni (bibliothèque standard uniquement).

Lance `playground/server.py` avec un faux script `agnic` et vérifie :
- le service de la page racine (`GET /`, `GET /index.html`, 404),
- une compilation/exécution réussie et un échec à l'étape `check`,
- le rejet des origines non concordantes (schéma, hôte, port, `null`, chemin),
- la non-fuite de l'environnement du serveur vers `agnic` / le binaire exécuté,
- la lecture du corps avant l'acquisition d'un slot du sémaphore,
- la validation des requêtes malformées ou trop volumineuses.
"""

import http.client
import json
import os
import re
import socket
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
SERVER_PY = HERE / "server.py"

# Faux compilateur `agnic` exécuté par le serveur pendant les tests.
FAKE_AGNIC_BODY = """\
import os
import sys
from pathlib import Path

stage = sys.argv[1]
src = Path(sys.argv[2]).read_text(encoding="utf-8")

if stage == "check":
    if "FAIL_CHECK" in src:
        sys.stderr.write("erreur de test à check\\n")
        sys.exit(1)
    sys.stdout.write("bannière check (ne doit pas apparaître en succès)\\n")
    sys.exit(0)

if stage == "run":
    if "DUMP_ENV" in src:
        for k, v in sorted(os.environ.items()):
            sys.stdout.write(f"{k}={v}\\n")
        sys.exit(0)
    sys.stdout.write(f"EXEC_OK:{src.strip()}\\n")
    sys.exit(0)

sys.stderr.write(f"étape inconnue : {stage}\\n")
sys.exit(2)
"""


class PlaygroundServerTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls._tmpdir = tempfile.TemporaryDirectory(prefix="agni-playground-test-")
        cls.fake_agnic = Path(cls._tmpdir.name) / "fake_agnic"
        cls.fake_agnic.write_text(f"#!{sys.executable}\n{FAKE_AGNIC_BODY}", encoding="utf-8")
        cls.fake_agnic.chmod(cls.fake_agnic.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)

        env = os.environ.copy()
        env["AGNIC"] = str(cls.fake_agnic)
        env["HOST"] = "127.0.0.1"
        env["PORT"] = "0"
        # Variables secrètes qui ne doivent JAMAIS fuiter vers `agnic`.
        env["AGNI_TEST_SECRET"] = "secret-ne-pas-fuiter-42"
        env["AWS_SECRET_ACCESS_KEY"] = "aws-secret-99"
        # Variable autorisée (allowlist) et variable forcée (doit redevenir "1").
        env["AGNI_STD_DIR"] = "/tmp/agni-test-std"
        env["AGNI_NO_CACHE"] = "0"

        cls.proc = subprocess.Popen(
            [sys.executable, str(SERVER_PY)],
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        assert cls.proc.stderr is not None
        banner = cls.proc.stderr.readline()
        match = re.search(r"http://127\.0\.0\.1:(\d+)/", banner)
        if not match:
            cls.proc.kill()
            rest = cls.proc.stderr.read()
            raise RuntimeError(f"Impossible de démarrer server.py : {banner!r} {rest!r}")
        cls.port = int(match.group(1))
        cls.host_header = f"127.0.0.1:{cls.port}"

    @classmethod
    def tearDownClass(cls) -> None:
        if getattr(cls, "proc", None) is not None:
            cls.proc.terminate()
            try:
                cls.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                cls.proc.kill()
                cls.proc.wait()
            for stream in (cls.proc.stdout, cls.proc.stderr):
                if stream is not None:
                    stream.close()
        if getattr(cls, "_tmpdir", None) is not None:
            cls._tmpdir.cleanup()

    def _request(
        self,
        method: str,
        path: str,
        body: bytes | None = None,
        headers: dict[str, str] | None = None,
    ) -> tuple[int, dict[str, str], bytes]:
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=5)
        try:
            req_headers = {"Host": self.host_header}
            if headers:
                req_headers.update(headers)
            conn.request(method, path, body=body, headers=req_headers)
            resp = conn.getresponse()
            data = resp.read()
            return resp.status, {k.lower(): v for k, v in resp.getheaders()}, data
        finally:
            conn.close()

    def _post_compile(
        self,
        source: str,
        headers: dict[str, str] | None = None,
    ) -> tuple[int, dict]:
        req_headers = {"Content-Type": "application/json"}
        if headers:
            req_headers.update(headers)
        body = json.dumps({"source": source}).encode("utf-8")
        status, _, raw = self._request("POST", "/compile", body=body, headers=req_headers)
        return status, json.loads(raw.decode("utf-8"))

    def test_get_root_and_404(self) -> None:
        for path in ("/", "/index.html"):
            status, headers, body = self._request("GET", path)
            self.assertEqual(status, 200, path)
            self.assertIn("text/html", headers.get("content-type", ""))
            self.assertIn(b"Agni playground", body)

        status, _, body = self._request("GET", "/absent")
        self.assertEqual(status, 404)
        payload = json.loads(body.decode("utf-8"))
        self.assertFalse(payload["ok"])
        self.assertEqual(payload["stage"], "request")

    def test_compile_success_and_same_origin(self) -> None:
        # Même origine exacte (schéma + hôte + port).
        status, payload = self._post_compile(
            "namaste",
            headers={"Origin": f"http://127.0.0.1:{self.port}"},
        )
        self.assertEqual(status, 200)
        self.assertTrue(payload["ok"])
        self.assertEqual(payload["stage"], "run")
        self.assertEqual(payload["exit_code"], 0)
        self.assertEqual(payload["stdout"], "EXEC_OK:namaste\n")
        self.assertNotIn("bannière check", payload["stdout"])

        # Requête locale sans en-tête Origin (ex. curl).
        status, payload = self._post_compile("sans-origin")
        self.assertEqual(status, 200)
        self.assertTrue(payload["ok"])
        self.assertEqual(payload["stdout"], "EXEC_OK:sans-origin\n")

    def test_compile_check_failure(self) -> None:
        status, payload = self._post_compile("FAIL_CHECK")
        self.assertEqual(status, 200)
        self.assertFalse(payload["ok"])
        self.assertEqual(payload["stage"], "check")
        self.assertEqual(payload["exit_code"], 1)
        self.assertIn("erreur de test à check", payload["stderr"])

    def test_origin_and_host_rejected(self) -> None:
        other_port = self.port + 1 if self.port < 65535 else self.port - 1
        bad_origins = [
            f"http://127.0.0.1:{other_port}",           # même hôte, autre port
            "http://127.0.0.1",                          # port implicite 80 != port réel
            f"https://127.0.0.1:{self.port}",            # autre schéma (https)
            f"http://localhost:{self.port}",             # autre hôte que Host (127.0.0.1)
            "http://evil.example",                       # origine externe
            "null",                                      # iframe sandboxée
            f"http://127.0.0.1:{self.port}/chemin",      # chemin interdit dans Origin
            f"http://user@127.0.0.1:{self.port}",        # userinfo interdit
        ]
        for origin in bad_origins:
            with self.subTest(origin=origin):
                status, payload = self._post_compile("namaste", headers={"Origin": origin})
                self.assertEqual(status, 403)
                self.assertFalse(payload["ok"])
                self.assertEqual(payload["stage"], "request")

        # Host non autorisé (rebinding DNS).
        status, payload = self._post_compile(
            "namaste",
            headers={"Host": f"evil.example:{self.port}"},
        )
        self.assertEqual(status, 403)
        self.assertFalse(payload["ok"])

        # Content-Type non JSON.
        status, _, raw = self._request(
            "POST",
            "/compile",
            body=b'{"source": "x"}',
            headers={"Content-Type": "text/plain"},
        )
        self.assertEqual(status, 415)
        self.assertFalse(json.loads(raw.decode("utf-8"))["ok"])

    def test_environment_secret_not_leaked(self) -> None:
        status, payload = self._post_compile("DUMP_ENV")
        self.assertEqual(status, 200)
        self.assertTrue(payload["ok"])
        self.assertEqual(payload["stage"], "run")

        combined = payload["stdout"] + payload["stderr"]
        # Aucun secret du serveur ne doit fuiter.
        self.assertNotIn("AGNI_TEST_SECRET", combined)
        self.assertNotIn("secret-ne-pas-fuiter-42", combined)
        self.assertNotIn("AWS_SECRET_ACCESS_KEY", combined)
        self.assertNotIn("aws-secret-99", combined)

        # Les variables de la liste blanche et les variables forcées sont présentes.
        env_lines = dict(
            line.split("=", 1)
            for line in payload["stdout"].splitlines()
            if "=" in line
        )
        self.assertEqual(env_lines.get("NO_COLOR"), "1")
        self.assertEqual(env_lines.get("AGNI_NO_CACHE"), "1")
        self.assertEqual(env_lines.get("AGNI_STD_DIR"), "/tmp/agni-test-std")
        self.assertIn("PATH", env_lines)

    def test_slow_body_does_not_hold_compile_slot(self) -> None:
        # Ouvre plus de connexions lentes que MAX_CONCURRENT (4) : aucune ne
        # doit occuper un slot de compilation tant que son corps n'est pas reçu.
        slow_sockets: list[socket.socket] = []
        partial_req = (
            f"POST /compile HTTP/1.1\r\n"
            f"Host: {self.host_header}\r\n"
            f"Content-Type: application/json\r\n"
            f"Content-Length: 64\r\n"
            f"\r\n"
            f'{{"so'
        ).encode("ascii")
        try:
            for _ in range(6):
                sock = socket.create_connection(("127.0.0.1", self.port), timeout=5)
                sock.sendall(partial_req)
                slow_sockets.append(sock)

            # Pendant que les 6 clients lents attendent en milieu de corps,
            # une requête normale doit être compilée sans 503.
            status, payload = self._post_compile("concurrent-ok")
            self.assertEqual(status, 200)
            self.assertTrue(payload["ok"])
            self.assertEqual(payload["stdout"], "EXEC_OK:concurrent-ok\n")
        finally:
            for sock in slow_sockets:
                sock.close()

    def test_invalid_bodies_and_limits(self) -> None:
        # JSON malformé -> 400
        status, _, raw = self._request(
            "POST",
            "/compile",
            body=b"{not-json",
            headers={"Content-Type": "application/json"},
        )
        self.assertEqual(status, 400)
        self.assertEqual(json.loads(raw.decode("utf-8"))["stage"], "request")

        # Champ source absent -> 400
        status, _, raw = self._request(
            "POST",
            "/compile",
            body=b'{"code": "x"}',
            headers={"Content-Type": "application/json"},
        )
        self.assertEqual(status, 400)

        # Source trop grande (> 64 Kio) -> 413
        status, payload = self._post_compile("a" * (64 * 1024 + 1))
        self.assertEqual(status, 413)
        self.assertFalse(payload["ok"])

        # Route POST inconnue -> 404
        status, _, _ = self._request(
            "POST",
            "/autre",
            body=b"{}",
            headers={"Content-Type": "application/json"},
        )
        self.assertEqual(status, 404)


if __name__ == "__main__":
    unittest.main()
