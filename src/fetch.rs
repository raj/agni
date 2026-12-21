//! `agnic fetch` : scanne les imports versionnés d'un programme et installe
//! les paquets depuis un registre **local** (`AGNI_PACKAGES_DIR`, défaut
//! `<dir du fichier>/packages`) ou distant (`https://…` ou `git@…` cloné via
//! `git clone --branch <version>`, configuration git neutralisée) vers
//! `<dir>/.agni-packages/`, où la résolution d'import versionné les retrouve
//! en repli. Les dépendances transitives (imports versionnés des paquets
//! installés et des modules locaux) sont suivies.
//!
//! Intégrité des dépôts distants : le commit résolu (`git rev-parse HEAD`)
//! de chaque dépendance distante est épinglé dans `<dir>/agni.lock`. Toute
//! dérive ultérieure est refusée (y compris avec `--force`) tant que
//! l'utilisateur ne demande pas explicitement `--update-lock`.

use crate::lexer::Lexer;
use crate::token::{Token, TokenKind};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Nom du répertoire local recevant les paquets installés.
const PACKAGES_DIR: &str = ".agni-packages";

/// Nom du fichier de verrouillage des commits distants, placé dans le dossier
/// du fichier source racine.
pub const LOCKFILE_NAME: &str = "agni.lock";

/// Options de `agnic fetch`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FetchOptions {
    /// Réinstaller même si le paquet est déjà présent ; ne modifie pas
    /// `agni.lock` et refuse tout changement de commit distant.
    pub force: bool,
    /// Accepter les nouveaux commits distants et réécrire `agni.lock`.
    pub update_lock: bool,
}

/// Un import versionné relevé dans un source.
#[derive(Debug, Clone, PartialEq)]
pub struct VersionedImport {
    pub nom: String,
    pub repo: String,
    pub version: String,
}

/// `repo` désigne-t-il un dépôt distant (`https://…` ou forme ssh `git@…`) ?
/// `http://` en clair est refusé : un clonage en clair expose le code et les
/// identifiants éventuels à tout intermédiaire.
pub fn is_remote_repo(repo: &str) -> bool {
    repo.starts_with("https://") || repo.starts_with("git@")
}

fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && !host.starts_with('-')
        && host.bytes().any(|b| b.is_ascii_alphanumeric())
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
}

fn valid_remote_repo(repo: &str) -> bool {
    if repo.starts_with('-') || repo.contains('\\') || !repo.bytes().all(|b| b.is_ascii_graphic()) {
        return false;
    }
    let lower = repo.to_ascii_lowercase();
    if lower.contains("%2e") || lower.contains("%2f") || lower.contains("%5c") {
        return false;
    }
    if let Some(rest) = repo.strip_prefix("https://") {
        // Autorité puis chemin : pas d'identifiants intégrés (`user@host`).
        let Some((authority, path)) = rest.split_once('/') else {
            return false;
        };
        if authority.contains('@') || authority.matches(':').count() > 1 {
            return false;
        }
        let host = authority.split(':').next().unwrap_or(authority);
        if !valid_host(host) {
            return false;
        }
        if let Some(port) = authority.split(':').nth(1)
            && (port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()))
        {
            return false;
        }
        return !path.is_empty() && !path.split('/').any(|seg| seg.is_empty() || seg == "..");
    }
    if let Some(rest) = repo.strip_prefix("git@") {
        // Forme scp : `git@<hôte>:<chemin>` — le `:` doit précéder tout `/`
        // (sans lui, git interprète la valeur comme un chemin local).
        let Some((host, path)) = rest.split_once(':') else {
            return false;
        };
        return valid_host(host) && !path.is_empty() && !path.split('/').any(|seg| seg == "..");
    }
    false
}

/// Nom de paquet local sûr (un ou plusieurs segments séparés par `/`) :
/// caractères `[A-Za-z0-9._-]`, ni `.` ni `..` comme segment, pas de `-`
/// initial, pas de `:` (lecteur Windows déguisé).
fn valid_local_repo(repo: &str) -> bool {
    !repo.is_empty()
        && !repo.starts_with('-')
        && !repo.contains(':')
        && !repo.contains('\\')
        && repo.bytes().all(|b| b.is_ascii_graphic())
        && repo.split('/').all(|seg| {
            !seg.is_empty()
                && seg != "."
                && seg != ".."
                && !seg.starts_with('-')
                && seg
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        })
        // Le nom `.ag` seul (tige vide) est refusé.
        && !repo.trim_end_matches(".ag").is_empty()
}

