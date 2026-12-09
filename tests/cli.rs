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
    let o = w
        .agnic()
        .arg("run")
        .arg(&ok)
        .env("AGNI_LLC", "/bin/false")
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
        .collect();
    assert_eq!(objs.len(), 1, "{:?}", objs);
    let name = objs[0].file_name().to_string_lossy().into_owned();
    assert!(
        name.starts_with("runtime-") && name.ends_with(".o"),
        "{}",
        name
    );

    // Deuxième exécution : réutilise le même objet (pas de nouveau fichier).
    let o = w.agnic().arg("run").arg(&src).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout), "namaste\n");
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);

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
    // Récursion infinie non terminale (soustraction : pas d'élimination
    // d'appel terminal par accumulateur) => débordement de pile, SIGSEGV.
    let src = w.write(
        "seg.ag",
        "karyam r(n: purnanka) -> purnanka { pratigaccha r(n + 1) - n; }\n\
         karyam mukhyam() -> purnanka { mudraya(\"%ld\\n\", r(0)); pratigaccha 0; }\n",
    );
    let o = w.agnic().arg("run").arg(&src).output().unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(128 + 11), "{}", text(&o));
    assert!(
        stderr.contains("signal 11") && stderr.contains("SIGSEGV"),
        "{}",
        text(&o)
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
