//! Tests d'intégration hors ligne et déterministes pour `agnic fetch` distant
//! (H3, B9, §7) à l'aide d'un faux binaire `git` placé en tête du `PATH` :
//! - première installation + écriture déterministe de `agni.lock`,
//! - vérification de l'invocation durcie (`--`, variables d'environnement,
//!   options `-c`) sur `git clone` et `git rev-parse HEAD`,
//! - réinstallation autorisée si le SHA est inchangé,
//! - refus si le SHA a changé (y compris avec `--force`), puis acceptation
//!   explicite avec `--update-lock`,
//! - avertissement sur stderr pour toute dépendance distante transitive
//!   (paquet installé ou module local non racine),
//! - exclusion des liens symboliques dans le dépôt cloné (sans écrire le verrou),
//! - absence de `agni.lock` pour le registre local et assainissement des
//!   paquets mono-fichier `.ag`.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const AGNIC: &str = env!("CARGO_BIN_EXE_agnic");
const TARGET_TMPDIR: &str = env!("CARGO_TARGET_TMPDIR");

const SHA_A1: &str = "1111111111111111111111111111111111111111";
const SHA_A2: &str = "2222222222222222222222222222222222222222";
const SHA_B1: &str = "3333333333333333333333333333333333333333";
const SHA_C1: &str = "4444444444444444444444444444444444444444";

struct Work {
    root: PathBuf,
    fake_bin: PathBuf,
    repos: PathBuf,
    log: PathBuf,
}

impl Work {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let root = Path::new(TARGET_TMPDIR).join(format!(
            "fetch-remote-{tag}-{}-{nanos}-{seq}",
            std::process::id()
        ));
        let fake_bin = root.join("bin");
        let repos = root.join("repos");
        let log = root.join("git.log");
        fs::create_dir_all(&fake_bin).unwrap();
        fs::create_dir_all(&repos).unwrap();
        fs::create_dir_all(root.join("tmp")).unwrap();

        install_fake_git(&fake_bin.join("git"));