/// Nom de répertoire sûr pour un paquet : tout caractère hors
/// `[A-Za-z0-9._-]` devient `_`, suivi d'un court suffixe de hachage du
/// `repo` pour éviter les collisions entre dépôts distincts que la seule
/// assainisation confondrait (`https://a/b` et `https://a_b`).
/// Partagé avec la résolution d'imports du parser.
pub fn sanitized_package_name(repo: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in repo.as_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let base: String = repo
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{base}-{:08x}", (h >> 32) as u32)
}

/// Chemin d'installation d'un paquet versionné sous `<root>/.agni-packages/`.
///
/// Source de vérité unique partagée entre `agnic fetch` (installation),
/// le cache de `agnic run` et la résolution d'imports du parseur :
/// - si `repo` se termine par `.ag` (paquet mono-fichier), renvoie
///   `<root>/.agni-packages/<sanitized_package_name(tige)>@<version>.ag`
///   où `tige` est `repo` privé du suffixe `.ag` ;
/// - sinon (paquet répertoire), renvoie
///   `<root>/.agni-packages/<sanitized_package_name(repo)>@<version>`.
pub fn package_install_path(root: &Path, repo: &str, version: &str) -> PathBuf {
    let packages_dir = root.join(PACKAGES_DIR);
    if let Some(stem) = repo.strip_suffix(".ag") {
        packages_dir.join(format!("{}@{version}.ag", sanitized_package_name(stem)))
    } else {
        packages_dir.join(format!("{}@{version}", sanitized_package_name(repo)))
    }
}

/// Releve les suites de jetons `aayaata <nom> from "<repo>@<version>"`.
/// La version est validée (`v?N(.N)*`) ; erreur sinon.
pub fn collect_versioned_imports(tokens: &[Token]) -> Result<Vec<VersionedImport>, String> {
    let mut found = Vec::new();
    let mut i = 0;
    while i + 3 < tokens.len() {
        if matches!(tokens[i].kind, TokenKind::Ayaata)
            && let TokenKind::Ident(nom) = &tokens[i + 1].kind
            && matches!(&tokens[i + 2].kind, TokenKind::Ident(s) if s == "from")
            && let TokenKind::StringLit(source) = &tokens[i + 3].kind
        {
            let Some((repo, version)) = source.rsplit_once('@') else {
                return Err(format!(
                    "import versionné invalide : '{source}' ne contient pas de '@version'"
                ));
            };
            let digits = version.strip_prefix('v').unwrap_or(version);
            let valid = !digits.is_empty()
                && digits
                    .split('.')
                    .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
            let valid_repo = valid_remote_repo(repo) || valid_local_repo(repo);
            if !valid || !valid_repo {
                let tok = &tokens[i + 3];
                return Err(format!(
                    "import versionné invalide '{source}' à {}:{} : nom de paquet ou version invalide (attendu <paquet>@v<chiffres>(.<chiffres>)*)",
                    tok.line, tok.col
                ));
            }
            found.push(VersionedImport {
                nom: nom.clone(),
                repo: repo.to_string(),
                version: version.to_string(),
            });
            i += 4;
        } else {
            i += 1;
        }
    }
    Ok(found)
}

/// Répertoire du registre de paquets : `AGNI_PACKAGES_DIR` ou
/// `<dir du fichier>/packages`.
pub fn registry_root(file: &Path) -> PathBuf {
    if let Some(root) = std::env::var_os("AGNI_PACKAGES_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(root);
    }
    file.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .join("packages")
}

