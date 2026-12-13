//! Tests de non-régression pour `agnic format` (B6) :
//! - écriture atomique dans le même répertoire (aucun fichier temporaire résiduel),
//! - préservation des permissions d'origine,
//! - politique symlink explicite (résolution du lien et remplacement atomique de
//!   la cible, sans jamais remplacer le lien par un fichier ordinaire),
//! - message d'erreur détaillé comportant la cause `io::Error` et source intacte
//!   en cas d'échec d'écriture.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const AGNIC: &str = env!("CARGO_BIN_EXE_agnic");
const TARGET_TMPDIR: &str = env!("CARGO_TARGET_TMPDIR");

const MESSY: &str =
    "karyam mukhyam() -> purnanka {\nif satyam {\nmudraya(\"%ld\\n\", 1);\n}\npratigaccha 0;\n}\n";
const EXPECTED: &str = "karyam mukhyam() -> purnanka {\n  if satyam {\n    mudraya(\"%ld\\n\", 1);\n  }\n  pratigaccha 0;\n}\n";

struct Work(PathBuf);

impl Work {
    fn new(tag: &str) -> Work {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let p = Path::new(TARGET_TMPDIR).join(format!(
            "cli-format-{tag}-{}-{nanos}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&p).unwrap();
        Work(p)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn agnic(&self) -> Command {
        let mut c = Command::new(AGNIC);
        c.current_dir(&self.0);
        c
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        // Rétablir les permissions d'écriture avant le nettoyage récursif
        // (certains tests passent un dossier ou fichier en lecture seule).
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fn make_writable(dir: &Path) {
                let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o755));
                if let Ok(rd) = fs::read_dir(dir) {
                    for entry in rd.flatten() {
                        let p = entry.path();
                        if let Ok(ft) = entry.file_type() {
                            if ft.is_dir() {
                                make_writable(&p);
                            } else if !ft.is_symlink() {
                                let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o644));
                            }
                        }
                    }
                }
            }
            make_writable(&self.0);
        }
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

fn dir_entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn format_preserves_permissions_and_leaves_no_temp_files() {
    let w = Work::new("perms");
    let src = w.path().join("prog.ag");
    fs::write(&src, MESSY).unwrap();

    #[cfg(unix)]
    let ino_before = {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        fs::set_permissions(&src, fs::Permissions::from_mode(0o640)).unwrap();
        fs::metadata(&src).unwrap().ino()
    };

    let out = w.agnic().arg("format").arg(&src).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(fs::read_to_string(&src).unwrap(), EXPECTED);

    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let meta = fs::metadata(&src).unwrap();
        let mode = meta.permissions().mode() & 0o777;
        assert_eq!(
            mode, 0o640,
            "les permissions d'origine (0640) doivent être conservées, obtenu {mode:o}"
        );
        assert_ne!(
            meta.ino(),
            ino_before,
            "l'écriture doit passer par un fichier temporaire + rename (nouvel inode), pas un fs::write en place"
        );
    }

    assert_eq!(
        dir_entries(w.path()),
        vec!["prog.ag".to_string()],
        "aucun fichier temporaire ne doit rester après format"
    );
}

