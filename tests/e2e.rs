//! Tests de bout en bout : compilent et exécutent de vrais programmes Agni avec
//! le binaire `agnic`.
//!
//! Arborescence `tests/programs/` :
//! - `run/<nom>.ag` + `<nom>.stdout` (sortie attendue exacte), `<nom>.exit`
//!   (code attendu, défaut 0) et `<nom>.stdin` (entrée, défaut vide) facultatifs.
//!   Compilés avec `agnic compile` en -O0 ET en -O2, puis exécutés.
//! - `fail/<nom>.ag` + `<nom>.err` : `agnic check` doit échouer (code 1) et
//!   stderr contenir l'une des sous-chaînes de `.err`.
//! - `panic/<nom>.ag` + `<nom>.err` : le programme compile, s'exécute et sort
//!   avec le code 1 ; stderr contient l'une des sous-chaînes (-O0 et -O2).
//! - `debug_panic/<nom>.ag` + `<nom>.err` : compilé avec `--debug`, le programme
//!   sort avec le code 1 et stderr contient l'une des sous-chaînes. Réservé aux
//!   contrôles du mode debug (débordement signé, conversion `as` avec perte),
//!   qui n'existent pas en release : le même programme doit finir normalement
//!   sans `--debug`.
//! - `examples/<nom>.stdin` : entrée fournie à `examples/<nom>.ag` s'il lit stdin.
//!
//! Fichiers `.err` : chaque ligne non vide est une sous-chaîne acceptée
//! (alternatives : il suffit que l'une apparaisse), comparaison insensible à
//! la casse.
//!
//! Chaque test exécute TOUS ses cas (en parallèle) puis échoue avec un rapport
//! agrégé : nom du programme, niveau d'optimisation, attendu vs obtenu.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const AGNIC: &str = env!("CARGO_BIN_EXE_agnic");
const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");
const TARGET_TMPDIR: &str = env!("CARGO_TARGET_TMPDIR");

/// Niveaux d'optimisation testés pour chaque programme exécuté.
const OPT_LEVELS: &[&str] = &["0", "2"];
/// Délai maximal d'un processus (compilation ou exécution).
const TIMEOUT: Duration = Duration::from_secs(60);

// ---------------------------------------------------------------------------
// Infrastructure
// ---------------------------------------------------------------------------

struct Output {
    code: Option<i32>,
    signal: Option<i32>,
    stdout: String,
    stderr: String,
    timed_out: bool,
}

impl Output {
    fn describe_status(&self) -> String {
        if self.timed_out {
            return format!("délai dépassé ({:?}), processus tué", TIMEOUT);
        }
        match self.code {
            Some(c) => format!("code {}", c),
            None => match self.signal {
                Some(sig) => format!("terminé par le signal {}", sig),
                None => "terminaison anormale".to_string(),
            },
        }
    }
}

/// Lance `cmd` avec `stdin` (vide si None), capture stdout/stderr, tue le
/// processus au-delà de [`TIMEOUT`].
fn run_process(cmd: &mut Command, stdin: Option<&[u8]>) -> Output {
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return Output {
                code: None,
                signal: None,
                stdout: String::new(),
                stderr: format!("impossible de lancer {:?} : {}", cmd.get_program(), e),
                timed_out: false,
            };
        }
    };
    let stdin_thread = stdin.map(|data| {
        let mut pipe = child.stdin.take().unwrap();
        let data = data.to_vec();
        std::thread::spawn(move || {
            let _ = pipe.write_all(&data);
        })
    });
    let mut out_pipe = child.stdout.take().unwrap();
    let mut err_pipe = child.stderr.take().unwrap();
    let out_thread = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = out_pipe.read_to_end(&mut v);
        v
    });
    let err_thread = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = err_pipe.read_to_end(&mut v);
        v
    });

    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if start.elapsed() > TIMEOUT => {
                timed_out = true;
                let _ = child.kill();
                break child.wait().ok();
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => break None,
        }
    };
    if let Some(t) = stdin_thread {
        let _ = t.join();
    }
    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    Output {
        code: status.and_then(|s| s.code()),
        signal: status.and_then(signal_of),
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        timed_out,
    }
}

#[cfg(unix)]
fn signal_of(s: std::process::ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    s.signal()
}

#[cfg(not(unix))]
fn signal_of(_: std::process::ExitStatus) -> Option<i32> {
    None
}