fn copy_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("création de {:?} : {e}", dst))?;
    for entry in fs::read_dir(src).map_err(|e| format!("lecture de {src:?} : {e}"))? {
        let entry = entry.map_err(|e| format!("lecture d'entrée dans {src:?} : {e}"))?;
        let name = entry.file_name();
        if name == ".git" {
            continue;
        }
        let from = entry.path();
        let to = dst.join(&name);
        let ft = entry
            .file_type()
            .map_err(|e| format!("type de {from:?} : {e}"))?;
        if ft.is_symlink() {
            return Err(format!("lien symbolique refusé dans le paquet : {from:?}"));
        }
        if ft.is_dir() {
            copy_recursive(&from, &to)?;
        } else if ft.is_file() {
            fs::copy(&from, &to).map_err(|e| format!("copie de {from:?} vers {to:?} : {e}"))?;
        } else {
            return Err(format!(
                "type de fichier non pris en charge dans le paquet : {from:?}"
            ));
        }
    }
    Ok(())
}

fn stage_path(parent: &Path, tag: &str) -> PathBuf {
    parent.join(format!(".stage-{}-{}-{tag}", std::process::id(), {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }))
}

/// Installe un dossier paquet de façon atomique : copie complète dans un
/// répertoire d'étape, puis remplacement seulement en cas de succès complet
/// (l'ancienne installation survit à un échec de copie).
fn install_dir(src: &Path, dest: &Path) -> Result<(), String> {
    let parent = dest.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("création de {parent:?} : {e}"))?;
    let stage = stage_path(parent, "pkg");
    let copied = copy_recursive(src, &stage);
    if let Err(e) = copied {
        let _ = fs::remove_dir_all(&stage);
        return Err(e);
    }
    // Un lien symbolique pendant compte comme existant (contrairement à
    // `Path::exists`).
    if fs::symlink_metadata(dest).is_err() {
        return fs::rename(&stage, dest).map_err(|e| {
            let _ = fs::remove_dir_all(&stage);
            format!("installation de {dest:?} : {e}")
        });
    }
    // Remplacement avec restauration : l'ancienne installation survit à
    // tout échec. `suppression + rename` n'est pas atomique : un échec
    // entre les deux détruisait l'installation précédente.
    let old = stage_path(parent, "pkg-old");
    let _ = fs::remove_dir_all(&old);
    fs::rename(dest, &old).map_err(|e| {
        let _ = fs::remove_dir_all(&stage);
        format!("remplacement de {dest:?} : {e}")
    })?;
    if let Err(e) = fs::rename(&stage, dest) {
        let _ = fs::rename(&old, dest);
        let _ = fs::remove_dir_all(&stage);
        return Err(format!("installation de {dest:?} : {e}"));
    }
    if old.is_dir() {
        let _ = fs::remove_dir_all(&old);
    } else {
        let _ = fs::remove_file(&old);
    }
    Ok(())
}

/// Installe un fichier paquet unique de façon atomique (fichier d'étape +
/// renommage dans le même répertoire).
fn install_file(src: &Path, dest: &Path) -> Result<(), String> {
    let parent = dest.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("création de {parent:?} : {e}"))?;
    let stage = stage_path(parent, "file.ag");
    if let Err(e) =
        fs::copy(src, &stage).map_err(|e| format!("copie de {src:?} vers {stage:?} : {e}"))
    {
        let _ = fs::remove_file(&stage);
        return Err(e);
    }
    fs::rename(&stage, dest).map_err(|e| {
        let _ = fs::remove_file(&stage);
        format!("installation de {dest:?} : {e}")
    })
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

fn has_symlink_component(base: &Path, rel: &str) -> bool {
    let mut cur = base.to_path_buf();
    for comp in Path::new(rel).components() {
        cur.push(comp);
        if is_symlink(&cur) {
            return true;
        }
    }
    false
}

