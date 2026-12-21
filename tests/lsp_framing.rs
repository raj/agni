//! Tests d'intégration du cadrage JSON-RPC et de la robustesse du serveur
//! `agnic lsp` face aux trames malformées (revue B5 / §7).

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};

const AGNIC: &str = env!("CARGO_BIN_EXE_agnic");

fn frame(msg: &Value) -> Vec<u8> {
    frame_bytes(msg.to_string().as_bytes())
}

fn frame_bytes(body: &[u8]) -> Vec<u8> {
    let mut out = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    out.extend_from_slice(body);
    out
}

fn spawn_lsp() -> Child {
    Command::new(AGNIC)
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("lancement de `agnic lsp`")
}

/// Lit une trame LSP sur `stdout` ; rend `None` en cas d'EOF propre avant
/// le premier octet d'en-tête.
fn try_read_frame(stdout: &mut impl Read) -> Option<Value> {
    let mut header = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match stdout.read(&mut byte).expect("lecture stdout LSP") {
            0 => {
                assert!(
                    header.is_empty(),
                    "en-tête tronqué sur stdout : {:?}",
                    String::from_utf8_lossy(&header)
                );
                return None;
            }
            1 => {
                header.push(byte[0]);
                if header.ends_with(b"\r\n\r\n") {
                    break;
                }
            }
            _ => unreachable!(),
        }
    }
    let text = String::from_utf8(header).expect("en-tête stdout UTF-8");
    let mut len: Option<usize> = None;
    for line in text.lines() {
        if let Some((name, value)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("Content-Length")
        {
            len = Some(value.trim().parse().expect("Content-Length stdout valide"));
        }
    }
    let len = len.expect("Content-Length présent sur stdout");
    let mut body = vec![0u8; len];
    stdout
        .read_exact(&mut body)
        .expect("corps complet sur stdout");
    Some(serde_json::from_slice(&body).expect("JSON valide sur stdout"))
}

fn read_frame(stdout: &mut impl Read) -> Value {
    try_read_frame(stdout).expect("une trame JSON-RPC était attendue sur stdout")
}

/// Exécute `agnic lsp` avec une entrée brute devant déclencher une erreur
/// fatale de cadrage : vérifie la réponse `-32700` (`id: null`), le code de
/// sortie non nul et un message explicite sur stderr.
fn assert_fatal_framing(raw_input: &[u8], context: &str) {
    let mut child = spawn_lsp();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr_pipe = child.stderr.take().unwrap();

    // Écriture sur un thread séparé pour ne jamais bloquer sur le tampon
    // du pipe si le serveur rejette l'entrée avant de tout lire (ex. en-tête géant).
    let payload = raw_input.to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&payload);
        let _ = stdin.flush();
    });

    let resp = read_frame(&mut stdout);
    assert_eq!(resp["jsonrpc"], "2.0", "{context}: {resp}");
    assert!(resp["id"].is_null(), "{context}: id doit être null: {resp}");
    assert_eq!(resp["error"]["code"], -32700, "{context}: {resp}");

    let _ = writer.join();
    let status = child.wait().expect("attente de fin du serveur LSP");
    assert!(
        !status.success(),
        "{context}: code de sortie non nul attendu, reçu {status:?}"
    );
    let mut stderr = String::new();
    stderr_pipe.read_to_string(&mut stderr).unwrap();
    assert!(
        !stderr.trim().is_empty(),
        "{context}: stderr ne doit pas être vide (sortie silencieuse interdite)"
    );
}

#[test]
fn missing_content_length_emits_parse_error_and_stderr() {
    assert_fatal_framing(b"X-Foo: bar\r\n\r\n{}", "Content-Length absent");
    assert_fatal_framing(b"\r\n", "ligne vide sans en-tête");
}

#[test]
fn invalid_or_negative_content_length_rejected() {
    assert_fatal_framing(
        b"Content-Length: abc\r\n\r\n{}",
        "Content-Length non numérique",
    );
    assert_fatal_framing(b"Content-Length: -5\r\n\r\n{}", "Content-Length négatif");
    assert_fatal_framing(b"Content-Length: \r\n\r\n{}", "Content-Length vide");
    assert_fatal_framing(
        b"Content-Length: +5\r\n\r\nhello",
        "Content-Length signé avec '+'",
    );
    assert_fatal_framing(
        b"Content-Length: 99999999999999999999999999999\r\n\r\n{}",
        "Content-Length hors plage usize",
    );
    assert_fatal_framing(
        b"Content-Length: 2\r\nContent-Length: 2\r\n\r\n{}",
        "Content-Length dupliqué",
    );
}