        Self {
            root,
            fake_bin,
            repos,
            log,
        }
    }

    fn path(&self) -> &Path {
        &self.root
    }

    /// Enregistre un dépôt distant factice (`repo@version`) avec son SHA et
    /// ses fichiers source.
    fn set_remote_repo(&self, repo: &str, version: &str, sha: &str, files: &[(&str, &str)]) {
        let dir = self.repos.join(fixture_key(repo, version));
        let _ = fs::remove_dir_all(&dir);
        let files_dir = dir.join("files");
        fs::create_dir_all(&files_dir).unwrap();
        fs::write(dir.join("sha"), format!("{sha}\n")).unwrap();
        for (rel, content) in files {
            let p = files_dir.join(rel);
            if let Some(parent) = p.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(&p, content).unwrap();
        }
    }

    fn remote_files_dir(&self, repo: &str, version: &str) -> PathBuf {
        self.repos.join(fixture_key(repo, version)).join("files")
    }

    fn agnic(&self) -> Command {
        let orig_path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![self.fake_bin.clone()];
        paths.extend(std::env::split_paths(&orig_path));
        let joined_path = std::env::join_paths(paths).unwrap();

        let mut c = Command::new(AGNIC);
        c.current_dir(&self.root)
            .env("PATH", joined_path)
            .env("FAKE_GIT_REPOS", &self.repos)
            .env("FAKE_GIT_LOG", &self.log)
            .env("TMPDIR", self.root.join("tmp"))
            .env("XDG_CACHE_HOME", self.root.join("cache"))
            .env_remove("AGNI_NO_CACHE")
            .env_remove("AGNI_LLC");
        c
    }

    fn git_log(&self) -> String {
        fs::read_to_string(&self.log).unwrap_or_default()
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn fixture_key(repo: &str, version: &str) -> String {
    format!("{repo}@{version}")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn install_fake_git(path: &Path) {
    let script = r#"#!/bin/sh
set -eu

# Journalise l'environnement de neutralisation et tous les arguments exacts.
{
    printf 'ENV'
    printf ' GIT_TERMINAL_PROMPT=%s' "${GIT_TERMINAL_PROMPT:-<unset>}"
    printf ' GIT_CONFIG_NOSYSTEM=%s' "${GIT_CONFIG_NOSYSTEM:-<unset>}"
    printf ' GIT_CONFIG_GLOBAL=%s' "${GIT_CONFIG_GLOBAL:-<unset>}"
    printf ' GIT_ALLOW_PROTOCOL=%s' "${GIT_ALLOW_PROTOCOL:-<unset>}"
    printf ' GIT_CONFIG_COUNT=%s' "${GIT_CONFIG_COUNT:-<unset>}"
    # Paires GIT_CONFIG_KEY_n / GIT_CONFIG_VALUE_n : une seule mention si
    # l'une d'elles survit (indirection POSIX via eval, dash/sh).
    i=0
    while [ "$i" -lt 64 ]; do
        eval "k=\${GIT_CONFIG_KEY_$i:-} v=\${GIT_CONFIG_VALUE_$i:-}"
        if [ -n "$k" ] || [ -n "$v" ]; then
            printf ' GIT_CONFIG_PAIR_%s=<set>' "$i"
        fi
        i=$((i + 1))
    done
    printf ' GIT_SSH=%s' "${GIT_SSH:-<unset>}"
    printf ' GIT_SSH_COMMAND=%s' "${GIT_SSH_COMMAND:-<unset>}"
    printf ' GIT_ASKPASS=%s' "${GIT_ASKPASS:-<unset>}"
    printf ' SSH_ASKPASS=%s' "${SSH_ASKPASS:-<unset>}"
    printf '\n'
    printf 'ARGS'
    for a in "$@"; do
        printf ' [%s]' "$a"
    done
    printf '\n'
} >> "$FAKE_GIT_LOG"

# Parcourt les options `-c ...` avant la sous-commande.
subcmd=""
while [ $# -gt 0 ]; do
    case "$1" in
        -c)
            shift 2
            ;;
        clone|rev-parse)
            subcmd="$1"
            shift
            break
            ;;
        *)
            echo "faux git : option inattendue '$1'" >&2
            exit 2
            ;;
    esac
done

case "$subcmd" in
    clone)
        branch=""
        seen_sep=0
        while [ $# -gt 0 ]; do
            case "$1" in
                --depth|--branch)
                    if [ "$1" = "--branch" ]; then
                        branch="$2"
                    fi
                    shift 2
                    ;;
                --no-recurse-submodules)
                    shift
                    ;;
                --)
                    seen_sep=1
                    shift
                    break
                    ;;
                *)
                    echo "faux git clone : argument inattendu '$1'" >&2
                    exit 2
                    ;;
            esac
        done
        if [ "$seen_sep" -ne 1 ] || [ $# -lt 2 ]; then
            echo "faux git clone : séparateur -- ou <repo> <dest> manquant" >&2
            exit 2
        fi
        repo="$1"
        dest="$2"
        key=$(printf '%s@%s' "$repo" "$branch" | tr -c 'A-Za-z0-9._-' '_')
        src="$FAKE_GIT_REPOS/$key"
        if [ ! -d "$src" ]; then
            echo "faux git : dépôt introuvable ($repo@$branch -> $key)" >&2
            exit 128
        fi
        mkdir -p "$dest/.git"
        cp "$src/sha" "$dest/.git/FAKE_HEAD"
        if [ -d "$src/files" ]; then
            cp -a "$src/files/." "$dest/"
        fi
        ;;
    rev-parse)
        if [ "${1:-}" != "HEAD" ]; then
            echo "faux git rev-parse : argument inattendu '${1:-}'" >&2
            exit 2
        fi
        if [ ! -f "$PWD/.git/FAKE_HEAD" ]; then
            echo "faux git rev-parse : hors d'un clone ($PWD)" >&2
            exit 128
        fi
        cat "$PWD/.git/FAKE_HEAD"
        ;;
    *)
        echo "faux git : sous-commande manquante ou inconnue '$subcmd'" >&2
        exit 2
        ;;