/// Commande `agnic` isolée : cache du runtime dans le répertoire temporaire
/// de cargo (n'utilise pas le cache de l'utilisateur).
fn agnic() -> Command {
    let mut c = Command::new(AGNIC);
    c.env("XDG_CACHE_HOME", Path::new(TARGET_TMPDIR).join("e2e-cache"));
    c
}

/// Répertoire de travail unique, toujours supprimé à la fin, sauf si
/// `AGNI_E2E_KEEP=1` (pour inspecter les binaires produits).
struct WorkDir(PathBuf);

impl WorkDir {
    fn new(tag: &str) -> WorkDir {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p =
            Path::new(TARGET_TMPDIR).join(format!("e2e-{}-{}-{}", tag, std::process::id(), nanos));
        fs::create_dir_all(&p).expect("création du répertoire de travail");
        WorkDir(p)
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        if std::env::var_os("AGNI_E2E_KEEP").is_some_and(|v| v == "1") {
            eprintln!("(AGNI_E2E_KEEP) binaires conservés dans {:?}", self.0);
        } else {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

/// Exécute `f` sur chaque élément en parallèle ; résultats dans l'ordre.
fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(items.len().max(1));
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= items.len() {
                        break;
                    }
                    let r = f(&items[i]);
                    results.lock().unwrap()[i] = Some(r);
                }
            });
        }
    });
    results
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|r| r.unwrap())
        .collect()
}

/// Programmes `.ag` d'un répertoire, triés. Un fichier vide `<nom>.linux` à
/// côté d'un programme le réserve à Linux : le comportement attendu n'y est
/// vérifié que là (ex. détection d'un débordement de la pile d'appels).
fn programs_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("lecture de {:?} : {}", dir, e))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ag"))
        .filter(|p| cfg!(target_os = "linux") || !p.with_extension("linux").exists())
        .collect();
    v.sort();
    v
}

fn programs_dir(kind: &str) -> PathBuf {
    Path::new(MANIFEST_DIR)
        .join("tests")
        .join("programs")
        .join(kind)
}

fn name_of(p: &Path) -> String {
    p.file_stem().unwrap().to_string_lossy().into_owned()
}

fn read_opt(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok()
}

/// Sous-chaînes acceptées (une par ligne non vide).
fn read_alternatives(p: &Path) -> Result<Vec<String>, String> {
    let s = fs::read_to_string(p).map_err(|e| format!("fichier {:?} illisible : {}", p, e))?;
    let alts: Vec<String> = s
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if alts.is_empty() {
        return Err(format!("fichier {:?} vide", p));
    }
    Ok(alts)
}

fn contains_any(haystack: &str, alts: &[String]) -> bool {
    let h = haystack.to_lowercase();
    alts.iter().any(|a| h.contains(&a.to_lowercase()))
}