#[test]
fn giant_header_and_oversized_body_rejected_with_bounded_read() {
    // Ligne d'en-tête géante sans `\n` : ne doit ni bloquer ni allouer sans borne.
    let mut giant_line = b"X-Giant: ".to_vec();
    giant_line.resize(128 * 1024, b'A');
    assert_fatal_framing(&giant_line, "ligne d'en-tête géante sans retour ligne");

    // Somme d'en-têtes dépassant 64 Kio sur plusieurs lignes valides.
    let mut many_headers = Vec::new();
    for i in 0..1000 {
        many_headers.extend_from_slice(
            format!("X-H-{i:04}: AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\r\n")
                .as_bytes(),
        );
    }
    many_headers.extend_from_slice(b"Content-Length: 2\r\n\r\n{}");
    assert_fatal_framing(&many_headers, "cumul d'en-têtes > 64 Kio");

    // Corps annoncé au-delà du plafond (sans envoyer de corps ni fermer stdin
    // tant que la réponse n'est pas lue).
    let mut child = spawn_lsp();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr_pipe = child.stderr.take().unwrap();
    stdin
        .write_all(b"Content-Length: 10000000\r\n\r\n")
        .unwrap();
    stdin.flush().unwrap();
    let resp = read_frame(&mut stdout);
    assert_eq!(resp["error"]["code"], -32700, "{resp}");
    assert!(resp["id"].is_null(), "{resp}");
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(!status.success(), "code de sortie non nul attendu");
    let mut stderr = String::new();
    stderr_pipe.read_to_string(&mut stderr).unwrap();
    assert!(!stderr.trim().is_empty(), "stderr explicite attendu");
}

#[test]
fn truncated_body_emits_parse_error_and_stderr() {
    assert_fatal_framing(
        b"Content-Length: 500000\r\n\r\n{\"jsonrpc\":\"2.0\"",
        "corps tronqué avant EOF",
    );
}

#[test]
fn invalid_utf8_and_invalid_json_recover_and_continue() {
    let mut child = spawn_lsp();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr_pipe = child.stderr.take().unwrap();

    // 1. Initialisation valide.
    stdin
        .write_all(&frame(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}
        })))
        .unwrap();
    stdin.flush().unwrap();
    let init = read_frame(&mut stdout);
    assert_eq!(init["id"], 1, "{init}");

    // 2. Corps UTF-8 invalide mais de longueur connue : -32700 puis poursuite.
    stdin.write_all(&frame_bytes(b"\xff\xfe\xfd\x80")).unwrap();
    // 3. Corps UTF-8 valide mais JSON invalide : -32700 puis poursuite.
    stdin.write_all(&frame_bytes(b"{pas du json")).unwrap();
    // 4. Corps vide (Content-Length: 0) : -32700 puis poursuite.
    stdin.write_all(&frame_bytes(b"")).unwrap();
    // 5. Requête valide après les erreurs récupérables : le serveur est vivant.
    stdin
        .write_all(&frame(&json!({
            "jsonrpc": "2.0", "id": 2, "method": "shutdown"
        })))
        .unwrap();
    stdin
        .write_all(&frame(&json!({"jsonrpc": "2.0", "method": "exit"})))
        .unwrap();
    stdin.flush().unwrap();

    for label in ["UTF-8 invalide", "JSON invalide", "corps vide"] {
        let err_resp = read_frame(&mut stdout);
        assert_eq!(err_resp["jsonrpc"], "2.0", "{label}: {err_resp}");
        assert!(err_resp["id"].is_null(), "{label}: {err_resp}");
        assert_eq!(err_resp["error"]["code"], -32700, "{label}: {err_resp}");
    }

    let shutdown = read_frame(&mut stdout);
    assert_eq!(shutdown["id"], 2, "{shutdown}");
    assert!(shutdown["result"].is_null(), "{shutdown}");
    assert!(try_read_frame(&mut stdout).is_none());

    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "sortie propre attendue : {status:?}");
    let mut stderr = String::new();
    stderr_pipe.read_to_string(&mut stderr).unwrap();
    assert!(stderr.is_empty(), "stderr inattendu : {stderr}");
}