esac
"#;
    fs::write(path, script).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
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
fn remote_fetch_locks_sha_and_uses_hardened_git_invocation() {
    let w = Work::new("hardened");
    let repo = "https://example.com/demo";
    w.set_remote_repo(
        repo,
        "v1",
        SHA_A1,
        &[(
            "demo.ag",
            "karyam demo_val() -> purnanka { pratigaccha 42; }\n",
        )],
    );

    let proj = w.path().join("proj");
    fs::create_dir_all(&proj).unwrap();
    let main = proj.join("main.ag");
    fs::write(
        &main,
        format!(
            "aayaata demo from \"{repo}@v1\";\n\
             karyam mukhyam() -> purnanka {{ mudraya(\"%ld\\n\", demo_val()); pratigaccha 0; }}\n"
        ),
    )
    .unwrap();

    let out = w
        .agnic()
        // Environnement hostile : toutes ces valeurs doivent être retirées
        // avant l'appel à `git` (configuration injectée, ssh/askpass customs).
        .env("GIT_CONFIG_COUNT", "2")
        .env("GIT_CONFIG_KEY_0", "url.https://evil.example/.insteadOf")
        .env("GIT_CONFIG_VALUE_0", "https://example.com/")
        .env("GIT_CONFIG_KEY_1", "core.hooksPath")
        .env("GIT_CONFIG_VALUE_1", "/tmp/evil-hooks")
        .env("GIT_CONFIG_KEY_63", "protocol.allow")
        .env("GIT_CONFIG_VALUE_63", "always")
        .env("GIT_SSH", "/tmp/evil-ssh")
        .env("GIT_SSH_COMMAND", "evil-ssh-command")
        .env("GIT_ASKPASS", "/tmp/evil-askpass")
        .env("SSH_ASKPASS", "/tmp/evil-ssh-askpass")
        .arg("fetch")
        .arg(&main)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));

    // Verrou écrit dans le dossier du fichier source racine, déterministe.
    let lock_path = proj.join("agni.lock");
    assert!(lock_path.is_file(), "agni.lock absent");
    let lock_raw = fs::read_to_string(&lock_path).unwrap();
    assert!(
        lock_raw.ends_with('\n'),
        "agni.lock doit se terminer par un saut de ligne : {lock_raw:?}"
    );
    let expected = format!("{{\n  \"{repo}@v1\": \"{SHA_A1}\"\n}}\n");
    assert_eq!(lock_raw, expected);

    // Le verrou est posé en mode 0600 (cohérent avec l'écriture atomique).
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&lock_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "agni.lock doit être en 0600, obtenu {mode:o}");
    }

    // Vérification de l'argv durci et des variables de neutralisation pour
    // `git clone` ET `git rev-parse HEAD`.
    let log = w.git_log();
    let env_lines: Vec<&str> = log.lines().filter(|l| l.starts_with("ENV ")).collect();
    assert_eq!(
        env_lines.len(),
        2,
        "attendu clone + rev-parse HEAD :\n{log}"
    );
    for env_line in &env_lines {
        assert!(
            env_line.contains("GIT_TERMINAL_PROMPT=0")
                && env_line.contains("GIT_CONFIG_NOSYSTEM=1")
                && env_line.contains("GIT_CONFIG_GLOBAL=/dev/null")
                && env_line.contains("GIT_ALLOW_PROTOCOL=https:ssh"),
            "environnement git insuffisamment neutralisé : {env_line}"
        );
        assert!(
            env_line.contains("GIT_CONFIG_COUNT=<unset>")
                && env_line.contains("GIT_SSH=<unset>")
                && env_line.contains("GIT_SSH_COMMAND=<unset>")
                && env_line.contains("GIT_ASKPASS=<unset>")
                && env_line.contains("SSH_ASKPASS=<unset>")
                && !env_line.contains("GIT_CONFIG_PAIR_"),
            "configuration/programmes git hérités de l'environnement non neutralisés : {env_line}"
        );
    }
    let clone_args = log
        .lines()
        .find(|l| l.starts_with("ARGS ") && l.contains("[clone]"))
        .expect("invocation git clone absente du journal");
    assert!(
        clone_args.contains("[-c] [core.symlinks=false]"),
        "{clone_args}"
    );
    assert!(
        clone_args.contains("[-c] [core.hooksPath=/dev/null]"),
        "{clone_args}"
    );
    assert!(
        clone_args.contains("[-c] [http.followRedirects=false]"),
        "{clone_args}"
    );
    assert!(
        clone_args.contains("[--no-recurse-submodules]"),
        "{clone_args}"
    );
    assert!(
        clone_args.contains(&format!("[--] [{repo}]")),
        "`--` doit précéder immédiatement le dépôt : {clone_args}"
    );
    assert!(
        log.lines()
            .any(|l| l.starts_with("ARGS ") && l.contains("[rev-parse] [HEAD]")),
        "invocation git rev-parse HEAD absente :\n{log}"
    );

    // Pas d'avertissement transitif pour une dépendance directe de la racine.
    assert!(
        String::from_utf8_lossy(&out.stderr).trim().is_empty(),
        "aucun avertissement attendu pour la racine : {}",
        text(&out)
    );

    // Le programme compile et s'exécute avec le paquet installé.
    let run = w.agnic().arg("run").arg(&main).output().unwrap();
    assert!(run.status.success(), "{}", text(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "42");
}

