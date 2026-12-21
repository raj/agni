//! Tests du pilote `agnic` (ligne de commande) : niveau -O, chemin de sortie,
//! fichiers temporaires, cache du runtime, statut de sortie par signal.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

const AGNIC: &str = env!("CARGO_BIN_EXE_agnic");
const TARGET_TMPDIR: &str = env!("CARGO_TARGET_TMPDIR");

const HELLO: &str = "karyam mukhyam() -> purnanka { mudraya(\"namaste\\n\"); pratigaccha 0; }\n";

/// Répertoire de travail unique pour un test (supprimé à la fin).
struct Work(PathBuf);

impl Work {
    fn new(tag: &str) -> Work {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p =
            Path::new(TARGET_TMPDIR).join(format!("cli-{}-{}-{}", tag, std::process::id(), nanos));
        fs::create_dir_all(&p).unwrap();
        Work(p)
    }
    fn path(&self) -> &Path {
        &self.0
    }
    fn write(&self, name: &str, content: &str) -> PathBuf {
        let p = self.0.join(name);
        fs::write(&p, content).unwrap();
        p
    }
    /// Commande agnic exécutée dans ce répertoire, avec TMPDIR et cache privés.
    fn agnic(&self) -> Command {
        let tmp = self.0.join("tmp");
        fs::create_dir_all(&tmp).unwrap();
        let mut c = Command::new(AGNIC);
        c.current_dir(&self.0)
            .env("TMPDIR", &tmp)
            .env("XDG_CACHE_HOME", self.0.join("cache"))
            .env_remove("AGNI_NO_CACHE")
            .env_remove("AGNI_LLC");
        c
    }
    fn tmp_entries(&self) -> Vec<String> {
        fs::read_dir(self.0.join("tmp"))
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text(o: &Output) -> String {
    format!(
        "status={:?}\nstdout:\n{}\nstderr:\n{}",
        o.status,
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn invalid_opt_level_is_rejected() {
    let w = Work::new("opt");
    let src = w.write("p.ag", HELLO);
    for bad in ["7", "fast", "x"] {
        let o = w
            .agnic()
            .args(["compile", "-O", bad])
            .arg(&src)
            .output()
            .unwrap();
        assert!(!o.status.success(), "-O {} accepté :\n{}", bad, text(&o));
        assert!(
            String::from_utf8_lossy(&o.stderr).contains("invalide"),
            "{}",
            text(&o)
        );
    }
    assert!(!w.path().join("p").exists());
    // `s` et `z` sont valides (llc en -O2, runtime en -Os).
    for good in ["0", "1", "2", "3", "s", "z"] {
        let out = w.path().join(format!("p{}", good));
        let o = w
            .agnic()
            .args(["compile", "-O", good])
            .arg(&src)
            .arg("-o")
            .arg(&out)
            .output()
            .unwrap();
        assert!(o.status.success(), "-O {} :\n{}", good, text(&o));
        let r = Command::new(&out).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&r.stdout), "namaste\n");
    }
}

#[test]
fn source_without_extension_is_never_overwritten() {
    let w = Work::new("noext");
    let src = w.write("prog", HELLO);

    let o = w.agnic().args(["compile", "prog"]).output().unwrap();
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(fs::read_to_string(&src).unwrap(), HELLO, "source écrasée !");
    let r = Command::new(w.path().join("prog.out")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&r.stdout), "namaste\n");

    for out in ["prog", "./prog"] {
        let o = w
            .agnic()
            .args(["compile", "prog", "-o", out])
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(1), "{}", text(&o));
        assert!(
            String::from_utf8_lossy(&o.stderr).contains("source"),
            "{}",
            text(&o)
        );
        assert_eq!(fs::read_to_string(&src).unwrap(), HELLO, "source écrasée !");
    }
    // Chemin absolu vers la source : refusé aussi.
    let o = w
        .agnic()
        .args(["compile", "prog", "-o"])
        .arg(&src)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert_eq!(fs::read_to_string(&src).unwrap(), HELLO);
}

#[test]
fn emit_llvm_writes_ir_next_to_binary() {
    let w = Work::new("emit");
    w.write("p.ag", HELLO);
    fs::create_dir_all(w.path().join("out")).unwrap();
    let o = w
        .agnic()
        .args(["compile", "p.ag", "--emit-llvm", "-o", "out/bin"])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o));
    let ll = fs::read_to_string(w.path().join("out/bin.ll")).expect("out/bin.ll absent");
    assert!(ll.contains("define"), "{}", ll);
    assert!(w.path().join("out/bin").exists());
    // Pas de .o ni de .ll laissés ailleurs ; répertoire temporaire nettoyé.
    assert!(!w.path().join("out/bin.o").exists());
    assert!(!w.path().join("p.ll").exists());
    assert!(w.tmp_entries().is_empty(), "{:?}", w.tmp_entries());
}