#[test]
fn malformed_json_messages_and_weird_ids_return_invalid_request_and_continue() {
    let mut child = spawn_lsp();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr_pipe = child.stderr.take().unwrap();

    stdin
        .write_all(&frame(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}
        })))
        .unwrap();
    stdin.flush().unwrap();
    let init = read_frame(&mut stdout);
    assert_eq!(init["id"], 1, "{init}");

    // Messages JSON syntaxiquement valides mais non conformes à une requête JSON-RPC.
    let invalid_cases: Vec<(&str, Value, Value)> = vec![
        ("tableau JSON", json!([1, 2, 3]), Value::Null),
        ("tableau JSON vide", json!([]), Value::Null),
        ("null JSON", Value::Null, Value::Null),
        ("nombre JSON", json!(42), Value::Null),
        ("chaîne JSON", json!("bonjour"), Value::Null),
        ("booléen JSON", json!(true), Value::Null),
        ("objet vide", json!({}), Value::Null),
        (
            "method non chaîne",
            json!({"jsonrpc": "2.0", "id": 7, "method": 123}),
            json!(7),
        ),
        (
            "version jsonrpc invalide",
            json!({"jsonrpc": "1.0", "id": 8, "method": "shutdown"}),
            json!(8),
        ),
        (
            "id booléen",
            json!({"jsonrpc": "2.0", "id": true, "method": "shutdown"}),
            Value::Null,
        ),
        (
            "id tableau",
            json!({"jsonrpc": "2.0", "id": [1, 2], "method": "shutdown"}),
            Value::Null,
        ),
        (
            "id objet sur exit",
            json!({"jsonrpc": "2.0", "id": {"k": "v"}, "method": "exit"}),
            Value::Null,
        ),
    ];

    for (label, payload, expected_id) in invalid_cases {
        stdin.write_all(&frame(&payload)).unwrap();
        stdin.flush().unwrap();
        let resp = read_frame(&mut stdout);
        assert_eq!(resp["jsonrpc"], "2.0", "{label}: {resp}");
        assert_eq!(resp["id"], expected_id, "{label}: {resp}");
        assert_eq!(resp["error"]["code"], -32600, "{label}: {resp}");
    }

    // Requête valide avec id chaîne et `params` de type arbitraire : aucun plantage.
    stdin
        .write_all(&frame(&json!({
            "jsonrpc": "2.0",
            "id": "req-str",
            "method": "textDocument/hover",
            "params": 999
        })))
        .unwrap();
    stdin.flush().unwrap();
    let hover = read_frame(&mut stdout);
    assert_eq!(hover["id"], "req-str", "{hover}");
    assert!(hover["result"].is_null(), "{hover}");

    // Fin de session propre : prouve que les faux `shutdown`/`exit` ci-dessus
    // n'ont pas altéré l'état du serveur.
    stdin
        .write_all(&frame(&json!({
            "jsonrpc": "2.0", "id": 99, "method": "shutdown"
        })))
        .unwrap();
    stdin
        .write_all(&frame(&json!({"jsonrpc": "2.0", "method": "exit"})))
        .unwrap();
    stdin.flush().unwrap();
    let shutdown = read_frame(&mut stdout);
    assert_eq!(shutdown["id"], 99, "{shutdown}");
    assert!(shutdown["result"].is_null(), "{shutdown}");
    assert!(try_read_frame(&mut stdout).is_none());

    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "sortie propre attendue : {status:?}");
    let mut stderr = String::new();
    stderr_pipe.read_to_string(&mut stderr).unwrap();
    assert!(stderr.is_empty(), "stderr inattendu : {stderr}");
}

#[test]
fn second_initialize_is_invalid_and_pre_initialize_notifications_are_ignored() {
    let mut child = spawn_lsp();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr_pipe = child.stderr.take().unwrap();

    let uri = "file:///tmp/opencode/lsp_second_init.ag";
    // 1. Notification (didOpen) AVANT initialize : la spec LSP exige qu'elle
    //    soit ignorée — aucune trame (ni publishDiagnostics) ne doit sortir.
    stdin
        .write_all(&frame(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didOpen",
            "params": {"textDocument": {"uri": uri, "text":
                "karyam mukhyam() -> purnanka { mana x: purnanka = \"err\"; pratigaccha 0; }\n"}}
        })))
        .unwrap();
    // 2. `initialize` établit la session.
    stdin
        .write_all(&frame(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}
        })))
        .unwrap();
    // 3. Un second `initialize` est invalide : -32600.
    stdin
        .write_all(&frame(&json!({
            "jsonrpc": "2.0", "id": 2, "method": "initialize", "params": {}
        })))
        .unwrap();
    // 4. Clôture propre : le refus du second `initialize` n'altère pas l'état.
    stdin
        .write_all(&frame(&json!({
            "jsonrpc": "2.0", "id": 3, "method": "shutdown"
        })))
        .unwrap();
    stdin
        .write_all(&frame(&json!({"jsonrpc": "2.0", "method": "exit"})))
        .unwrap();
    stdin.flush().unwrap();

    // La première trame émise est la réponse d'`initialize` : le didOpen
    // anticipé n'a produit aucune notification.
    let first = read_frame(&mut stdout);
    assert_eq!(first["id"], 1, "{first}");
    assert!(first["result"].is_object(), "{first}");

    let second = read_frame(&mut stdout);
    assert_eq!(second["id"], 2, "{second}");
    assert_eq!(second["error"]["code"], -32600, "{second}");

    let shutdown = read_frame(&mut stdout);
    assert_eq!(shutdown["id"], 3, "{shutdown}");
    assert!(shutdown["result"].is_null(), "{shutdown}");
    assert!(try_read_frame(&mut stdout).is_none());

    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "sortie propre attendue : {status:?}");
    let mut stderr = String::new();
    stderr_pipe.read_to_string(&mut stderr).unwrap();
    assert!(stderr.is_empty(), "stderr inattendu : {stderr}");
}