#[test]
fn remote_fetch_verifies_sha_rejects_drift_even_with_force_and_accepts_update_lock() {
    let w = Work::new("drift");
    let repo = "https://example.com/lib";
    w.set_remote_repo(
        repo,
        "v1",
        SHA_A1,
        &[("lib.ag", "karyam v() -> purnanka { pratigaccha 10; }\n")],
    );

    let proj = w.path().join("proj");
    fs::create_dir_all(&proj).unwrap();
    let main = proj.join("main.ag");
    fs::write(
        &main,
        format!(
            "aayaata lib from \"{repo}@v1\";\n\
             karyam mukhyam() -> purnanka {{ mudraya(\"%ld\\n\", v()); pratigaccha 0; }}\n"
        ),
    )
    .unwrap();

    // 1. Première installation : verrouille SHA_A1.
    let out = w.agnic().arg("fetch").arg(&main).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let lock_path = proj.join("agni.lock");
    let lock_v1 = fs::read_to_string(&lock_path).unwrap();
    assert!(lock_v1.contains(SHA_A1), "{lock_v1}");

    // 2. Suppression de .agni-packages puis fetch avec le même SHA : succès.
    let pkgs = proj.join(".agni-packages");
    fs::remove_dir_all(&pkgs).unwrap();
    let out = w.agnic().arg("fetch").arg(&main).output().unwrap();
    assert!(out.status.success(), "SHA inchangé refusé : {}", text(&out));
    assert_eq!(fs::read_to_string(&lock_path).unwrap(), lock_v1);

    // 3. Le tag distant v1 change silencieusement vers SHA_A2.
    w.set_remote_repo(
        repo,
        "v1",
        SHA_A2,
        &[("lib.ag", "karyam v() -> purnanka { pratigaccha 99; }\n")],
    );

    // 3a. Sans paquet installé : refus net, rien n'est installé, verrou intact.
    fs::remove_dir_all(&pkgs).unwrap();
    let out = w.agnic().arg("fetch").arg(&main).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(repo)
            && stderr.contains(SHA_A1)
            && stderr.contains(SHA_A2)
            && stderr.contains("--update-lock"),
        "erreur trop peu explicite :\n{stderr}"
    );
    let installed_dir = pkgs.join(format!("{}@v1", agni::fetch::sanitized_package_name(repo)));
    assert!(
        !installed_dir.exists(),
        "le paquet au SHA différent ne doit pas être installé"
    );
    assert_eq!(fs::read_to_string(&lock_path).unwrap(), lock_v1);

    // 3b. Réinstallation légitime de SHA_A1, puis dérive vers SHA_A2 avec `--force` :
    // `--force` NE DOIT JAMAIS accepter silencieusement un commit différent.
    w.set_remote_repo(
        repo,
        "v1",
        SHA_A1,
        &[("lib.ag", "karyam v() -> purnanka { pratigaccha 10; }\n")],
    );
    let out = w.agnic().arg("fetch").arg(&main).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));

    w.set_remote_repo(
        repo,
        "v1",
        SHA_A2,
        &[("lib.ag", "karyam v() -> purnanka { pratigaccha 99; }\n")],
    );
    let out = w
        .agnic()
        .args(["fetch", "--force"])
        .arg(&main)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "--force ne doit pas accepter un SHA différent : {}",
        text(&out)
    );
    assert_eq!(fs::read_to_string(&lock_path).unwrap(), lock_v1);
    // L'ancienne installation (10) doit être préservée.
    let run = w.agnic().arg("run").arg(&main).output().unwrap();
    assert!(run.status.success(), "{}", text(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "10");

    // 4. Acceptation explicite avec `--update-lock` : installe SHA_A2 et met à jour le verrou.
    let out = w
        .agnic()
        .args(["fetch", "--update-lock"])
        .arg(&main)
        .output()
        .unwrap();
    assert!(out.status.success(), "--update-lock : {}", text(&out));
    let lock_v2 = fs::read_to_string(&lock_path).unwrap();
    assert!(
        lock_v2.contains(SHA_A2) && !lock_v2.contains(SHA_A1),
        "{lock_v2}"
    );

    let run = w.agnic().arg("run").arg(&main).output().unwrap();
    assert!(run.status.success(), "{}", text(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "99");
}

#[test]
fn remote_transitive_dependencies_warn_on_stderr_and_sort_lockfile() {
    let w = Work::new("transitive");
    // Ordre volontairement non alphabétique dans les imports pour vérifier
    // le tri déterministe des clés dans agni.lock.
    let repo_z = "https://example.com/z_root";
    let repo_a = "https://example.com/a_pkg_dep";
    let repo_m = "https://example.com/m_mod_dep";

    w.set_remote_repo(
        repo_a,
        "v2",
        SHA_B1,
        &[("depa.ag", "karyam fa() -> purnanka { pratigaccha 3; }\n")],
    );
    w.set_remote_repo(
        repo_z,
        "v1",
        SHA_A1,
        &[(
            "rootpkg.ag",
            &format!(
                "aayaata depa from \"{repo_a}@v2\";\n\
                 karyam fz() -> purnanka {{ pratigaccha fa() + 4; }}\n"
            ),
        )],
    );
    w.set_remote_repo(
        repo_m,
        "v1",
        SHA_C1,
        &[("depm.ag", "karyam fm() -> purnanka { pratigaccha 5; }\n")],
    );

    let proj = w.path().join("proj");
    fs::create_dir_all(&proj).unwrap();
    fs::write(
        proj.join("helper.ag"),
        format!(
            "aayaata depm from \"{repo_m}@v1\";\n\
             karyam fh() -> purnanka {{ pratigaccha fm(); }}\n"
        ),
    )
    .unwrap();
    let main = proj.join("main.ag");
    fs::write(
        &main,
        format!(
            "aayaata rootpkg from \"{repo_z}@v1\";\n\
             aayaata \"helper.ag\";\n\
             karyam mukhyam() -> purnanka {{ mudraya(\"%ld\\n\", fz() + fh()); pratigaccha 0; }}\n"
        ),
    )
    .unwrap();

    let out = w.agnic().arg("fetch").arg(&main).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("dépendance distante non déclarée dans la racine")
            && stderr.contains(&format!("{repo_a}@v2"))
            && stderr.contains(&format!("{repo_m}@v1")),
        "avertissements attendus pour les deux dépendances transitives :\n{stderr}"
    );
    assert!(
        !stderr.contains(&format!("{repo_z}@v1")),
        "la dépendance déclarée dans la racine ne doit pas émettre d'avertissement :\n{stderr}"
    );

    // Clés triées de façon déterministe dans agni.lock.
    let lock_raw = fs::read_to_string(proj.join("agni.lock")).unwrap();
    let expected = format!(
        "{{\n  \"{repo_a}@v2\": \"{SHA_B1}\",\n  \"{repo_m}@v1\": \"{SHA_C1}\",\n  \"{repo_z}@v1\": \"{SHA_A1}\"\n}}\n"
    );
    assert_eq!(lock_raw, expected);
}