#[test]
fn temporary_files_are_removed_on_success_and_failure() {
    let w = Work::new("tmp");
    let ok = w.write("ok.ag", HELLO);
    let bad = w.write(
        "bad.ag",
        "karyam mukhyam() -> purnanka { pratigaccha y; }\n",
    );

    let o = w.agnic().arg("run").arg(&ok).output().unwrap();
    assert!(o.status.success(), "{}", text(&o));
    assert!(
        w.tmp_entries().is_empty(),
        "après run : {:?}",
        w.tmp_entries()
    );

    let o = w.agnic().arg("run").arg(&bad).output().unwrap();
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(
        w.tmp_entries().is_empty(),
        "après erreur de typage : {:?}",
        w.tmp_entries()
    );

    // Échec de llc : le répertoire temporaire est quand même supprimé.
    // (AGNI_NO_CACHE : sinon le binaire déjà caché serait réutilisé.)
    let o = w
        .agnic()
        .arg("run")
        .arg(&ok)
        .env("AGNI_LLC", "/bin/false")
        .env("AGNI_NO_CACHE", "1")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("llc"),
        "{}",
        text(&o)
    );
    assert!(
        w.tmp_entries().is_empty(),
        "après échec de llc : {:?}",
        w.tmp_entries()
    );

    // AGNI_LLC invalide : message explicite.
    let o = w
        .agnic()
        .arg("run")
        .arg(&ok)
        .env("AGNI_LLC", w.path().join("absent"))
        .env("AGNI_NO_CACHE", "1")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("AGNI_LLC"),
        "{}",
        text(&o)
    );
}

#[test]
fn run_prints_only_program_output_on_stdout() {
    let w = Work::new("stdout");
    let src = w.write(
        "p.ag",
        "karyam mukhyam() -> purnanka { mudraya(\"a\\nb\\n\"); pratigaccha 7; }\n",
    );
    let o = w.agnic().arg("run").arg(&src).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout), "a\nb\n", "{}", text(&o));
    assert_eq!(o.status.code(), Some(7));
}

#[test]
fn run_jit_executes_program() {
    // JIT (P3) : nécessite lli + clang + llvm-link ; sinon on saute le test.
    let has_lli = ["lli", "lli-21"].iter().any(|name| {
        std::env::var_os("PATH")
            .map(|paths| {
                std::env::split_paths(&paths).any(|d| {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let p = d.join(name);
                        p.is_file()
                            && fs::metadata(&p)
                                .map(|m| m.permissions().mode() & 0o111 != 0)
                                .unwrap_or(false)
                    }
                    #[cfg(not(unix))]
                    {
                        d.join(name).is_file()
                    }
                })
            })
            .unwrap_or(false)
    });
    if !has_lli {
        return;
    }
    let w = Work::new("jit");
    let src = w.write("p.ag", HELLO);
    let o = w.agnic().args(["run", "--jit"]).arg(&src).output().unwrap();
    // Environnement : une toolchain LLVM récente peut abaisser le TLS du
    // runtime en TLS émulé Mach-O, dont le symbole (`___emutls_get_address`)
    // n'est pas résoluble par tous les JIT — saut, comme pour l'absence
    // d'lli. Tout autre échec reste un échec.
    if String::from_utf8_lossy(&o.stderr).contains("emutls") {
        eprintln!("sauté : le JIT de cette toolchain ne résout pas le TLS émulé");
        return;
    }
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "namaste\n",
        "{}",
        text(&o)
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
}

#[test]
fn runtime_object_is_cached() {
    let w = Work::new("cache");
    let src = w.write("p.ag", HELLO);
    let cache = w.path().join("cache").join("agni");

    let o = w
        .agnic()
        .arg("run")
        .arg(&src)
        .env("AGNI_NO_CACHE", "1")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o));
    assert!(
        !cache.exists(),
        "AGNI_NO_CACHE=1 ne doit pas peupler le cache"
    );

    let o = w.agnic().arg("run").arg(&src).output().unwrap();
    assert!(o.status.success(), "{}", text(&o));
    let objs: Vec<_> = fs::read_dir(&cache)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("runtime-"))
        .collect();
    assert_eq!(objs.len(), 1, "{:?}", objs);
    let name = objs[0].file_name().to_string_lossy().into_owned();
    assert!(
        name.starts_with("runtime-") && name.ends_with(".o"),
        "{}",
        name
    );

    // Deuxième exécution : réutilise le même objet runtime (pas de nouveau
    // fichier runtime ; le binaire de run est lui-même mis en cache P3).
    let o = w.agnic().arg("run").arg(&src).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout), "namaste\n");
    assert_eq!(
        fs::read_dir(&cache)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("runtime-"))
            .count(),
        1
    );

    // Cache inutilisable (XDG_CACHE_HOME pointe vers un fichier) : repli.
    let file = w.write("pas_un_dossier", "x");
    let o = w
        .agnic()
        .arg("run")
        .arg(&src)
        .env("XDG_CACHE_HOME", &file)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "namaste\n");
}