#[test]
fn rapid_didchange_burst_coalesces_diagnostics() {
    let mut child = spawn_lsp();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr_pipe = child.stderr.take().unwrap();

    let uri = "file:///tmp/opencode/lsp_coalesce.ag";
    let init_text = "karyam mukhyam() -> purnanka { pratigaccha 0; }\n";
    stdin
        .write_all(&frame(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}
        })))
        .unwrap();
    stdin
        .write_all(&frame(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didOpen",
            "params": {"textDocument": {"uri": uri, "text": init_text}}
        })))
        .unwrap();
    stdin.flush().unwrap();
    let _ = read_frame(&mut stdout); // initialize
    let _ = read_frame(&mut stdout); // didOpen diagnostics

    // Envoie en rafale 20 `didChange` (les 19 premiers en erreur de type, le
    // 20e valide) suivis d'un `hover`, puis `shutdown` et `exit`.
    let mut burst = Vec::new();
    for i in 1..20 {
        let bad = format!(
            "karyam mukhyam() -> purnanka {{ mana x: purnanka = \"err{i}\"; pratigaccha 0; }}\n"
        );
        burst.extend_from_slice(&frame(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didChange",
            "params": {"textDocument": {"uri": uri}, "contentChanges": [{"text": bad}]}
        })));
    }
    let final_good =
        "karyam mukhyam() -> purnanka { mana reponse: purnanka = 42; pratigaccha reponse; }\n";
    burst.extend_from_slice(&frame(&json!({
        "jsonrpc": "2.0", "method": "textDocument/didChange",
        "params": {"textDocument": {"uri": uri}, "contentChanges": [{"text": final_good}]}
    })));
    burst.extend_from_slice(&frame(&json!({
        "jsonrpc": "2.0", "id": 2, "method": "textDocument/hover",
        "params": {"textDocument": {"uri": uri}, "position": {"line": 0, "character": 38}}
    })));
    burst.extend_from_slice(&frame(&json!({
        "jsonrpc": "2.0", "id": 3, "method": "shutdown"
    })));
    burst.extend_from_slice(&frame(&json!({"jsonrpc": "2.0", "method": "exit"})));
    stdin.write_all(&burst).unwrap();
    stdin.flush().unwrap();
    drop(stdin);

    let mut diag_notifs = Vec::new();
    let mut hover_resp = None;
    let mut shutdown_resp = None;
    while let Some(msg) = try_read_frame(&mut stdout) {
        if msg.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics") {
            diag_notifs.push(msg);
        } else if msg.get("id") == Some(&json!(2)) {
            hover_resp = Some(msg);
        } else if msg.get("id") == Some(&json!(3)) {
            shutdown_resp = Some(msg);
        }
    }

    assert!(
        !diag_notifs.is_empty() && diag_notifs.len() < 20,
        "la rafale de 20 didChange aurait dû être coalescée (reçu {} notifications)",
        diag_notifs.len()
    );
    let last_diags = diag_notifs.last().unwrap()["params"]["diagnostics"]
        .as_array()
        .unwrap();
    assert!(
        last_diags.is_empty(),
        "les diagnostics finaux doivent refléter la dernière version valide : {last_diags:?}"
    );
    let hover = hover_resp.expect("réponse hover attendue");
    assert!(
        hover["result"]["contents"]["value"]
            .as_str()
            .unwrap_or("")
            .contains("reponse"),
        "hover sur la version finale : {hover}"
    );
    assert!(shutdown_resp.is_some(), "réponse shutdown attendue");

    let status = child.wait().unwrap();
    assert!(status.success(), "sortie propre attendue : {status:?}");
    let mut stderr = String::new();
    stderr_pipe.read_to_string(&mut stderr).unwrap();
    assert!(stderr.is_empty(), "stderr inattendu : {stderr}");
}
