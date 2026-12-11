//! `agnic fetch` (vague 1 locale, `docs/PLAN_P2AV.md`) : scanne les
//! imports versionnés d'un programme et copie les paquets depuis un
//! registre **local** (`AGNI_PACKAGES_DIR`, défaut
//! `<dir du fichier>/packages`) vers `<dir>/.agni-packages/`, où la
//! résolution d'import versionné les retrouve en repli.
//! Aucun réseau en vague 1.

use crate::lexer::Lexer;
use crate::token::{Token, TokenKind};
use std::fs;
use std::path::{Path, PathBuf};

/// Un import versionné relevé dans un source.
#[derive(Debug, Clone, PartialEq)]
pub struct VersionedImport {
    pub nom: String,
    pub repo: String,
    pub version: String,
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
            let valid_repo = !repo.is_empty()
                && !Path::new(repo).is_absolute()
                && !repo.contains("..")
                && !repo.contains('/')
                && !repo.contains('\\');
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
        let dest = file_dir
            .join(".agni-packages")
            .join(format!("{}@{}", imp.repo, imp.version));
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
    fn rejects_bad_version() {
        assert!(scan("aayaata gfx from \"verlib@vX\";").is_err());
        assert!(scan("aayaata gfx from \"verlib\";").is_err());
    }
}