#[cfg(unix)]
#[test]
fn run_reports_death_by_signal() {
    let w = Work::new("signal");
    // Mort par signal, hors de la pile d'appels : `raise(SIGTERM)` par FFI.
    // (Le débordement de pile, qui servait de cas, est maintenant un message
    // Agni propre : voir `run_reports_stack_overflow_as_a_panic`.)
    let src = w.write(
        "signal.ag",
        "extern fn raise(sig: purnanka) -> purnanka;\n\
         karyam mukhyam() -> purnanka { mana r = raise(15); mudraya(\"%ld\n\", r); pratigaccha 0; }\n",
    );
    let o = w.agnic().arg("run").arg(&src).output().unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(128 + 15), "{}", text(&o));
    assert!(
        stderr.contains("signal 15") && stderr.contains("SIGTERM"),
        "{}",
        text(&o)
    );
}

/// Revue du 13/12 (B2) — un débordement de la pile d'appels (récursion
/// infinie) se termine par un message Agni et le code 1 : plus de SIGSEGV
/// brut ni d'image mémoire. Soustraction : pas d'élimination de récursion
/// par accumulateur dans l'optimiseur.
#[cfg(target_os = "linux")]
#[test]
fn run_reports_stack_overflow_as_a_panic() {
    let w = Work::new("stack_overflow");
    let src = w.write(
        "seg.ag",
        "karyam r(n: purnanka) -> purnanka { pratigaccha r(n + 1) - n; }\n\
         karyam mukhyam() -> purnanka { mudraya(\"%ld\n\", r(0)); pratigaccha 0; }\n",
    );
    let o = w.agnic().arg("run").arg(&src).output().unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(
        stderr.contains("Dépassement de la pile d'appels"),
        "{}",
        text(&o)
    );
    assert!(!stderr.contains("SIGSEGV"), "{}", text(&o));
}

#[cfg(target_os = "linux")]
#[test]
fn run_panic_prints_backtrace() {
    let w = Work::new("backtrace");
    let src = w.write(
        "panic.ag",
        "karyam boom(x: purnanka) -> purnanka { pratigaccha 10 / x; }\n\
         karyam mukhyam() -> purnanka { pratigaccha boom(0); }\n",
    );
    // Mode par défaut (-O2, sans --debug) : aucun marqueur de trace Agni —
    // un appel externe par instruction ralentissait les benchmarks de
    // 1,4× à 2,9×. La trace native reste émise à la panique.
    let o = w.agnic().arg("run").arg(&src).output().unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(stderr.contains("Agni Panic"), "{}", text(&o));
    assert!(
        !stderr.contains("Trace Agni"),
        "la trace par cadre Agni n'est émise qu'en mode debug :\n{}",
        text(&o)
    );
    assert!(
        stderr.contains("Stack trace"),
        "trace de pile attendue :\n{}",
        text(&o)
    );
}

#[cfg(target_os = "linux")]
#[test]
fn run_debug_prints_agni_frames() {
    let w = Work::new("frames");
    let stderr = |o: &std::process::Output| String::from_utf8_lossy(&o.stderr).into_owned();
    // Chaque cadre : fonction et position Agni.
    let src = w.write(
        "panic.ag",
        "karyam boom(x: purnanka) -> purnanka { pratigaccha 10 / x; }\n\
         karyam mukhyam() -> purnanka { pratigaccha boom(0); }\n",
    );
    let o = w
        .agnic()
        .args(["run", "--debug"])
        .arg(&src)
        .output()
        .unwrap();
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(
        err.contains("#0 agni_f.boom (") && err.contains(":1:"),
        "cadre fautif avec sa position attendu :\n{err}"
    );
    assert!(err.contains("#1 main ("), "cadre appelant attendu :\n{err}");
    // Deux instances d'un générique partagent la même position source :
    // chacune porte son marqueur (pas de déduplication inter-fonctions).
    let mono = w.write(
        "mono.ag",
        r#"karyam div0<T>(x: T) -> T {
    pratigaccha x / 0;
}
karyam mukhyam() -> purnanka {
    mana b: i32 = 10;
    mudraya("%d\n", div0(b));
    pratigaccha 0;
}
"#,
    );
    let o = w
        .agnic()
        .args(["run", "--debug"])
        .arg(&mono)
        .output()
        .unwrap();
    let err = stderr(&o);
    assert!(
        err.contains("div0") && err.contains(":2:"),
        "position Agni de l'instance i32 attendue :\n{err}"
    );
    assert!(
        !err.contains("position inconnue"),
        "un marqueur manque dans une fonction monomorphisée :\n{err}"
    );
    // Récursion plus profonde que la pile fantôme (1024 cadres) : au retour,
    // les pop surnuméraires ne doivent pas vider les cadres encore vivants.
    let deep = w.write(
        "deep.ag",
        r#"recursive karyam prof(n: purnanka) -> purnanka {
    yadi (n == 0) { pratigaccha 0; }
    mana r = prof(n - 1);
    pratigaccha r;
}
karyam mukhyam() -> purnanka {
    mana r = prof(1500);
    mudraya("%ld\n", r);
    mudraya("%ld\n", 10 / r);
    pratigaccha 0;
}
"#,
    );
    let o = w
        .agnic()
        .args(["run", "--debug"])
        .arg(&deep)
        .output()
        .unwrap();
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(
        err.contains("Trace Agni (1 cadre(s))") && err.contains("#0 main ("),
        "le cadre de main doit survivre au retour d'une récursion profonde :\n{err}"
    );
}