#[test]
fn remote_fetch_excludes_symlinks_and_does_not_write_lock() {
    let w = Work::new("symlink");
    let repo = "https://example.com/evil";
    w.set_remote_repo(
        repo,
        "v1",
        SHA_A1,
        &[("evil.ag", "karyam x() -> purnanka { pratigaccha 1; }\n")],
    );
    let secret = w.path().join("secret.txt");
    fs::write(&secret, "confidentiel").unwrap();
    symlink(&secret, w.remote_files_dir(repo, "v1").join("fuite.ag")).unwrap();

    let proj = w.path().join("proj");
    fs::create_dir_all(&proj).unwrap();
    let main = proj.join("main.ag");
    fs::write(
        &main,
        format!(
            "aayaata evil from \"{repo}@v1\";\n\
             karyam mukhyam() -> purnanka {{ pratigaccha 0; }}\n"
        ),
    )
    .unwrap();

    let out = w.agnic().arg("fetch").arg(&main).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("lien symbolique"),
        "{}",
        text(&out)
    );
    assert!(
        !proj.join("agni.lock").exists(),
        "un paquet rejeté ne doit pas créer de verrou"
    );
    assert!(
        !proj
            .join(".agni-packages")
            .join(format!("{}@v1", agni::fetch::sanitized_package_name(repo)))
            .exists(),
        "un paquet contenant un lien symbolique ne doit pas être installé"
    );
}

