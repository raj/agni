//! `agnic fetch` : scanne les imports versionnés d'un programme et installe
//! les paquets depuis un registre **local** (`AGNI_PACKAGES_DIR`, défaut
//! `<dir du fichier>/packages`) ou distant (`https://…` ou `git@…` cloné via
//! `git clone --branch <version>`, configuration git neutralisée) vers
//! `<dir>/.agni-packages/`, où la résolution d'import versionné les retrouve
//! en repli. Les dépendances transitives (imports versionnés des paquets
//! installés et des modules locaux) sont suivies.

use crate::lexer::Lexer;
use crate::token::{Token, TokenKind};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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
        if authority.contains('@') {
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
    file.parent().unwrap_or(Path::new(".")).join("packages")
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

/// Installe un paquet (distant cloné, dossier local ou fichier `.ag` unique).
/// Rend le chemin installé (dossier ou fichier) pour le suivi transitif.
fn install_one(
    imp: &VersionedImport,
    file_dir: &Path,
    registry: &Path,
    force: bool,
) -> Result<PathBuf, String> {
    let label = format!("{}@{}", imp.repo, imp.version);
    let dest = file_dir.join(".agni-packages").join(format!(
        "{}@{}",
        sanitized_package_name(&imp.repo),
        imp.version
    ));
    if is_remote_repo(&imp.repo) {
        if imp.repo.ends_with(".ag") {
            return Err(format!(
                "paquet fichier distant non supporté : {label} (utilisez un dépôt distant)"
            ));
        }
        if dest.is_dir() && !force {
            return Ok(dest);
        }
        let tmp = file_dir.join(".agni-packages").join(format!(
            "{}@{}.tmp{}",
            sanitized_package_name(&imp.repo),
            imp.version,
            std::process::id()
        ));
        if let Some(parent) = tmp.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("création de {parent:?} : {e}"))?;
        }
        if tmp.exists() {
            let _ = fs::remove_dir_all(&tmp);
        }
        // Clonage durci : configuration utilisateur neutralisée (pas de
        // `insteadOf`, de sous-modules récursifs ni de filtres smudge), seuls
        // https/ssh, pas de redirection automatique, pas de symlinks.
        let hooks = if cfg!(windows) { "NUL" } else { "/dev/null" };
        let out = Command::new("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                if cfg!(windows) { "NUL" } else { "/dev/null" },
            )
            .env("GIT_ALLOW_PROTOCOL", "https:ssh")
            .args([
                "-c",
                "core.symlinks=false",
                "-c",
                &format!("core.hooksPath={hooks}"),
                "-c",
                "http.followRedirects=false",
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
        let installed = install_dir(&tmp, &dest);
        let _ = fs::remove_dir_all(&tmp);
        installed?;
        return Ok(dest);
    }
    if imp.repo.ends_with(".ag") {
        // Source fichier unique : copie atomique vers
        // .agni-packages/<repo-sans-.ag>@<version>.ag
        let src_file = registry.join(&imp.repo);
        let dest_file = file_dir.join(".agni-packages").join(format!(
            "{}@{}.ag",
            &imp.repo[..imp.repo.len() - 3],
            imp.version
        ));
        if dest_file.exists() && !force {
            return Ok(dest_file);
        }
        if is_symlink(&src_file) {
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
        install_file(&src_file, &dest_file)?;
        return Ok(dest_file);
    }
    if dest.is_dir() && !force {
        return Ok(dest);
    }
    let src_pkg = registry.join(&imp.repo);
    if is_symlink(&src_pkg) {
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
    Ok(dest)
}

/// Fichiers `.ag` d'un paquet installé (suivi transitif, profondeur bornée,
/// sans suivre les liens symboliques).
fn package_ag_files(dest: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if dest.is_file() {
        return vec![dest.to_path_buf()];
    }
    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        if depth > 4 {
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
    out
}

/// Installe dans `<dir>/.agni-packages/` chaque paquet versionné importé par
/// `file` et, transitoirement, par les modules locaux et les paquets
/// installés. Chaque `(repo, version)` n'est installé qu'une fois.
/// Rend les étiquettes installées (`repo@version`).
pub fn fetch_imports(file: &Path, force: bool) -> Result<Vec<String>, String> {
    let file_dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
    let registry = registry_root(file);
    let mut installed: Vec<String> = Vec::new();
    let mut seen_pkgs: HashSet<(String, String)> = HashSet::new();
    let mut seen_files: HashSet<PathBuf> = HashSet::new();
    let mut queue: Vec<PathBuf> = vec![file.to_path_buf()];
    while let Some(f) = queue.pop() {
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
            let dest = install_one(imp, &file_dir, &registry, force)?;
            installed.push(format!("{}@{}", imp.repo, imp.version));
            for pf in package_ag_files(&dest) {
                queue.push(pf);
            }
        }
        // Modules locaux importés : leurs imports versionnés sont suivis.
        let dir = f.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        for w in tokens.windows(2) {
            if matches!(w[0].kind, TokenKind::Ayaata)
                && let TokenKind::StringLit(s) = &w[1].kind
                && !s.starts_with("std/")
                && !Path::new(s).is_absolute()
                && !s.contains('@')
            {
                let cand = dir.join(s);
                if cand.is_file() {
                    queue.push(cand);
                }
            }
        }
    }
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
}