/// `agnic check` affiche fichier:ligne:colonne et un extrait du code souligné.
#[test]
fn check_prints_source_excerpts() {
    let work = Work::new("diag");
    let src = work.write(
        "faux.ag",
        "karyam mukhyam() -> purnanka {\n    mana x: u8 = 300 ;\n    pratigaccha 0 ;\n}\n",
    );
    let out = work
        .agnic()
        .arg("check")
        .arg(&src)
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr.contains("faux.ag:2:18"), "{stderr}");
    assert!(stderr.contains("^^^"), "{stderr}");
    assert!(stderr.contains("hors limites"), "{stderr}");
}

/// `agnic run prog.ag -- args` transmet les arguments au programme ; `args()`
/// les rend, précédés du chemin de l'exécutable.
#[test]
fn run_forwards_arguments_after_separator() {
    let work = Work::new("args");
    let program = concat!(
        "karyam mukhyam() -> purnanka {\n",
        "    mana a = args() ;\n",
        "    parivartya i = 1 ;\n",
        "    yavat (i < a.dairghyam()) { mudraya(\"[%ld] %s\\n\", i, a[i]) ; i = i + 1 ; }\n",
        "    pratigaccha a.dairghyam() - 1 ;\n",
        "}\n",
    );
    let src = work.write("args.ag", program);
    let out = work
        .agnic()
        .arg("run")
        .arg(&src)
        .arg("--")
        .arg("alpha")
        .arg("deux mots")
        .arg("--pas-une-option")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(3),
        "stderr : {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(stdout, "[1] alpha\n[2] deux mots\n[3] --pas-une-option\n");
}

/// `agnic toolchain` liste llc, gcc et la stdlib ; code 1 si un outil manque.
#[test]
fn toolchain_reports_llc_gcc_and_stdlib() {
    let work = Work::new("toolchain");
    let out = work.agnic().arg("toolchain").output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr : {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains("llc") && stdout.contains("gcc") && stdout.contains("stdlib"),
        "{stdout}"
    );

    let out = work
        .agnic()
        .arg("toolchain")
        .env("AGNI_LLC", "/nimporte/ou/llc")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("introuvable"));
}