fn indent(s: &str) -> String {
    const MAX: usize = 3000;
    let s = if s.len() > MAX {
        let mut cut = MAX;
        while !s.is_char_boundary(cut) {
            cut -= 1;
        }
        format!("{}\n… (tronqué, {} octets au total)", &s[..cut], s.len())
    } else {
        s.to_string()
    };
    if s.is_empty() {
        return "    <vide>".to_string();
    }
    s.lines()
        .map(|l| format!("    | {}", l))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Compile `src` en `bin` avec `-O<opt>` ; Err(rapport) en cas d'échec.
fn compile(src: &Path, bin: &Path, opt: &str, debug: bool) -> Result<(), String> {
    let mut cmd = agnic();
    cmd.arg("compile")
        .arg(src)
        .arg("-o")
        .arg(bin)
        .arg("-O")
        .arg(opt);
    if debug {
        cmd.arg("--debug");
    }
    let out = run_process(&mut cmd, None);
    if out.code == Some(0) && bin.exists() {
        Ok(())
    } else {
        Err(format!(
            "compilation échouée ({})\n  stderr :\n{}",
            out.describe_status(),
            indent(&out.stderr)
        ))
    }
}

/// Rapport agrégé : affiche chaque cas, puis panique s'il y a des échecs.
fn report(kind: &str, results: Vec<(String, Vec<String>)>) {
    let total = results.len();
    let mut failures = Vec::new();
    for (name, errs) in &results {
        if errs.is_empty() {
            eprintln!("[{}] ok     {}", kind, name);
        } else {
            eprintln!("[{}] ÉCHEC  {}", kind, name);
            for e in errs {
                failures.push(format!("✗ {}/{} : {}", kind, name, e));
            }
        }
    }
    let failed = results.iter().filter(|(_, e)| !e.is_empty()).count();
    if failed > 0 {
        panic!(
            "\n{} programme(s) en échec sur {} dans tests/programs/{} :\n\n{}\n",
            failed,
            total,
            kind,
            failures.join("\n\n")
        );
    }
    assert!(total > 0, "aucun programme trouvé pour {}", kind);
}

// ---------------------------------------------------------------------------
// Cas
// ---------------------------------------------------------------------------

fn check_run_case(src: &Path, work: &Path) -> Vec<String> {
    let name = name_of(src);
    let mut errs = Vec::new();
    let expected_stdout = match read_opt(&src.with_extension("stdout")) {
        Some(s) => s,
        None => return vec!["fichier .stdout manquant".to_string()],
    };
    let expected_code: i32 = match read_opt(&src.with_extension("exit")) {
        Some(s) => match s.trim().parse() {
            Ok(c) => c,
            Err(_) => return vec![format!("fichier .exit invalide : {:?}", s)],
        },
        None => 0,
    };
    let stdin = fs::read(src.with_extension("stdin")).ok();

    for opt in OPT_LEVELS {
        let bin = work.join(format!("{}-O{}", name, opt));
        if let Err(e) = compile(src, &bin, opt, false) {
            // Un programme du corpus peut lier une bibliothèque optionnelle
            // (ex. SDL3 pour `sdl_helpers`) absente de la machine : c'est un
            // cas de saut, pas un échec — le reste du programme est couvert
            // ailleurs. L'éditeur de liens le signale par « cannot find
            // -lX » (GNU ld) ou « library not found » (ld macOS).
            if missing_library(&e) {
                eprintln!("[run] saut    {} (bibliothèque optionnelle absente)", name);
                return Vec::new();
            }
            errs.push(format!("[-O{}] {}", opt, e));
            continue;
        }
        let out = run_process(
            &mut Command::new(&bin),
            Some(stdin.as_deref().unwrap_or(b"")),
        );
        let mut problems = Vec::new();
        if out.code != Some(expected_code) {
            problems.push(format!(
                "code de sortie : attendu {}, obtenu {}",
                expected_code,
                out.describe_status()
            ));
        }
        if out.stdout != expected_stdout {
            problems.push(format!(
                "stdout différent\n  attendu :\n{}\n  obtenu :\n{}",
                indent(&expected_stdout),
                indent(&out.stdout)
            ));
        }
        if !problems.is_empty() {
            errs.push(format!(
                "[-O{}] {}\n  stderr :\n{}",
                opt,
                problems.join("\n  "),
                indent(&out.stderr)
            ));
        }
    }
    errs
}

fn check_panic_case(src: &Path, work: &Path) -> Vec<String> {
    let name = name_of(src);
    let alts = match read_alternatives(&src.with_extension("err")) {
        Ok(a) => a,
        Err(e) => return vec![e],
    };
    let mut errs = Vec::new();
    for opt in OPT_LEVELS {
        let bin = work.join(format!("{}-O{}", name, opt));
        if let Err(e) = compile(src, &bin, opt, false) {
            errs.push(format!("[-O{}] {}", opt, e));
            continue;
        }
        let out = run_process(&mut Command::new(&bin), None);
        if out.code != Some(1) || !contains_any(&out.stderr, &alts) {
            errs.push(format!(
                "[-O{}] attendu : code 1 et stderr contenant {:?}\n  obtenu : {}\n  stderr :\n{}\n  stdout :\n{}",
                opt,
                alts,
                out.describe_status(),
                indent(&out.stderr),
                indent(&out.stdout)
            ));
        }
    }
    errs
}

/// Le rapport de compilation indique-t-il une bibliothèque de liaison
/// externe introuvable ? `cannot find -lX` (GNU ld) ; `ld: library 'X'
/// not found` (ld macOS, le nom s'intercale entre les deux mots). Dans ce
/// cas le programme du corpus est sauté, pas compté comme échec.
fn missing_library(report: &str) -> bool {
    report.contains("cannot find -l")
        || (report.contains("library") && report.contains("not found"))
}

fn check_fail_case(src: &Path) -> Vec<String> {
    let alts = match read_alternatives(&src.with_extension("err")) {
        Ok(a) => a,
        Err(e) => return vec![e],
    };
    let out = run_process(agnic().arg("check").arg(src), None);
    if out.code == Some(1) && contains_any(&out.stderr, &alts) {
        Vec::new()
    } else {
        vec![format!(
            "attendu : `agnic check` en échec (code 1) avec stderr contenant {:?}\n  obtenu : {}\n  stderr :\n{}",
            alts,
            out.describe_status(),
            indent(&out.stderr)
        )]
    }
}

fn check_example(src: &Path, work: &Path) -> Vec<String> {
    let name = name_of(src);
    let mut errs = Vec::new();
    let check = run_process(agnic().arg("check").arg(src), None);
    if check.code != Some(0) {
        errs.push(format!(
            "`agnic check` en échec ({})\n  stderr :\n{}",
            check.describe_status(),
            indent(&check.stderr)
        ));
        return errs;
    }
    let stdin = fs::read(programs_dir("examples").join(format!("{}.stdin", name))).ok();
    // Séquentiel par exemple : certains écrivent un fichier fixe (/tmp/...).
    for opt in OPT_LEVELS {
        let bin = work.join(format!("{}-O{}", name, opt));
        if let Err(e) = compile(src, &bin, opt, false) {
            errs.push(format!("[-O{}] {}", opt, e));
            continue;
        }
        let out = run_process(
            Command::new(&bin).current_dir(work),
            Some(stdin.as_deref().unwrap_or(b"")),
        );
        if out.code != Some(0) {
            errs.push(format!(
                "[-O{}] attendu : code 0, obtenu {}\n  stderr :\n{}\n  stdout (fin) :\n{}",
                opt,
                out.describe_status(),
                indent(&out.stderr),
                indent(tail(&out.stdout, 1500))
            ));
        }
    }
    errs
}

fn tail(s: &str, n: usize) -> &str {
    if s.len() <= n {
        return s;
    }
    let mut start = s.len() - n;
    while !s.is_char_boundary(start) {
        start += 1;
    }
    &s[start..]
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn run_programs() {
    let work = WorkDir::new("run");
    let progs = programs_in(&programs_dir("run"));
    let results = par_map(&progs, |p| (name_of(p), check_run_case(p, &work.0)));
    report("run", results);
}

/// `debug_panic/` : compilé avec `--debug` (et -O2, pour que les contrôles
/// viennent bien de `--debug` et non de l'absence d'optimisation), le programme
/// doit avorter avec le message attendu ; sans `--debug`, il se termine
/// normalement.
fn check_debug_panic_case(src: &Path, work: &Path) -> Vec<String> {
    let name = name_of(src);
    let alts = match read_alternatives(&src.with_extension("err")) {
        Ok(a) => a,
        Err(e) => return vec![e],
    };
    let mut errs = Vec::new();
    let bin = work.join(format!("{}-debug", name));
    if let Err(e) = compile(src, &bin, "2", true) {
        errs.push(format!("[--debug] {e}"));
        return errs;
    }
    let out = run_process(&mut Command::new(&bin), None);
    if out.code != Some(1) || !contains_any(&out.stderr, &alts) {
        errs.push(format!(
            "[--debug] attendu : code 1 et stderr contenant {:?}\n  obtenu : {}\n  stderr :\n{}\n  stdout :\n{}",
            alts,
            out.describe_status(),
            indent(&out.stderr),
            indent(&out.stdout)
        ));
    }
    let bin = work.join(format!("{}-release", name));
    if let Err(e) = compile(src, &bin, "2", false) {
        errs.push(format!("[-O2] {e}"));
        return errs;
    }
    let out = run_process(&mut Command::new(&bin), None);
    if out.code != Some(0) {
        errs.push(format!(
            "[-O2] attendu : code 0 en release, obtenu : {}\n  stderr :\n{}",
            out.describe_status(),
            indent(&out.stderr)
        ));
    }
    errs
}

#[test]
fn panic_programs() {
    let work = WorkDir::new("panic");
    let progs = programs_in(&programs_dir("panic"));
    let results = par_map(&progs, |p| (name_of(p), check_panic_case(p, &work.0)));
    report("panic", results);
}

#[test]
fn debug_panic_programs() {
    let work = WorkDir::new("debug_panic");
    let progs = programs_in(&programs_dir("debug_panic"));
    assert!(
        !progs.is_empty(),
        "aucun programme dans tests/programs/debug_panic"
    );
    let results = par_map(&progs, |p| (name_of(p), check_debug_panic_case(p, &work.0)));
    report("debug_panic", results);
}

#[test]
fn fail_programs() {
    let progs = programs_in(&programs_dir("fail"));
    let results = par_map(&progs, |p| (name_of(p), check_fail_case(p)));
    report("fail", results);
}

#[test]
fn examples_check_compile_and_run() {
    let work = WorkDir::new("examples");
    let progs = programs_in(&Path::new(MANIFEST_DIR).join("examples"));
    let results = par_map(&progs, |p| (name_of(p), check_example(p, &work.0)));
    report("examples", results);
}

/// Les programmes de `benches/programs/` sont trop lents pour être exécutés
/// ici, mais ils doivent continuer à se compiler : sinon la base de benchmarks
/// (`benches/run.sh`) devient muette.
#[test]
fn benchmarks_still_typecheck() {
    let progs = programs_in(&Path::new(MANIFEST_DIR).join("benches/programs"));
    assert!(!progs.is_empty(), "aucun programme dans benches/programs");
    let results = par_map(&progs, |p| {
        let out = run_process(agnic().arg("check").arg(p), None);
        let errs = if out.code == Some(0) {
            Vec::new()
        } else {
            vec![format!(
                "`agnic check` en échec ({})\n  stderr :\n{}",
                out.describe_status(),
                indent(&out.stderr)
            )]
        };
        (name_of(p), errs)
    });
    report("benchmarks", results);
}

/// `agnic run` : stdout = sortie du programme UNIQUEMENT, code propagé.
#[test]
fn run_subcommand_stdout_and_exit_code() {
    let mut errs = Vec::new();
    for (prog, code) in [("hello", 0), ("danda_exit_code", 10)] {
        let src = programs_dir("run").join(format!("{}.ag", prog));
        let expected = fs::read_to_string(src.with_extension("stdout")).unwrap();
        let out = run_process(agnic().arg("run").arg(&src), None);
        if out.code != Some(code) || out.stdout != expected {
            errs.push((
                prog.to_string(),
                vec![format!(
                    "`agnic run` : attendu code {} et stdout\n{}\n  obtenu {} et stdout\n{}\n  stderr :\n{}",
                    code,
                    indent(&expected),
                    out.describe_status(),
                    indent(&out.stdout),
                    indent(&out.stderr)
                )],
            ));
        } else {
            errs.push((prog.to_string(), Vec::new()));
        }
    }
    report("run-subcommand", errs);
}

/// Auto-test du harnais : un résultat faux doit bien être détecté.
#[test]
fn harness_detects_mismatches() {
    let work = WorkDir::new("harness");
    let dir = work.0.join("cases");
    fs::create_dir_all(&dir).unwrap();

    // Sortie attendue erronée -> échec signalé pour chaque niveau.
    let src = dir.join("faux.ag");
    fs::write(
        &src,
        "karyam mukhyam() -> purnanka { mudraya(\"a\\n\"); pratigaccha 3; }\n",
    )
    .unwrap();
    fs::write(dir.join("faux.stdout"), "b\n").unwrap();
    let errs = check_run_case(&src, &work.0);
    assert_eq!(errs.len(), OPT_LEVELS.len(), "{:#?}", errs);
    assert!(
        errs[0].contains("stdout différent") && errs[0].contains("code de sortie"),
        "{}",
        errs[0]
    );

    // Même programme avec les bons attendus -> aucun échec.
    fs::write(dir.join("faux.stdout"), "a\n").unwrap();
    fs::write(dir.join("faux.exit"), "3\n").unwrap();
    let errs = check_run_case(&src, &work.0);
    assert!(errs.is_empty(), "{:#?}", errs);

    // Un programme valide n'est pas un cas `fail`.
    fs::write(dir.join("faux.err"), "quelque chose\n").unwrap();
    assert_eq!(check_fail_case(&src).len(), 1);

    // Un programme invalide est bien un cas `fail` (sous-chaîne insensible à la casse).
    let bad = dir.join("mauvais.ag");
    fs::write(&bad, "karyam mukhyam() -> purnanka { pratigaccha y; }\n").unwrap();
    fs::write(
        dir.join("mauvais.err"),
        "introuvable\nVARIABLE NON DÉCLARÉE\n",
    )
    .unwrap();
    assert!(
        check_fail_case(&bad).is_empty(),
        "{:#?}",
        check_fail_case(&bad)
    );
    fs::write(dir.join("mauvais.err"), "introuvable\n").unwrap();
    assert_eq!(check_fail_case(&bad).len(), 1);

    // stdin transmis.
    let rd = dir.join("lit.ag");
    fs::write(
        &rd,
        "karyam mukhyam() -> purnanka { mana l = patha_pankti(); mudraya(\"[%s]\\n\", l); pratigaccha 0; }\n",
    )
    .unwrap();
    fs::write(dir.join("lit.stdin"), "bonjour\n").unwrap();
    fs::write(dir.join("lit.stdout"), "[bonjour]\n").unwrap();
    let errs = check_run_case(&rd, &work.0);
    assert!(errs.is_empty(), "{:#?}", errs);
}