#[cfg(unix)]
#[test]
fn format_resolves_symlink_and_replaces_target_atomically() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    let w = Work::new("symlink");
    let target_dir = w.path().join("cibles");
    let link_dir = w.path().join("liens");
    fs::create_dir_all(&target_dir).unwrap();
    fs::create_dir_all(&link_dir).unwrap();

    let target = target_dir.join("reel.ag");
    fs::write(&target, MESSY).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
    let target_ino_before = fs::metadata(&target).unwrap().ino();

    let link = link_dir.join("lien.ag");
    symlink(Path::new("../cibles/reel.ag"), &link).unwrap();
    let link_ino_before = fs::symlink_metadata(&link).unwrap().ino();

    let chained = link_dir.join("chaine.ag");
    symlink(Path::new("lien.ag"), &chained).unwrap();
    let chained_ino_before = fs::symlink_metadata(&chained).unwrap().ino();

    // Formater via le lien chaîné doit résoudre jusqu'à `cibles/reel.ag`,
    // remplacer atomiquement la cible (en gardant ses permissions), et ne
    // jamais remplacer les liens symboliques par des fichiers ordinaires.
    let out = w.agnic().arg("format").arg(&chained).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));

    let chained_meta = fs::symlink_metadata(&chained).unwrap();
    assert!(
        chained_meta.file_type().is_symlink(),
        "chaine.ag doit rester un lien symbolique"
    );
    assert_eq!(chained_meta.ino(), chained_ino_before);

    let link_meta = fs::symlink_metadata(&link).unwrap();
    assert!(
        link_meta.file_type().is_symlink(),
        "lien.ag doit rester un lien symbolique"
    );
    assert_eq!(link_meta.ino(), link_ino_before);
    assert_eq!(
        fs::read_link(&link).unwrap(),
        PathBuf::from("../cibles/reel.ag")
    );

    assert_eq!(fs::read_to_string(&target).unwrap(), EXPECTED);
    let target_meta = fs::metadata(&target).unwrap();
    let mode = target_meta.permissions().mode() & 0o777;
    assert_eq!(
        mode, 0o640,
        "les permissions de la cible doivent être conservées, obtenu {mode:o}"
    );
    assert_ne!(
        target_meta.ino(),
        target_ino_before,
        "la cible doit être remplacée atomiquement (nouvel inode)"
    );
    assert_eq!(dir_entries(&target_dir), vec!["reel.ag".to_string()]);
    assert_eq!(
        dir_entries(&link_dir),
        vec!["chaine.ag".to_string(), "lien.ag".to_string()]
    );
}

#[cfg(unix)]
#[test]
fn format_reports_io_cause_and_preserves_source_on_write_error() {
    use std::os::unix::fs::PermissionsExt;

    // Cas 1 : fichier en lecture seule dans un dossier modifiable.
    // Une réécriture atomique naïve via `rename` outrepasserait 0444 ;
    // `agnic format` doit refuser d'écraser un fichier en lecture seule,
    // afficher la cause et ne laisser aucun temporaire.
    let w = Work::new("ro_file");
    let ro_file = w.path().join("fixe.ag");
    fs::write(&ro_file, MESSY).unwrap();
    fs::set_permissions(&ro_file, fs::Permissions::from_mode(0o444)).unwrap();

    let out = w.agnic().arg("format").arg(&ro_file).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("Impossible d'écrire") && stderr.contains(" : "),
        "le message d'erreur doit inclure la cause io : {stderr}"
    );
    assert_eq!(
        fs::read_to_string(&ro_file).unwrap(),
        MESSY,
        "le fichier source doit rester intact"
    );
    assert_eq!(dir_entries(w.path()), vec!["fixe.ag".to_string()]);

    // Cas 2 : dossier parent en lecture seule (création du temporaire impossible).
    let w2 = Work::new("ro_dir");
    let ro_dir = w2.path().join("protege");
    fs::create_dir_all(&ro_dir).unwrap();
    let src = ro_dir.join("prog.ag");
    fs::write(&src, MESSY).unwrap();
    fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o555)).unwrap();

    let out = w2.agnic().arg("format").arg(&src).output().unwrap();
    // Si le test tourne sous root (CAP_DAC_OVERRIDE), l'écriture peut réussir ;
    // pour un utilisateur ordinaire elle doit échouer avec le détail OS.
    if !out.status.success() {
        assert_eq!(out.status.code(), Some(1), "{}", text(&out));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("Impossible d'écrire") && stderr.contains(" : "),
            "le message d'erreur doit inclure la cause io : {stderr}"
        );
        assert_eq!(
            fs::read_to_string(&src).unwrap(),
            MESSY,
            "le fichier source doit rester intact"
        );
        assert_eq!(dir_entries(&ro_dir), vec!["prog.ag".to_string()]);
    }
}