#[test]
fn lsp_server_full_session() {
    // Spawn `agnic lsp`, session framée complète : initialize → didOpen
    // (source invalide : diagnostics réels) → didChange (corrigée) →
    // hover → shutdown → exit (code 0).
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    let w = Work::new("lsp");
    let mut child = Command::new(AGNIC)
        .arg("lsp")
        .current_dir(w.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    fn frame(v: &serde_json::Value) -> Vec<u8> {
        let body = v.to_string();
        format!("Content-Length: {}\r\n\r\n{}", body.len(), body).into_bytes()
    }
    fn read_frame(stdout: &mut impl Read) -> serde_json::Value {
        let mut len = 0usize;
        let mut byte = [0u8; 1];
        // En-tête jusqu'à la ligne vide.
        let mut header = Vec::new();
        while !header.ends_with(b"\r\n\r\n") {
            stdout.read_exact(&mut byte).unwrap();
            header.push(byte[0]);
        }
        let text = String::from_utf8(header).unwrap();
        for line in text.lines() {
            if let Some((name, value)) = line.split_once(':')
                && name.trim().eq_ignore_ascii_case("Content-Length")
            {
                len = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0u8; len];
        stdout.read_exact(&mut body).unwrap();
        serde_json::from_slice(&body).unwrap()
    }
    let uri = "file:///tmp/opencode/lsp_cli.ag";
    let bad = "karyam mukhyam() -> purnanka { mana x: purnanka = \"hi\"; pratigaccha 0; }";
    let good = "karyam mukhyam() -> purnanka { mana x: purnanka = 1; pratigaccha x; }";
    for msg in [
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
        serde_json::json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}),
        serde_json::json!({"jsonrpc": "2.0", "method": "textDocument/didOpen",
            "params": {"textDocument": {"uri": uri, "text": bad}}}),
    ] {
        stdin.write_all(&frame(&msg)).unwrap();
        stdin.flush().unwrap();
    }
    let init = read_frame(&mut stdout);
    assert_eq!(init["id"], 1, "{init}");
    assert_eq!(init["result"]["capabilities"]["hoverProvider"], true);
    let diag = read_frame(&mut stdout);
    assert_eq!(diag["method"], "textDocument/publishDiagnostics", "{diag}");
    let diagnostics = diag["params"]["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{diag}");
    assert!(
        diagnostics[0]["message"]
            .as_str()
            .unwrap()
            .contains("Incohérence"),
        "{diag}"
    );
    // Correction du document puis hover sur le mot-clé.
    stdin
        .write_all(&frame(
            &serde_json::json!({"jsonrpc": "2.0", "method": "textDocument/didChange",
            "params": {"textDocument": {"uri": uri},
                       "contentChanges": [{"text": good}]}}),
        ))
        .unwrap();
    stdin.flush().unwrap();
    let diag = read_frame(&mut stdout);
    assert_eq!(
        diag["params"]["diagnostics"].as_array().unwrap().len(),
        0,
        "{diag}"
    );
    stdin
        .write_all(&frame(
            &serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "textDocument/hover",
            "params": {"textDocument": {"uri": uri},
                       "position": {"line": 0, "character": 2}}}),
        ))
        .unwrap();
    stdin.flush().unwrap();
    let hover = read_frame(&mut stdout);
    assert_eq!(hover["id"], 2, "{hover}");
    assert!(
        hover["result"]["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("fonction"),
        "{hover}"
    );
    for msg in [
        serde_json::json!({"jsonrpc": "2.0", "id": 3, "method": "shutdown"}),
        serde_json::json!({"jsonrpc": "2.0", "method": "exit"}),
    ] {
        stdin.write_all(&frame(&msg)).unwrap();
        stdin.flush().unwrap();
    }
    let shutdown = read_frame(&mut stdout);
    assert_eq!(shutdown["id"], 3, "{shutdown}");
    assert!(shutdown["result"].is_null(), "{shutdown}");
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "code de sortie LSP : {status:?}");
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(stderr.is_empty(), "stderr du serveur LSP : {stderr}");
}

#[test]
fn format_rewrites_and_check_mode() {
    let w = Work::new("format");
    let src = w.write(
        "messy.ag",
        "karyam mukhyam() -> purnanka {\nif satyam {\nmudraya(\"%ld\\n\", 1);\n}\npratigaccha 0;\n}\n",
    );
    // --check échoue avant formatage.
    let out = w
        .agnic()
        .args(["format", "--check"])
        .arg(&src)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    // Formatage sur place.
    let out = w.agnic().arg("format").arg(&src).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let formatted = fs::read_to_string(&src).unwrap();
    assert_eq!(
        formatted,
        "karyam mukhyam() -> purnanka {\n  if satyam {\n    mudraya(\"%ld\\n\", 1);\n  }\n  pratigaccha 0;\n}\n"
    );
    // --check passe après, et le formatage est idempotent.
    let out = w
        .agnic()
        .args(["format", "--check"])
        .arg(&src)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let out = w.agnic().arg("format").arg(&src).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(fs::read_to_string(&src).unwrap(), formatted);
}

/// Copie un dossier (fichiers et sous-dossiers) vers `dst`.
fn copy_tree(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        let to = dst.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_tree(&path, &to);
        } else {
            fs::copy(&path, &to).unwrap();
        }
    }
}

