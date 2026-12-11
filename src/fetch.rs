//! `agnic fetch` : scanne les imports versionnés d'un programme et copie
//! les paquets depuis un registre **local** (`AGNI_PACKAGES_DIR`, défaut
//! `<dir du fichier>/packages`) vers `<dir>/.agni-packages/`, où la
//! résolution d'import versionné les retrouve en repli. Un `repo` distant
//! (`https://…` ou `git@…`, P3) est cloné via `git clone --branch <version>`.

use crate::lexer::Lexer;
use crate::token::{Token, TokenKind};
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

/// `repo` désigne-t-il un dépôt distant (URL https/http ou forme ssh `git@`) ?
pub fn is_remote_repo(repo: &str) -> bool {
    repo.starts_with("https://") || repo.starts_with("http://") || repo.starts_with("git@")
}

fn valid_remote_repo(repo: &str) -> bool {
    is_remote_repo(repo)
        && !repo.starts_with('-')
        && !repo.contains('\\')
        && repo.bytes().all(|b| b.is_ascii_graphic())
        && !repo.split('/').any(|seg| seg == "..")
}

/// Nom de répertoire sûr pour un paquet : tout caractère hors
/// `[A-Za-z0-9._-]` devient `_` (partagé avec la résolution d'imports).
pub fn sanitized_package_name(repo: &str) -> String {
    repo.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect()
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
            let valid_repo = valid_remote_repo(repo)
                || (!repo.is_empty()
                    && !repo.starts_with('-')
                    && !Path::new(repo).is_absolute()
                    && !repo.contains("..")
                    && !repo.contains('/')
                    && !repo.contains('\\'));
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
        } else {
            fs::copy(&from, &to).map_err(|e| format!("copie de {from:?} vers {to:?} : {e}"))?;
        }
    }
    Ok(())
}

/// Installe dans `<dir>/.agni-packages/` chaque paquet versionné
/// importé par `file`, copié depuis le registre local.
/// Rend les étiquettes installées (`repo@version`).
pub fn fetch_imports(file: &Path, force: bool) -> Result<Vec<String>, String> {
    let text =
        fs::read_to_string(file).map_err(|e| format!("Impossible de lire {:?} : {e}", file))?;
    let tokens = Lexer::named(&file.to_string_lossy(), &text)
        .tokenize()
        .map_err(|d| d.message)?;
    let imports = collect_versioned_imports(&tokens)?;
    let file_dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
    let registry = registry_root(file);
    let mut installed = Vec::new();
    for imp in &imports {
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
                installed.push(label);
                continue;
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
            let out = Command::new("git")
                .env("GIT_TERMINAL_PROMPT", "0")
                .args(["clone", "--depth", "1", "--branch", &imp.version, "--"])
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
            if dest.exists() {
                fs::remove_dir_all(&dest)
                    .map_err(|e| format!("suppression de {dest:?} (--force) : {e}"))?;
            }
            copy_recursive(&tmp, &dest)?;
            let _ = fs::remove_dir_all(&tmp);
            installed.push(label);
            continue;
        }
        if imp.repo.ends_with(".ag") {
            // Source fichier unique : copie vers .agni-packages/<repo>@<version>.ag-dir
            let src_file = registry.join(&imp.repo);
            let dest_file = file_dir.join(".agni-packages").join(format!(
                "{}@{}.ag",
                &imp.repo[..imp.repo.len() - 3],
                imp.version
            ));
            if dest_file.exists() && !force {
                installed.push(label);
                continue;
            }
            if !src_file.is_file() {
                return Err(format!(
                    "paquet introuvable : {label} (cherché : {:?})",
                    src_file
                ));
            }
            if let Some(parent) = dest_file.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("création de {parent:?} : {e}"))?;
            }
            fs::copy(&src_file, &dest_file)
                .map_err(|e| format!("copie de {src_file:?} vers {dest_file:?} : {e}"))?;
            installed.push(label);
            continue;
        }
        if dest.is_dir() && !force {
            installed.push(label);
            continue;
        }
        let src_pkg = registry.join(&imp.repo);
        if !src_pkg.is_dir() {
            return Err(format!(
                "paquet introuvable : {label} (cherché : {:?} — définissez AGNI_PACKAGES_DIR, défaut <dir>/packages)",
                src_pkg
            ));
        }
        if dest.exists() {
            fs::remove_dir_all(&dest)
                .map_err(|e| format!("suppression de {dest:?} (--force) : {e}"))?;
        }
        copy_recursive(&src_pkg, &dest)?;
        installed.push(label);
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
        assert_eq!(
            sanitized_package_name(&found[0].repo),
            "https___github.com_raj_agni"
        );
        assert!(scan("aayaata gfx from \"https://x/../evil@v1\";").is_err());
        assert!(scan("aayaata gfx from \"-evil@v1\";").is_err());
    }

    #[test]
    fn rejects_bad_version() {
        assert!(scan("aayaata gfx from \"verlib@vX\";").is_err());
        assert!(scan("aayaata gfx from \"verlib\";").is_err());
    }
}