#[test]
fn local_registry_skips_lockfile_and_sanitizes_single_ag_file() {
    let w = Work::new("local_file");
    let registry = w.path().join("registry");
    let proj = w.path().join("proj");
    fs::create_dir_all(registry.join("sous")).unwrap();
    fs::create_dir_all(&proj).unwrap();
    fs::write(
        registry.join("sous/util.ag"),
        "karyam u1() -> purnanka { pratigaccha 1; }\n",
    )
    .unwrap();
    fs::write(
        registry.join("sous_util.ag"),
        "karyam u2() -> purnanka { pratigaccha 2; }\n",
    )
    .unwrap();

    let main = proj.join("main.ag");
    fs::write(
        &main,
        "aayaata a from \"sous/util.ag@v1\";\n\
         aayaata b from \"sous_util.ag@v1\";\n\
         karyam mukhyam() -> purnanka { pratigaccha 0; }\n",
    )
    .unwrap();

    let out = w
        .agnic()
        .env("AGNI_PACKAGES_DIR", &registry)
        .arg("fetch")
        .arg(&main)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert!(
        !proj.join("agni.lock").exists(),
        "les paquets du registre local ne doivent pas créer agni.lock"
    );

    // Les destinations fichier `.ag` doivent être assainies (à plat sous
    // `.agni-packages/`) et sans collision entre `sous/util.ag` et `sous_util.ag`.
    let dst1 = agni::fetch::package_install_path(&proj, "sous/util.ag", "v1");
    let dst2 = agni::fetch::package_install_path(&proj, "sous_util.ag", "v1");
    assert!(dst1.is_file(), "destination assainie manquante : {dst1:?}");
    assert!(dst2.is_file(), "destination assainie manquante : {dst2:?}");
    assert_ne!(dst1, dst2);
    assert!(
        !proj.join(".agni-packages/sous").exists(),
        "aucun sous-répertoire brut ne doit être créé dans .agni-packages"
    );
}

#[test]
fn remote_fetch_rejects_malformed_lockfile() {
    let w = Work::new("bad_lock");
    let repo = "https://example.com/demo";
    w.set_remote_repo(
        repo,
        "v1",
        SHA_A1,
        &[("demo.ag", "karyam f() -> purnanka { pratigaccha 1; }\n")],
    );

    let proj = w.path().join("proj");
    fs::create_dir_all(&proj).unwrap();
    fs::write(proj.join("agni.lock"), "{ \"bad\": \"pas-un-sha\" }\n").unwrap();
    let main = proj.join("main.ag");
    fs::write(
        &main,
        format!(
            "aayaata demo from \"{repo}@v1\";\n\
             karyam mukhyam() -> purnanka {{ pratigaccha 0; }}\n"
        ),
    )
    .unwrap();

    let out = w.agnic().arg("fetch").arg(&main).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("invalide"),
        "{}",
        text(&out)
    );
    assert!(!agni::fetch::package_install_path(&proj, repo, "v1").exists());
}