/// Le formateur ne doit jamais changer le verdict de compilation d'un
/// programme : sur tout le corpus (exemples, programmes de test), formater
/// puis revérifier rend le même verdict qu'avant formatage, et le formatage
/// est idempotent. La stdlib et le serveur LSP sont couverts par une copie
/// formatée de `std/` et de `lsp/mukhyam.ag`.
///
/// Un reflow intra-ligne heuristique avait cassé 5 programmes valides du
/// dépôt (`as!`, marques combinantes) sans qu'aucun test ne le voie.
#[test]
fn format_never_changes_compile_verdicts() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let work = Work::new("format_corpus");

    let mut files: Vec<(PathBuf, PathBuf)> = Vec::new();
    for dir in [
        "examples",
        "tests/programs/run",
        "tests/programs/fail",
        "tests/programs/panic",
        "tests/programs/debug_panic",
    ] {
        let base = root.join(dir);
        if !base.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&base).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "ag") {
                files.push((path, base.clone()));
            }
        }
    }
    assert!(files.len() > 250, "corpus introuvable : {}", files.len());

    let chunks: Vec<Vec<(PathBuf, PathBuf)>> = files.chunks(16).map(<[_]>::to_vec).collect();
    std::thread::scope(|scope| {
        for chunk in &chunks {
            scope.spawn(move || {
                for (path, dir) in chunk {
                    let src = fs::read_to_string(path).unwrap();
                    let name = path.to_string_lossy().into_owned();
                    let before = agni::compiler::frontend_str(&src, &name, Some(dir.clone()));
                    let formatted = agni::format::format_source(&src);
                    let after = agni::compiler::frontend_str(&formatted, &name, Some(dir.clone()));
                    assert_eq!(
                        before.is_ok(),
                        after.is_ok(),
                        "le formatage change le verdict de {}",
                        path.display()
                    );
                    assert_eq!(
                        agni::format::format_source(&formatted),
                        formatted,
                        "formatage non idempotent sur {}",
                        path.display()
                    );
                }
            });
        }
    });

    // Stdlib formatée : un programme qui importe tout `std/mula.ag` doit
    // encore passer la vérification avec cette copie.
    let std_copy = work.path().join("std");
    copy_tree(&root.join("std"), &std_copy);
    for entry in fs::read_dir(&std_copy).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "ag") {
            let src = fs::read_to_string(&path).unwrap();
            fs::write(&path, agni::format::format_source(&src)).unwrap();
        }
    }
    let driver = work.write(
        "driver.ag",
        "aayaata \"std/mula.ag\";\nkaryam mukhyam() -> purnanka { pratigaccha 0; }\n",
    );
    let out = work
        .agnic()
        .arg("check")
        .arg(&driver)
        .env("AGNI_STD_DIR", &std_copy)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "la stdlib formatée est invalide :\n{}",
        text(&out)
    );

    let lsp = work.write(
        "lsp_mukhyam.ag",
        &agni::format::format_source(&fs::read_to_string(root.join("lsp/mukhyam.ag")).unwrap()),
    );
    let out = work.agnic().arg("check").arg(&lsp).output().unwrap();
    assert!(
        out.status.success(),
        "le serveur LSP formaté est invalide :\n{}",
        text(&out)
    );
}