/// SHA git complet (40 chiffres hexadécimaux pour SHA-1, 64 pour SHA-256).
fn is_valid_commit_sha(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Commande `git` durcie : aucune invite interactive, configuration système et
/// globale neutralisée (pas de `insteadOf`, pas de filtres smudge), protocoles
/// restreints à `https`/`ssh`, symlinks, hooks et redirections HTTP désactivés.
/// La configuration injectée via l'environnement est elle aussi retirée :
/// `GIT_CONFIG_COUNT` et les paires `GIT_CONFIG_KEY_n`/`GIT_CONFIG_VALUE_n`
/// (par défense en profondeur, jusqu'à 64), ainsi que les programmes auxiliaires
/// `GIT_SSH`, `GIT_SSH_COMMAND`, `GIT_ASKPASS` et `SSH_ASKPASS` qui pourraient
/// exécuter du code ou relayer des identifiants.
fn hardened_git() -> Command {
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let mut cmd = Command::new("git");
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", null)
        .env("GIT_ALLOW_PROTOCOL", "https:ssh");
    cmd.env_remove("GIT_CONFIG_COUNT");
    for n in 0..64u32 {
        cmd.env_remove(format!("GIT_CONFIG_KEY_{n}"));
        cmd.env_remove(format!("GIT_CONFIG_VALUE_{n}"));
    }
    for var in ["GIT_SSH", "GIT_SSH_COMMAND", "GIT_ASKPASS", "SSH_ASKPASS"] {
        cmd.env_remove(var);
    }
    cmd.args([
        "-c",
        "core.symlinks=false",
        "-c",
        &format!("core.hooksPath={null}"),
        "-c",
        "http.followRedirects=false",
    ]);
    cmd
}

/// Relit le commit résolu (`git rev-parse HEAD`) dans `clone_dir`, avec le
/// même environnement git neutralisé que le clonage.
fn read_clone_head_sha(clone_dir: &Path, label: &str) -> Result<String, String> {
    let out = hardened_git()
        .current_dir(clone_dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .map_err(|e| format!("lancement de `git rev-parse HEAD` impossible pour {label} : {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "lecture du commit résolu (`git rev-parse HEAD`) échouée pour {label} : {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let sha = String::from_utf8_lossy(&out.stdout)
        .trim()
        .to_ascii_lowercase();
    if !is_valid_commit_sha(&sha) {
        return Err(format!(
            "commit résolu invalide pour {label} : '{sha}' (attendu un SHA hexadécimal complet)"
        ));
    }
    Ok(sha)
}

/// Charge un fichier `agni.lock` existant (objet JSON `"<repo>@<version>" -> "<sha>"`).
/// Retourne une table vide si le fichier n'existe pas encore.
fn load_lockfile(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let raw = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(format!("Impossible de lire le verrou {path:?} : {e}")),
    };
    let val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| format!("Verrou {path:?} invalide (JSON malformé) : {e}"))?;
    let Some(obj) = val.as_object() else {
        return Err(format!(
            "Verrou {path:?} invalide : attendu un objet JSON associant \"<repo>@<version>\" à un SHA de commit"
        ));
    };
    let mut entries = BTreeMap::new();
    for (k, v) in obj {
        let Some(sha) = v.as_str() else {
            return Err(format!(
                "Verrou {path:?} invalide : la valeur pour '{k}' doit être une chaîne SHA"
            ));
        };
        if !is_valid_commit_sha(sha) {
            return Err(format!(
                "Verrou {path:?} invalide : SHA non valide '{sha}' pour '{k}'"
            ));
        }
        entries.insert(k.clone(), sha.to_ascii_lowercase());
    }
    Ok(entries)
}

/// Sérialise `agni.lock` de façon déterministe : clés triées, indentation
/// stable (2 espaces), saut de ligne final.
fn format_lockfile(entries: &BTreeMap<String, String>) -> Result<String, String> {
    let mut map = serde_json::Map::new();
    for (k, v) in entries {
        map.insert(k.clone(), serde_json::Value::String(v.clone()));
    }
    let mut json = serde_json::to_string_pretty(&serde_json::Value::Object(map))
        .map_err(|e| format!("sérialisation du verrou impossible : {e}"))?;
    json.push('\n');
    Ok(json)
}

/// Écrit `agni.lock` de façon atomique (fichier d'étape dans le même dossier +
/// `rename`) afin qu'une interruption ne laisse jamais de verrou tronqué.
/// Le fichier d'étape est posé en mode 0600, cohérent avec `write_file_atomic`
/// de `main.rs` : le verrou ne devient jamais mondial par défaut.
fn write_lockfile(path: &Path, entries: &BTreeMap<String, String>) -> Result<(), String> {
    let content = format_lockfile(entries)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("création de {parent:?} : {e}"))?;
    let stage = stage_path(parent, LOCKFILE_NAME);
    // Créé directement en 0600 (zéro fenêtre mondiale, miroir de
    // `write_file_atomic` de `main.rs`).
    #[cfg(unix)]
    {
        use std::io::Write as _;
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&stage)
            .and_then(|mut f| f.write_all(content.as_bytes()))
            .map_err(|e| {
                let _ = fs::remove_file(&stage);
                format!("écriture du verrou temporaire {stage:?} : {e}")
            })?;
    }
    #[cfg(not(unix))]
    {
        if let Err(e) = fs::write(&stage, &content) {
            let _ = fs::remove_file(&stage);
            return Err(format!("écriture du verrou temporaire {stage:?} : {e}"));
        }
    }
    // Durabilité : les données atteignent le disque avant que le verrou
    // n'existe sous son nom final (un crash ne laisse qu'un ancien verrou
    // intact, jamais un fichier partiel).
    if let Ok(f) = std::fs::File::open(&stage) {
        let _ = f.sync_all();
    }
    fs::rename(&stage, path).map_err(|e| {
        let _ = fs::remove_file(&stage);
        format!("écriture du verrou {path:?} : {e}")
    })
}

/// État en mémoire du fichier `agni.lock`, chargé paresseusement à la première
/// dépendance distante (un projet purement local ne lit ni ne crée de verrou).
struct LockState {
    path: PathBuf,
    entries: Option<BTreeMap<String, String>>,
    dirty: bool,
}

impl LockState {
    fn new(file_dir: &Path) -> Self {
        Self {
            path: file_dir.join(LOCKFILE_NAME),
            entries: None,
            dirty: false,
        }
    }

    fn entries_mut(&mut self) -> Result<&mut BTreeMap<String, String>, String> {
        if self.entries.is_none() {
            self.entries = Some(load_lockfile(&self.path)?);
        }
        Ok(self.entries.get_or_insert_with(BTreeMap::new))
    }

    fn flush(&self) -> Result<(), String> {
        if self.dirty
            && let Some(entries) = &self.entries
        {
            write_lockfile(&self.path, entries)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LockChange {
    Unchanged,
    Added,
    Updated,
}

/// Résultat d'une installation de paquet.
struct InstallOutcome {
    /// Chemin installé (dossier ou fichier) pour le suivi transitif.
    path: PathBuf,
    /// Évolution du verrou (pertinente pour les dépendances distantes).
    lock_change: LockChange,
    /// Vrai si les fichiers ont été posés lors de cet appel (`--force`,
    /// destination absente) ; faux si le paquet était déjà présent.
    freshly_installed: bool,
}

/// Installe un paquet (distant cloné, dossier local ou fichier `.ag` unique).
/// Rend le chemin installé (dossier ou fichier) pour le suivi transitif et
/// l'évolution éventuelle de `agni.lock`.
fn install_one(
    imp: &VersionedImport,
    file_dir: &Path,
    registry: &Path,
    options: FetchOptions,
    lock: &mut LockState,
) -> Result<InstallOutcome, String> {
    let label = format!("{}@{}", imp.repo, imp.version);
    let dest = package_install_path(file_dir, &imp.repo, &imp.version);
    if is_remote_repo(&imp.repo) {
        if imp.repo.ends_with(".ag") {
            return Err(format!(
                "paquet fichier distant non supporté : {label} (utilisez un dépôt distant)"
            ));
        }
        let locked_sha = lock.entries_mut()?.get(&label).cloned();
        let needs_clone =
            options.force || options.update_lock || !dest.is_dir() || locked_sha.is_none();
        if !needs_clone {
            return Ok(InstallOutcome {
                path: dest,
                lock_change: LockChange::Unchanged,
                freshly_installed: false,
            });
        }
        let packages_dir = dest.parent().unwrap_or(file_dir);
        fs::create_dir_all(packages_dir)
            .map_err(|e| format!("création de {packages_dir:?} : {e}"))?;
        let tmp = stage_path(packages_dir, "clone");
        if fs::symlink_metadata(&tmp).is_ok() {
            let _ = fs::remove_dir_all(&tmp);
        }
        let out = hardened_git()
            .args([
                "clone",
                "--depth",
                "1",
                "--no-recurse-submodules",
                "--branch",
                &imp.version,
                "--",
            ])
            .arg(&imp.repo)
            .arg(&tmp)
            .output()
            .map_err(|e| format!("lancement de `git clone` impossible : {e}"))?;
        if !out.status.success() {
            let _ = fs::remove_dir_all(&tmp);
            return Err(format!(
                "clonage distant échoué pour {label} : {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let resolved_sha = match read_clone_head_sha(&tmp, &label) {
            Ok(sha) => sha,
            Err(e) => {
                let _ = fs::remove_dir_all(&tmp);
                return Err(e);
            }
        };
        if let Some(expected_sha) = &locked_sha
            && expected_sha != &resolved_sha
            && !options.update_lock
        {
            let _ = fs::remove_dir_all(&tmp);
            return Err(format!(
                "intégrité rompue pour {label} : commit verrouillé dans {LOCKFILE_NAME} = {expected_sha}, commit distant trouvé = {resolved_sha} — installation refusée. Si ce changement est attendu, acceptez-le explicitement avec `agnic fetch --update-lock`"
            ));
        }
        let installed = install_dir(&tmp, &dest);
        let _ = fs::remove_dir_all(&tmp);
        installed?;
        let change = match locked_sha {
            None => {
                lock.entries_mut()?.insert(label, resolved_sha);
                lock.dirty = true;
                LockChange::Added
            }
            Some(ref expected_sha) if expected_sha != &resolved_sha => {
                lock.entries_mut()?.insert(label, resolved_sha);
                lock.dirty = true;
                LockChange::Updated
            }
            Some(_) => LockChange::Unchanged,
        };
        return Ok(InstallOutcome {
            path: dest,
            lock_change: change,
            freshly_installed: true,
        });
    }
    if imp.repo.ends_with(".ag") {
        // Source fichier unique : copie atomique vers le chemin assaini
        // `.agni-packages/<sanitized(tige)>@<version>.ag`.
        let src_file = registry.join(&imp.repo);
        if dest.is_file() && !options.force {
            return Ok(InstallOutcome {
                path: dest,
                lock_change: LockChange::Unchanged,
                freshly_installed: false,
            });
        }
        if has_symlink_component(registry, &imp.repo) {
            return Err(format!(
                "paquet refusé (lien symbolique) : {label} (cherché : {src_file:?})"
            ));
        }
        if !src_file.is_file() {
            return Err(format!(
                "paquet introuvable : {label} (cherché : {:?})",
                src_file
            ));
        }
        install_file(&src_file, &dest)?;
        return Ok(InstallOutcome {
            path: dest,
            lock_change: LockChange::Unchanged,
            freshly_installed: true,
        });
    }
    if dest.is_dir() && !options.force {
        return Ok(InstallOutcome {
            path: dest,
            lock_change: LockChange::Unchanged,
            freshly_installed: false,
        });
    }
    let src_pkg = registry.join(&imp.repo);
    if has_symlink_component(registry, &imp.repo) {
        return Err(format!(
            "paquet refusé (lien symbolique) : {label} (cherché : {src_pkg:?})"
        ));
    }
    if !src_pkg.is_dir() {
        return Err(format!(
            "paquet introuvable : {label} (cherché : {:?} — définissez AGNI_PACKAGES_DIR, défaut <dir>/packages)",
            src_pkg
        ));
    }
    install_dir(&src_pkg, &dest)?;
    Ok(InstallOutcome {
        path: dest,
        lock_change: LockChange::Unchanged,
        freshly_installed: true,
    })
}

/// Profondeur maximale de récursion de [`package_ag_files`] sous la racine du
/// paquet. Au-delà, les fichiers `.ag` ne sont plus suivis : les imports
/// versionnés plus profonds d'un paquet imbriqué n'ont pas à être installés
/// par `fetch` — ils sont résolus à la compilation, dans le `.agni-packages`
/// des ancêtres (voir la résolution d'imports du parseur).
const MAX_PACKAGE_IMPORT_DEPTH: usize = 4;

/// Fichiers `.ag` d'un paquet installé (suivi transitif, profondeur bornée à
/// [`MAX_PACKAGE_IMPORT_DEPTH`] — au-delà, les imports plus profonds d'un
/// paquet imbriqué sont résolus à la compilation —, sans suivre les liens
/// symboliques, ordre déterministe).
fn package_ag_files(dest: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if dest.is_file() {
        return vec![dest.to_path_buf()];
    }
    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        if depth > MAX_PACKAGE_IMPORT_DEPTH {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else { return };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                walk(&p, out, depth + 1);
            } else if ft.is_file() && p.extension().is_some_and(|e| e == "ag") {
                out.push(p);
            }
        }
    }
    walk(dest, &mut out, 0);
    out.sort();
    out
}

/// Installe dans `<dir>/.agni-packages/` chaque paquet versionné importé par
/// `file` et, transitoirement, par les modules locaux et les paquets
/// installés. Chaque `(repo, version)` n'est installé qu'une fois.
/// Rend les étiquettes des paquets réellement installés par cet appel :
/// un paquet déjà présent (et non `--force`) est omis de la liste.
pub fn fetch_imports_with_options(
    file: &Path,
    options: FetchOptions,
) -> Result<Vec<String>, String> {
    let file_dir = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let registry = registry_root(file);
    let mut lock = LockState::new(&file_dir);
    let mut installed: Vec<String> = Vec::new();
    let mut seen_pkgs: HashSet<(String, String)> = HashSet::new();
    let mut seen_files: HashSet<PathBuf> = HashSet::new();
    // File FIFO : la racine (`is_root = true`) est toujours traitée en premier,
    // puis les paquets installés et les modules locaux (`is_root = false`).
    let mut queue: VecDeque<(PathBuf, bool)> = VecDeque::from([(file.to_path_buf(), true)]);
    while let Some((f, is_root)) = queue.pop_front() {
        let key = fs::canonicalize(&f).unwrap_or_else(|_| f.clone());
        if !seen_files.insert(key) {
            continue;
        }
        let text =
            fs::read_to_string(&f).map_err(|e| format!("Impossible de lire {:?} : {e}", f))?;
        let tokens = Lexer::named(&f.to_string_lossy(), &text)
            .tokenize()
            .map_err(|d| d.message)?;
        let imports = collect_versioned_imports(&tokens)?;
        for imp in &imports {
            if !seen_pkgs.insert((imp.repo.clone(), imp.version.clone())) {
                continue;
            }
            let label = format!("{}@{}", imp.repo, imp.version);
            let outcome = install_one(imp, &file_dir, &registry, options, &mut lock)?;
            if !is_root && is_remote_repo(&imp.repo) {
                match outcome.lock_change {
                    LockChange::Added => {
                        eprintln!(
                            "⚠ dépendance distante non déclarée dans la racine : {label} (ajoutée au verrou)"
                        );
                    }
                    LockChange::Updated => {
                        eprintln!(
                            "⚠ dépendance distante non déclarée dans la racine : {label} (verrou mis à jour)"
                        );
                    }
                    LockChange::Unchanged => {}
                }
            }
            // Seules les vraies installations sont reportées : un paquet
            // déjà présent ne doit pas être annoncé comme « installé ».
            if outcome.freshly_installed {
                installed.push(label);
            }
            for pf in package_ag_files(&outcome.path) {
                queue.push_back((pf, false));
            }
        }
        // Modules locaux importés : leurs imports versionnés sont suivis.
        let dir = f
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        for w in tokens.windows(2) {
            if matches!(w[0].kind, TokenKind::Ayaata)
                && let TokenKind::StringLit(s) = &w[1].kind
                && !s.starts_with("std/")
                && !Path::new(s).is_absolute()
                && !s.contains('@')
            {
                let cand = dir.join(s);
                if cand.is_file() {
                    queue.push_back((cand, false));
                }
            }
        }
    }
    lock.flush()?;
    Ok(installed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(src: &str) -> Result<Vec<VersionedImport>, String> {
        let tokens = Lexer::new(src).tokenize().map_err(|d| d.message)?;
        collect_versioned_imports(&tokens)
    }

    #[test]
    fn scans_versioned_and_ignores_plain_imports() {
        let found = scan(
            "aayaata \"std/mula.ag\";\naayaata gfx from \"verlib@v1\";\naayaata \"util@v2.ag\";\n",
        )
        .unwrap();
        assert_eq!(
            found,
            vec![VersionedImport {
                nom: "gfx".to_string(),
                repo: "verlib".to_string(),
                version: "v1".to_string(),
            }]
        );
    }

    #[test]
    fn scans_remote_repo_and_sanitizes() {
        let found = scan("aayaata gfx from \"https://github.com/raj/agni@v1\";").unwrap();
        assert_eq!(found[0].repo, "https://github.com/raj/agni");
        assert!(is_remote_repo(&found[0].repo));
        let san = sanitized_package_name(&found[0].repo);
        assert!(san.starts_with("https___github.com_raj_agni-"), "{san}");
        assert_eq!(san.len(), "https___github.com_raj_agni".len() + 9);
        assert!(scan("aayaata gfx from \"https://x/../evil@v1\";").is_err());
        assert!(scan("aayaata gfx from \"-evil@v1\";").is_err());
    }

    #[test]
    fn rejects_bad_version() {
        assert!(scan("aayaata gfx from \"verlib@vX\";").is_err());
        assert!(scan("aayaata gfx from \"verlib\";").is_err());
    }

    #[test]
    fn rejects_unsafe_repos() {
        for bad in [
            "http://github.com/raj/agni",     // clair refusé
            "https://user:pass@github.com/r", // identifiants intégrés
            "https://github.com/%2e%2e/evil", // segment encodé
            "git@github.com",                 // sans `:` : chemin local pour git
            "git@github.com/../secret",
            "git@-host:path",
            ".",
            "..",
            ".ag",
            "C:evil",
            "paquet\\evil",
        ] {
            assert!(
                scan(&format!("aayaata gfx from \"{bad}@v1\";")).is_err(),
                "accepté à tort : {bad}"
            );
        }
        // Un paquet local à segments et un dépôt distant bien formés passent.
        assert!(scan("aayaata gfx from \"sous/paquet@v1\";").is_ok());
        assert!(scan("aayaata gfx from \"git@github.com:raj/agni@v1\";").is_ok());
        assert!(scan("aayaata gfx from \"https://github.com:443/raj/agni@v1\";").is_ok());
    }

    #[test]
    fn sanitized_names_do_not_collide() {
        // Même assainissement, dépôts distincts : suffixes différents.
        let a = sanitized_package_name("https://a/b");
        let b = sanitized_package_name("https://a_b");
        assert_ne!(a, b, "{a} vs {b}");
        assert_eq!(a.len(), b.len());
    }

    #[test]
    fn package_install_path_sanitizes_dirs_and_single_files_without_collision() {
        let root = Path::new("/proj");
        assert_eq!(
            package_install_path(root, "verlib", "v1"),
            root.join(".agni-packages")
                .join(format!("{}@v1", sanitized_package_name("verlib")))
        );
        let f1 = package_install_path(root, "sous/util.ag", "v1");
        let f2 = package_install_path(root, "sous_util.ag", "v1");
        let dir = package_install_path(root, "sous/util", "v1");
        assert_eq!(f1.parent(), Some(root.join(".agni-packages").as_path()));
        assert_eq!(f2.parent(), Some(root.join(".agni-packages").as_path()));
        assert_ne!(f1, f2);
        assert_ne!(f1, dir);
        assert!(f1.to_string_lossy().ends_with("@v1.ag"));
        assert!(!dir.to_string_lossy().ends_with(".ag"));
    }

    #[test]
    fn lockfile_roundtrip_is_deterministic_and_validates_shas() {
        let mut entries = BTreeMap::new();
        let sha1 = "a".repeat(40);
        let sha2 = "b".repeat(64);
        entries.insert("https://example.com/z@v1".to_string(), sha1.clone());
        entries.insert("https://example.com/a@v2".to_string(), sha2.clone());
        let formatted = format_lockfile(&entries).unwrap();
        assert_eq!(
            formatted,
            format!(
                "{{\n  \"https://example.com/a@v2\": \"{sha2}\",\n  \"https://example.com/z@v1\": \"{sha1}\"\n}}\n"
            )
        );
        assert!(is_valid_commit_sha(&sha1));
        assert!(is_valid_commit_sha(&sha2));
        assert!(!is_valid_commit_sha("abc123"));
        assert!(!is_valid_commit_sha(&"z".repeat(40)));
    }
}