#[test]
fn fetch_installs_from_local_registry() {
    let w = Work::new("fetch");
    let registry = w.path().join("registry");
    let proj = w.path().join("proj");
    fs::create_dir_all(registry.join("verlib")).unwrap();
    fs::create_dir_all(&proj).unwrap();
    fs::write(
        registry.join("verlib/gfx.ag"),
        "karyam gfx_valeur() -> purnanka { pratigaccha 42; }\n",
    )
    .unwrap();
    let main = proj.join("main.ag");
    fs::write(
        &main,
        "aayaata gfx from \"verlib@v1\";\nkaryam mukhyam() -> purnanka {\n    mudraya(\"%ld\\n\", gfx_valeur());\n    pratigaccha 0;\n}\n",
    )
    .unwrap();
    // Sans fetch, la résolution directe échoue (pas de verlib/ local).
    let out = w.agnic().arg("run").arg(&main).output().unwrap();
    assert!(!out.status.success(), "avant fetch : {}", text(&out));
    // Fetch depuis le registre local.
    let out = w
        .agnic()
        .env("AGNI_PACKAGES_DIR", &registry)
        .args(["fetch"])
        .arg(&main)
        .output()
        .unwrap();
    assert!(out.status.success(), "fetch : {}", text(&out));
    assert!(String::from_utf8_lossy(&out.stdout).contains("verlib@v1"));
    assert!(
        proj.join(format!(
            ".agni-packages/{}@v1/gfx.ag",
            agni::fetch::sanitized_package_name("verlib")
        ))
        .is_file()
    );
    // Le programme résout maintenant le paquet installé.
    let out = w.agnic().arg("run").arg(&main).output().unwrap();
    assert!(out.status.success(), "après fetch : {}", text(&out));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "42");
    // Paquet absent du registre : erreur claire, code 1.
    fs::write(
        proj.join("bad.ag"),
        "aayaata inconnu from \"absentpkg@v9\";\nkaryam mukhyam() -> purnanka { pratigaccha 0; }\n",
    )
    .unwrap();
    let out = w
        .agnic()
        .env("AGNI_PACKAGES_DIR", &registry)
        .args(["fetch"])
        .arg(proj.join("bad.ag"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(text(&out).contains("paquet introuvable"), "{}", text(&out));
}

/// Revue §4 — une bibliothèque partagée initialise ses globales par un
/// constructeur `llvm.global_ctors` (aucun `main` ne le ferait).
#[test]
fn shared_library_registers_global_initializers() {
    let w = Work::new("shared_ctor");
    let src = w.write(
        "sh.ag",
        "global parivartya g: purnanka = 42;\n\
         export karyam get_g() -> purnanka { pratigaccha g; }\n",
    );
    let lib = w.path().join("libsh.so");
    let out = w
        .agnic()
        .args(["compile", "--shared", "--emit-llvm", "-o"])
        .arg(&lib)
        .arg(&src)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let ll = fs::read_to_string(w.path().join("libsh.ll"))
        .or_else(|_| fs::read_to_string(w.path().join("libsh.so.ll")))
        .unwrap_or_default();
    // L'IR publié est celui que consomme `llc`, après `opt` : le corps du
    // constructeur peut être réécrit (inline, `tail call`), on n'asserte
    // donc que les noms stables du constructeur et de l'enregistrement.
    assert!(
        ll.contains("@llvm.global_ctors"),
        "constructeur absent :\n{ll}"
    );
    assert!(
        ll.contains("@agni_ctor") && ll.contains("@agni_register_global"),
        "initialiseurs de globales absents du constructeur :\n{ll}"
    );
}

/// Revue du 13/12 (M6) — une fonction `export` appelée depuis un thread de
/// l'hôte C (que ni `main` ni le constructeur de la bibliothèque n'a vus)
/// initialise le runtime pour ce thread : les globales y sont initialisées
/// (et restent propres à chaque thread, par modèle). Un pilote C charge la
/// bibliothèque et l'appelle depuis deux threads.
#[test]
fn shared_library_export_sees_globals_from_foreign_threads() {
    let w = Work::new("shared_foreign_thread");
    let src = w.write(
        "sh.ag",
        "global parivartya g: purnanka = 42;\n\
         export karyam get_g() -> purnanka { pratigaccha g; }\n\
         export karyam set_g(v: purnanka) -> purnanka { g = v; pratigaccha g; }\n",
    );
    let libname = if cfg!(target_os = "macos") {
        "libsh.dylib"
    } else {
        "libsh.so"
    };
    let lib = w.path().join(libname);
    let out = w
        .agnic()
        .args(["compile", "--shared", "-o"])
        .arg(&lib)
        .arg(&src)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let host_c = w.write(
        "host.c",
        r#"
#include <dlfcn.h>
#include <pthread.h>
#include <stdio.h>
typedef long long (*get_fn)(void);
typedef long long (*set_fn)(long long);
static get_fn get_g;
static set_fn set_g;
static long long before, set, after;
static void* worker(void* unused) {
    (void)unused;
    before = get_g();
    set = set_g(7);
    after = get_g();
    return NULL;
}
int main(void) {
    void* h = dlopen("./LIBNAME", RTLD_NOW);
    if (!h) { fprintf(stderr, "dlopen : %s\n", dlerror()); return 2; }
    get_g = (get_fn)dlsym(h, "get_g");
    set_g = (set_fn)dlsym(h, "set_g");
    if (!get_g || !set_g) { fprintf(stderr, "dlsym\n"); return 2; }
    long long main_before = get_g();
    pthread_t t;
    if (pthread_create(&t, NULL, worker, NULL) != 0) { fprintf(stderr, "pthread_create\n"); return 2; }
    pthread_join(t, NULL);
    printf("main=%lld other=%lld other_set=%lld other_after=%lld main_after=%lld\n",
           main_before, before, set, after, get_g());
    return 0;
}
"#
        .replace("LIBNAME", libname).as_str(),
    );
    let host = w.path().join("host");
    let out = Command::new("gcc")
        .arg("-o")
        .arg(&host)
        .arg(&host_c)
        .args(["-ldl", "-lpthread"])
        .output()
        .unwrap();
    assert!(out.status.success(), "gcc : {}", text(&out));
    let out = Command::new(&host).current_dir(w.path()).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "main=42 other=42 other_set=7 other_after=7 main_after=42"
    );
}

/// PLAN_CORR_PILE_PAR_APPEL (revue) — le sommet d'entrée d'une fonction
/// `export` est lu APRÈS son prologue : sur un thread de l'hôte neuf, le
/// prologue lance `agni_init()`, donc les initialiseurs de globales du
/// thread. Une globale allouée (श्रेणी) doit survivre au retour d'une
/// fonction `export` propre non-DS, dont l'épilogue rend la pile commune
/// au sommet d'entrée. Avant la correction : lu avant `agni_init`, le
/// sommet valait 0 et l'épilogue libérait la globale au premier retour.
#[test]
fn shared_library_export_epilogue_keeps_thread_globals() {
    let w = Work::new("shared_epilogue_thread_globals");
    let src = w.write(
        "sh.ag",
        "global parivartya tab: shreni[purnanka] = [11, 22, 33];\n\
         export karyam alloc_read() -> purnanka {\n\
         \x20   mana s = vakya_sankhya(7);\n\
         \x20   pratigaccha tab[0] * 1000 + tab[2];\n\
         }\n",
    );
    let libname = if cfg!(target_os = "macos") {
        "libsh.dylib"
    } else {
        "libsh.so"
    };
    let lib = w.path().join(libname);
    let out = w
        .agnic()
        .args(["compile", "--shared", "-o"])
        .arg(&lib)
        .arg(&src)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let host_c = w.write(
        "host.c",
        r#"
#include <dlfcn.h>
#include <pthread.h>
#include <stdio.h>
typedef long long (*fn)(void);
static fn f;
static long long r1, r2, r3;
static void* worker(void* unused) {
    (void)unused;
    r1 = f();
    r2 = f();
    r3 = f();
    return NULL;
}
int main(void) {
    void* h = dlopen("./LIBNAME", RTLD_NOW);
    if (!h) { fprintf(stderr, "dlopen : %s\n", dlerror()); return 2; }
    f = (fn)dlsym(h, "alloc_read");
    if (!f) { fprintf(stderr, "dlsym\n"); return 2; }
    pthread_t t;
    if (pthread_create(&t, NULL, worker, NULL) != 0) { fprintf(stderr, "pthread_create\n"); return 2; }
    pthread_join(t, NULL);
    printf("%lld %lld %lld\n", r1, r2, r3);
    return 0;
}
"#
        .replace("LIBNAME", libname).as_str(),
    );
    let host = w.path().join("host");
    let out = Command::new("gcc")
        .arg("-o")
        .arg(&host)
        .arg(&host_c)
        .args(["-ldl", "-lpthread"])
        .output()
        .unwrap();
    assert!(out.status.success(), "gcc : {}", text(&out));
    let out = Command::new(&host).current_dir(w.path()).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "11033 11033 11033"
    );
}

/// Revue §5 — le cache de `agnic run` est invalidé par la modification d'un
/// fichier importé hors du dossier du programme (`../lib.ag`), et un fichier
/// absent rend une erreur immédiate (aucun parcours récursif du parent).
#[test]
fn run_cache_invalidates_on_import_change() {
    let w = Work::new("run_cache_import");
    let lib = w.write("lib.ag", "karyam valeur() -> purnanka { pratigaccha 1; }\n");
    let _main = w.write(
        "main.ag",
        "aayaata \"../lib.ag\";\nkaryam mukhyam() -> purnanka { mudraya(\"%ld\\n\", valeur()); pratigaccha 0; }\n",
    );
    // main.ag est dans un sous-dossier pour que `../lib.ag` sorte de son dossier.
    let prog = w.path().join("prog");
    fs::create_dir_all(&prog).unwrap();
    let main = prog.join("main.ag");
    fs::write(&main, "aayaata \"../lib.ag\";\nkaryam mukhyam() -> purnanka { mudraya(\"%ld\\n\", valeur()); pratigaccha 0; }\n").unwrap();
    let run_val = |w: &Work, main: &PathBuf| {
        let out = w.agnic().arg("run").arg(main).output().unwrap();
        assert!(out.status.success(), "{}", text(&out));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    assert_eq!(run_val(&w, &main), "1");
    fs::write(&lib, "karyam valeur() -> purnanka { pratigaccha 2; }\n").unwrap();
    assert_eq!(
        run_val(&w, &main),
        "2",
        "le cache doit voir ../lib.ag modifié"
    );
    // Fichier absent sous un grand dossier : erreur immédiate, pas de scan.
    let missing = w.path().join("inexistant.ag");
    let out = w.agnic().arg("run").arg(&missing).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(text(&out).contains("Impossible de lire"), "{}", text(&out));
}

/// Revue §5 — `agnic fetch` suit les dépendances transitives des paquets
/// installés, ne les installe qu'une fois, et le programme les résout.
#[test]
fn fetch_installs_transitive_dependencies() {
    let w = Work::new("fetch_transitive");
    let registry = w.path().join("registry");
    let proj = w.path().join("proj");
    fs::create_dir_all(registry.join("paquet_b")).unwrap();
    fs::create_dir_all(registry.join("paquet_a")).unwrap();
    fs::create_dir_all(&proj).unwrap();
    fs::write(
        registry.join("paquet_b/b.ag"),
        "karyam val_b() -> purnanka { pratigaccha 5; }\n",
    )
    .unwrap();
    fs::write(
        registry.join("paquet_a/a.ag"),
        "aayaata b from \"paquet_b@v1\";\nkaryam val_a() -> purnanka { pratigaccha val_b() + 1; }\n",
    )
    .unwrap();
    let main = w.write(
        "proj/main.ag",
        "aayaata a from \"paquet_a@v1\";\naayaata a from \"paquet_a@v1\";\n\
         karyam mukhyam() -> purnanka { mudraya(\"%ld\\n\", val_a()); pratigaccha 0; }\n",
    );
    let out = w
        .agnic()
        .env("AGNI_PACKAGES_DIR", &registry)
        .args(["fetch"])
        .arg(&main)
        .output()
        .unwrap();
    assert!(out.status.success(), "fetch transitif : {}", text(&out));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        stdout.matches("paquet_a@v1").count(),
        1,
        "dédupliqué : {stdout}"
    );
    assert!(stdout.contains("paquet_b@v1"), "{stdout}");
    let out = w.agnic().arg("run").arg(&main).output().unwrap();
    assert!(out.status.success(), "run transitif : {}", text(&out));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "6");
}
