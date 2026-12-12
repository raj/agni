//! Pilote de compilation Agni : frontend (lexer → parser → typechecker),
//! génération LLVM IR, puis chaîne native `llc` (IR → objet) et `gcc`
//! (édition de liens avec le runtime C embarqué).
//!
//! Tous les fichiers intermédiaires (.ll, .o, runtime, binaire de `run`)
//! vivent dans un répertoire temporaire UNIQUE par compilation, supprimé
//! dans tous les cas (succès comme échec) par une garde RAII ([`TempDir`]).
//! Le runtime C est compilé une seule fois en objet et mis en cache
//! (voir `runtime_object`).

use crate::ast::Program;
use crate::codegen::CodeGen;
use crate::diag::{self, Diag, Err, Span};
use crate::lexer::Lexer;
use crate::parser::{Parser, std_dir};
use crate::typechecker::TypeChecker;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const RUNTIME_C: &str = include_str!("../runtime/runtime.c");
const UNICODE_DECOMP_H: &str = include_str!("../runtime/unicode_decomp.h");

/// Source runtime complète : l'en-tête de tables Unicode est inliné à la
/// place de son `#include` (le runtime est compilé seul, en temporaire).
fn runtime_source() -> String {
    RUNTIME_C.replacen("#include \"unicode_decomp.h\"", UNICODE_DECOMP_H, 1)
}

/// Version du compilateur, intégrée à la clé du cache du runtime.
const AGNIC_VERSION: &str = env!("CARGO_PKG_VERSION");

// ---------------------------------------------------------------------------
// Niveau d'optimisation
// ---------------------------------------------------------------------------

/// Niveau d'optimisation demandé avec `-O`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptLevel {
    O0,
    O1,
    O2,
    O3,
    /// Optimisation pour la taille (`-O s`).
    Os,
    /// Optimisation agressive pour la taille (`-O z`).
    Oz,
}

impl OptLevel {
    /// Analyse la valeur de `-O` : `0`, `1`, `2`, `3`, `s`, `z` (préfixes
    /// `O`/`-O` tolérés, insensible à la casse). Toute autre valeur est une
    /// erreur (auparavant elle devenait `-O2` en silence).
    pub fn parse(s: &str) -> Result<OptLevel, String> {
        let t = s.trim();
        let t = t
            .strip_prefix("-O")
            .or_else(|| t.strip_prefix("-o"))
            .or_else(|| t.strip_prefix('O'))
            .or_else(|| t.strip_prefix('o'))
            .unwrap_or(t);
        match t.to_ascii_lowercase().as_str() {
            "0" => Ok(OptLevel::O0),
            "1" => Ok(OptLevel::O1),
            "2" => Ok(OptLevel::O2),
            "3" => Ok(OptLevel::O3),
            "s" => Ok(OptLevel::Os),
            "z" => Ok(OptLevel::Oz),
            _ => Result::Err(format!(
                "niveau d'optimisation invalide '{}' (valeurs acceptées : 0, 1, 2, 3, s, z)",
                s
            )),
        }
    }

    /// Drapeau passé à `llc`. `llc` ne connaît que `-O0` à `-O3` (il rejette
    /// `-Os`/`-Oz` : « invalid optimization level ») ; l'optimisation pour la
    /// taille relève des attributs de fonction (`optsize`/`minsize`) que le
    /// codegen n'émet pas. `s` et `z` utilisent donc `-O2` côté `llc`.
    pub fn llc_flag(self) -> &'static str {
        match self {
            OptLevel::O0 => "-O0",
            OptLevel::O1 => "-O1",
            OptLevel::O2 | OptLevel::Os | OptLevel::Oz => "-O2",
            OptLevel::O3 => "-O3",
        }
    }

    /// Drapeau passé à `opt` (passe d'optimisation IR avant `llc`) :
    /// `opt` connaît nativement `-Os`/`-Oz`.
    pub fn opt_flag(self) -> &'static str {
        match self {
            OptLevel::O0 => "-O0",
            OptLevel::O1 => "-O1",
            OptLevel::O2 => "-O2",
            OptLevel::O3 => "-O3",
            OptLevel::Os => "-Os",
            OptLevel::Oz => "-Oz",
        }
    }

    /// Drapeau passé à `gcc` (compilation du runtime C). `z` est volontairement
    /// mappé sur `-Os` (`-Oz` n'existe qu'à partir de GCC 12).
    pub fn gcc_flag(self) -> &'static str {
        match self {
            OptLevel::O0 => "-O0",
            OptLevel::O1 => "-O1",
            OptLevel::O2 => "-O2",
            OptLevel::O3 => "-O3",
            OptLevel::Os | OptLevel::Oz => "-Os",
        }
    }
}

impl fmt::Display for OptLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            OptLevel::O0 => "-O0",
            OptLevel::O1 => "-O1",
            OptLevel::O2 => "-O2",
            OptLevel::O3 => "-O3",
            OptLevel::Os => "-Os",
            OptLevel::Oz => "-Oz",
        };
        f.write_str(s)
    }
}

// ---------------------------------------------------------------------------
// Options & pilote
// ---------------------------------------------------------------------------

pub struct CompilerOptions {
    pub input_file: PathBuf,
    pub output_file: Option<PathBuf>,
    pub emit_llvm: bool,
    pub opt_level: OptLevel,
    /// Active les vérifications arithmétiques à l'exécution (débordement i64).
    /// Également impliqué par `-O 0`.
    pub debug_checks: bool,
    /// Produire une bibliothèque partagée (.so) des fonctions `export` (P3) :
    /// `main` devient optionnel.
    pub shared: bool,
}

pub struct Compiler;

impl Compiler {
    /// Compile `input_file` en exécutable natif ; renvoie le chemin du binaire.
    pub fn compile(options: CompilerOptions) -> Result<PathBuf, Diag> {
        // Sous Windows, échouer avant toute chasse aux outils LLVM : le
        // runtime natif n'y est pas porté (voir `ensure_runtime_portable`).
        ensure_runtime_portable()?;
        let output_bin = match options.output_file.as_deref() {
            Some(o) => resolve_output_path(&options.input_file, Some(o))?,
            None if options.shared => {
                let stem = options.input_file.file_stem().unwrap_or_default();
                let ext = if cfg!(windows) {
                    "dll"
                } else if cfg!(target_os = "macos") {
                    "dylib"
                } else {
                    "so"
                };
                // Dans le répertoire courant, via les mêmes garde-fous que
                // les autres sorties (pas d'écrasement de la source).
                resolve_output_path(
                    &options.input_file,
                    Some(&PathBuf::from(format!(
                        "{}.{}",
                        stem.to_string_lossy(),
                        ext
                    ))),
                )?
            }
            None => resolve_output_path(&options.input_file, None)?,
        };
        let ll_dest = if options.emit_llvm {
            let ll = llvm_ir_path_for(&output_bin);
            ensure_not_input(&options.input_file, &ll)?;
            Some(ll)
        } else {
            None
        };

        let tmp = TempDir::new("agni")
            .map_err(|e| format!("Impossible de créer le répertoire temporaire : {}", e))?;
        build(
            &options.input_file,
            &output_bin,
            options.opt_level,
            options.debug_checks,
            options.shared,
            ll_dest.as_deref(),
            &tmp,
        )?;
        Ok(output_bin)
        // `tmp` est supprimé ici (et aussi sur chaque `?` ci-dessus).
    }

    /// Vérifie la syntaxe et le typage sans produire de binaire.
    pub fn check(input_file: &Path) -> Result<(), Diag> {
        frontend(input_file).map(|_| ())
    }

    /// Compile dans un répertoire temporaire puis exécute le programme
    /// (stdin/stdout/stderr hérités). Rien n'est écrit sur stdout par le
    /// compilateur lui-même : seuls les messages d'erreur vont sur stderr.
    /// Renvoie le statut de sortie du programme (voir [`exit_code_for`]).
    pub fn run(
        input_file: &Path,
        debug_checks: bool,
        args: &[OsString],
    ) -> Result<ExitStatus, Diag> {
        // Cache de binaires (P3) : un second `agnic run` du même source
        // (mêmes sources importées et stdlib) réutilise le binaire compilé.
        let cached = cached_run_bin(input_file, debug_checks);
        if let Some(bin) = cached
            .as_ref()
            .filter(|p| p.is_file() && fs::metadata(p).is_ok_and(|m| m.len() > 0))
        {
            return Command::new(bin).args(args).status().map_err(|e| {
                Diag::error(format!("Erreur lors de l'exécution du binaire : {}", e))
            });
        }
        let tmp = TempDir::new("agni-run")
            .map_err(|e| format!("Impossible de créer le répertoire temporaire : {}", e))?;
        let bin = tmp.path().join("programme");
        build(
            input_file,
            &bin,
            OptLevel::O2,
            debug_checks,
            false,
            None,
            &tmp,
        )?;
        if let Some(cache_path) = &cached
            && let Some(parent) = cache_path.parent()
        {
            let _ = ensure_cache_dir(parent);
            // Publication atomique (copie vers fichier temporaire + rename) :
            // évite ETXTBSY ou binaire tronqué en cas d'exécutions parallèles.
            static RUN_STAGE_SEQ: AtomicU64 = AtomicU64::new(0);
            let staged = parent.join(format!(
                ".run-tmp-{}-{}",
                std::process::id(),
                RUN_STAGE_SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            if fs::copy(&bin, &staged).is_ok() {
                if fs::rename(&staged, cache_path).is_err() {
                    let _ = fs::remove_file(&staged);
                }
            } else {
                let _ = fs::remove_file(&staged);
            }
        }

        Command::new(&bin)
            .args(args)
            .status()
            .map_err(|e| Diag::error(format!("Erreur lors de l'exécution du binaire : {}", e)))
        // `tmp` (et donc le binaire) est supprimé après la fin du programme.
    }

    /// Exécution JIT en mémoire (P3) : IR Agni + runtime C compilé en bitcode
    /// LLVM (`clang -emit-llvm`), liés (`llvm-link`) puis exécutés par `lli`
    /// (JITLink) — aucun `llc` ni lien d'exécutable natif.
    pub fn run_jit(
        input_file: &Path,
        debug_checks: bool,
        args: &[OsString],
    ) -> Result<ExitStatus, Diag> {
        let tmp = TempDir::new("agni-jit")
            .map_err(|e| format!("Impossible de créer le répertoire temporaire : {}", e))?;
        let (ast, bounds) = frontend_info(input_file, false)?;
        diag::set_current(Span::NONE);
        let mut cg = CodeGen::new(debug_checks);
        cg.set_proven_bounds(bounds);
        let ir = cg.generate(&ast)?;
        let ll_path = tmp.path().join("module.ll");
        fs::write(&ll_path, &ir).map_err(|e| {
            format!(
                "Impossible d'écrire le fichier LLVM IR {:?}: {}",
                ll_path, e
            )
        })?;
        let runtime_c = tmp.path().join("agni_runtime.c");
        fs::write(&runtime_c, runtime_source())
            .map_err(|e| format!("Impossible d'écrire le runtime C temporaire : {}", e))?;
        let runtime_ll = ensure_runtime_ll(&tmp, &runtime_c)?;
        let merged = tmp.path().join("merged.ll");
        let llvm_link = find_jit_tool("AGNI_LLVM_LINK", &["llvm-link", "llvm-link-21"])?;
        run_tool(
            Command::new(&llvm_link)
                .arg(&ll_path)
                .arg(&runtime_ll)
                .arg("-S")
                .arg("-o")
                .arg(&merged),
            "llvm-link",
        )?;
        let lli = find_jit_tool("AGNI_LLI", &["lli", "lli-21"])?;
        let mut cmd = Command::new(&lli);
        // Bibliothèques des blocs `extern "lib"` : chargées avant le module,
        // comme `-l<lib>` au lien natif (validation identique à `build`).
        let mut libs: Vec<&str> = Vec::new();
        for e in &ast.extern_fns {
            if let Some(lib) = e.lib.as_deref()
                && !libs.contains(&lib)
            {
                libs.push(lib);
            }
        }
        for lib in libs {
            let valid_lib = !lib.is_empty()
                && !lib.starts_with('-')
                && !lib.starts_with('.')
                && lib
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
            if !valid_lib {
                return Err(Diag::from(format!(
                    "Nom de bibliothèque externe invalide : '{}'",
                    lib
                )));
            }
            let soname = if cfg!(windows) {
                format!("{lib}.dll")
            } else if cfg!(target_os = "macos") {
                format!("lib{lib}.dylib")
            } else {
                format!("lib{lib}.so")
            };
            if cfg!(target_os = "linux") {
                // Sous glibc, `libm.so` est un script de l'éditeur de liens
                // (pas un ELF) : `lli --dlopen` échoue dessus. Ne charger que
                // l'objet ELF effectif ; sans candidat, omettre `--dlopen` —
                // `lli` résout les symboles depuis le processus.
                if let Some(real) = resolve_shared_object(&soname) {
                    cmd.arg(format!("--dlopen={}", real.display()));
                }
            } else {
                cmd.arg(format!("--dlopen={soname}"));
            }
        }
        cmd.arg(&merged)
            .args(args)
            .status()
            .map_err(|e| Diag::error(format!("Erreur lors de l'exécution JIT (lli) : {}", e)))
    }
}

/// Chemin réel d'un objet partagé pour `lli --dlopen` : candidat direct,
/// sinon résolution via `ldconfig -p` (le fichier doit commencer par la
/// magie ELF — un script d'éditeur de liens glibc est exclu). `None` si
/// rien de chargeable n'est trouvé.
fn resolve_shared_object(soname: &str) -> Option<PathBuf> {
    fn is_elf(p: &Path) -> bool {
        std::fs::read(p)
            .map(|b| b.starts_with(&[0x7f, b'E', b'L', b'F']))
            .unwrap_or(false)
    }
    let direct = PathBuf::from(soname);
    if is_elf(&direct) {
        return Some(direct);
    }
    let out = Command::new("ldconfig")
        .arg("-p")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if let Some(idx) = line.find(" => ") {
            let path = line[idx + 4..].trim();
            let name = Path::new(path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            if name.starts_with(soname) {
                let p = PathBuf::from(path);
                if is_elf(&p) {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn find_jit_tool(env_name: &str, names: &[&str]) -> Result<PathBuf, Diag> {
    if let Some(v) = std::env::var_os(env_name).filter(|v| !v.is_empty()) {
        let p = PathBuf::from(&v);
        let found = if p.is_absolute() || p.components().count() > 1 {
            is_executable(&p).then_some(p)
        } else {
            search_path(&v)
        };
        return found.ok_or_else(|| {
            Diag::error(format!(
                "{env_name}={:?} ne désigne pas un exécutable (chemin inexistant ou non exécutable)",
                v
            ))
        });
    }
    for name in names {
        if let Some(p) = search_path(OsStr::new(name)) {
            return Ok(p);
        }
    }
    for ver in [21, 20, 19, 18, 17] {
        for name in names {
            let p = PathBuf::from(format!("/usr/lib/llvm-{ver}/bin/{name}"));
            if is_executable(&p) {
                return Ok(p);
            }
        }
    }
    if let Some(llc) = llc_from_rustc_sysroot()
        && let Some(dir) = llc.parent()
    {
        for name in names {
            let p = dir.join(name);
            if is_executable(&p) {
                return Ok(p);
            }
        }
    }
    Err(Diag::error(format!(
        "Outil JIT introuvable ({}) : installez LLVM (lli/clang/llvm-link) ou utilisez `agnic run` sans --jit",
        names.join(", ")
    )))
}

fn ensure_runtime_ll(tmp: &TempDir, runtime_c: &Path) -> Result<PathBuf, Diag> {
    ensure_runtime_portable()?;
    let clang = find_jit_tool("AGNI_CLANG", &["clang", "clang-21"])?;
    let cache_path = if cache_disabled() {
        None
    } else {
        cache_dir().map(|d| {
            let key = runtime_cache_key(&runtime_source(), "jit-llvm", AGNIC_VERSION);
            d.join(format!("runtime-{key:016x}.ll"))
        })
    };
    if let Some(p) = &cache_path
        && p.is_file()
        && fs::metadata(p).is_ok_and(|m| m.len() > 0)
    {
        return Ok(p.clone());
    }
    let out_ll = tmp.path().join("runtime.ll");
    run_tool(
        Command::new(&clang)
            .args(["-emit-llvm", "-S", "-fPIC", "-pthread", "-O2"])
            .arg(runtime_c)
            .arg("-o")
            .arg(&out_ll),
        "clang (bitcode runtime)",
    )?;
    if let Some(cache_path) = &cache_path
        && let Some(parent) = cache_path.parent()
    {
        let _ = ensure_cache_dir(parent);
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let staged = parent.join(format!(
            ".runtime-tmp-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        if fs::copy(&out_ll, &staged).is_ok() {
            if fs::rename(&staged, cache_path).is_err() {
                let _ = fs::remove_file(&staged);
            }
        } else {
            let _ = fs::remove_file(&staged);
        }
        if cache_path.is_file() {
            return Ok(cache_path.clone());
        }
    }
    Ok(out_ll)
}

/// Fichiers réellement importés par `start` (graphe des `aayaata`, imports
/// relatifs, absolus, `std/…` et versionnés résolus dans `.agni-packages`),
/// sans parcours aveugle du répertoire parent : un import `../lib.ag` ou un
/// paquet téléchargé doit invalider le cache, et scanner tout un arbre
/// (ou un fichier absent sous `/`) tout simplement ne doit pas arriver.
fn collect_run_imports(start: &Path) -> Vec<PathBuf> {
    use crate::token::TokenKind;

    fn versioned_candidates(dir: &Path, nom: &str, repo: &str, version: &str) -> Vec<PathBuf> {
        let base = dir.join(".agni-packages").join(format!(
            "{}@{}",
            crate::fetch::sanitized_package_name(repo),
            version
        ));
        let mut v = vec![base.join(format!("{}.ag", nom)), base.join("main.ag")];
        if base.is_dir()
            && let Ok(rd) = fs::read_dir(&base)
        {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.extension().is_some_and(|e| e == "ag") {
                    v.push(p);
                }
            }
        }
        v
    }

    fn plain_candidates(dir: &Path, s: &str) -> Vec<PathBuf> {
        if let Some(rest) = s.strip_prefix("std/") {
            return vec![std_dir().join(rest)];
        }
        let path = Path::new(s);
        if path.is_absolute() {
            return vec![path.to_path_buf()];
        }
        // Forme fichier versionnée : `aayaata "util@v2.ag";`
        if let Some((name, version)) = s.rsplit_once('@')
            && version
                .trim_start_matches('v')
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.')
            && !version.is_empty()
        {
            let single = name.trim_end_matches(".ag");
            let mut v = versioned_candidates(dir, single, single, version);
            v.push(
                dir.join(".agni-packages")
                    .join(format!("{}@{}.ag", single, version)),
            );
            return v;
        }
        vec![dir.join(s)]
    }

    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut out: Vec<PathBuf> = Vec::new();
    let mut stack: Vec<PathBuf> = vec![start.to_path_buf()];
    while let Some(f) = stack.pop() {
        let key = fs::canonicalize(&f).unwrap_or_else(|_| f.clone());
        if !visited.insert(key) {
            continue;
        }
        out.push(f.clone());
        let Ok(src) = fs::read_to_string(&f) else {
            continue;
        };
        let Ok(tokens) = Lexer::named(&f.to_string_lossy(), &src).tokenize() else {
            continue;
        };
        let dir = f
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        if let Ok(vers) = crate::fetch::collect_versioned_imports(&tokens) {
            for v in vers {
                for cand in versioned_candidates(&dir, &v.nom, &v.repo, &v.version) {
                    if cand.is_file() {
                        stack.push(cand);
                    }
                }
            }
        }
        for w in tokens.windows(2) {
            if matches!(w[0].kind, TokenKind::Ayaata)
                && let TokenKind::StringLit(s) = &w[1].kind
            {
                for cand in plain_candidates(&dir, s) {
                    if cand.is_file() {
                        stack.push(cand);
                    }
                }
            }
        }
        if out.len() > 512 {
            break;
        }
    }
    out
}

/// Crée le répertoire de cache en mode `0700` (Unix) : un binaire en cache
/// est exécuté sans vérification cryptographique, son emplacement ne doit
/// pas être accessible en écriture à d'autres utilisateurs.
fn ensure_cache_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(dir)
    }
}

/// Clé du cache `agnic run` : FNV-1a sur la version, le mode debug, le runtime
/// embarqué et le contenu des fichiers réellement importés par le programme
/// (graphe des imports, stdlib comprise). `None` si le cache est désactivé,
/// si le fichier d'entrée est absent ou illisible.
fn cached_run_bin(input_file: &Path, debug_checks: bool) -> Option<PathBuf> {
    if cache_disabled() || !input_file.is_file() {
        return None;
    }
    let dir = cache_dir()?;
    fn collect_ag(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        if depth > 4 {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else { return };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for entry in entries {
            // `file_type` ne suit pas les liens symboliques : pas de cycle.
            let Ok(ft) = fs::symlink_metadata(&entry).map(|m| m.file_type()) else {
                continue;
            };
            if ft.is_dir() {
                collect_ag(&entry, out, depth + 1);
            } else if ft.is_file() && entry.extension().is_some_and(|e| e == "ag") {
                out.push(entry);
            }
        }
    }
    let mut files: std::collections::BTreeSet<PathBuf> = std::collections::BTreeSet::new();
    files.extend(collect_run_imports(input_file));
    let mut std_files = Vec::new();
    collect_ag(&std_dir(), &mut std_files, 0);
    files.extend(std_files);

    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for &b in (bytes.len() as u64).to_le_bytes().iter().chain(bytes) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    feed(b"agni-run-v4");
    feed(AGNIC_VERSION.as_bytes());
    // Le binaire lié embarque le runtime : tout changement de `runtime.c`
    // doit invalider le cache (la version seule ne suffit pas en dev).
    feed(runtime_source().as_bytes());
    feed(&[debug_checks as u8]);
    feed(input_file.to_string_lossy().as_bytes());
    // Mêmes intrants que la compilation : mots-clés alternatifs et llc choisi.
    if let Some(kw) = std::env::var_os("AGNI_KEYWORDS_FILE").filter(|v| !v.is_empty()) {
        feed(kw.to_string_lossy().as_bytes());
        if let Ok(bytes) = fs::read(&kw) {
            feed(&bytes);
        }
    }
    if let Some(llc) = std::env::var_os("AGNI_LLC").filter(|v| !v.is_empty()) {
        feed(llc.to_string_lossy().as_bytes());
    }
    // Le choix de la passe IR (`opt`) change le binaire produit.
    if let Some(opt) = std::env::var_os("AGNI_OPT").filter(|v| !v.is_empty()) {
        feed(opt.to_string_lossy().as_bytes());
    }
    for f in &files {
        feed(f.to_string_lossy().as_bytes());
        feed(&fs::read(f).ok()?);
    }
    let name = if cfg!(windows) {
        format!("run-{h:016x}.exe")
    } else {
        format!("run-{h:016x}")
    };
    Some(dir.join(name))
}

/// Frontend sur un source déjà lu : 1. analyse lexicale, 2. analyse syntaxique
/// (imports résolus depuis `base_dir` ; sans répertoire de base, un import
/// relatif autre que `std/…` est résolu depuis le répertoire courant), 3.
/// vérification sémantique / typage statique.
pub fn frontend_str(source: &str, name: &str, base_dir: Option<PathBuf>) -> Result<Program, Diag> {
    frontend_str_with_symbols(source, name, base_dir).map(|(program, _)| program)
}

/// Comme [`frontend_str`], mais rend aussi les symboles collectés par le
/// typeur (types inférés, racines) pour les outils comme le LSP. Les spans
/// des symboles sont ceux du source passé (`file == 0`) et ne sont valides
/// que tant que ce source est celui interné par `diag`.
pub fn frontend_str_with_symbols(
    source: &str,
    name: &str,
    base_dir: Option<PathBuf>,
) -> Result<(Program, Vec<crate::typechecker::SymbolInfo>), Diag> {
    frontend_with_info(source, name, base_dir, false, HashMap::new())
        .map(|(program, syms, _)| (program, syms))
}

/// Programme vérifié, symboles LSP et spans BCE prouvés (P3).
pub(crate) type FrontendInfo = (
    Program,
    Vec<crate::typechecker::SymbolInfo>,
    HashSet<(String, Span)>,
);

/// Frontend complet : programme, symboles LSP et spans BCE prouvés (P3).
pub(crate) fn frontend_with_info(
    source: &str,
    name: &str,
    base_dir: Option<PathBuf>,
    allow_no_main: bool,
    overlays: HashMap<PathBuf, String>,
) -> Result<FrontendInfo, Diag> {
    // Nouvelle compilation : oublier les sources de la précédente.
    diag::reset();
    // 1. Analyse lexicale
    let tokens = Lexer::named(name, source).tokenize()?;

    // 2. Analyse syntaxique
    let mut ast = match base_dir {
        Some(dir) => Parser::with_base_dir(tokens, dir)
            .with_virtual_files(overlays)
            .parse_program()?,
        None => Parser::new(tokens)
            .with_virtual_files(overlays)
            .parse_program()?,
    };

    // 3. Monomorphisation + vérification sémantique & typage statique.
    diag::set_current(Span::NONE);
    if crate::monomorph::has_generics(&ast) {
        ast = crate::monomorph::monomorphize(&ast)?;
    }
    let (symbols, bounds) = TypeChecker::new()
        .allow_no_main(allow_no_main)
        .check_concrete_with_info(&ast)?;

    Ok((ast, symbols, bounds))
}

/// Module LLVM IR complet d'un source, produit entièrement en mémoire : aucun
/// fichier intermédiaire, aucun appel à `llc` ni `gcc`. Prévu pour les outils
/// qui ne veulent que le compilateur (fuzzing, serveur LSP).
pub fn compile_to_ir(
    source: &str,
    name: &str,
    base_dir: Option<PathBuf>,
    debug_checks: bool,
) -> Result<String, Diag> {
    let (ast, _symbols, bounds) =
        frontend_with_info(source, name, base_dir, false, HashMap::new())?;
    for w in diag::take_warnings() {
        eprintln!("{w}");
    }
    diag::set_current(Span::NONE);
    let mut cg = CodeGen::new(debug_checks);
    cg.set_proven_bounds(bounds);
    cg.generate(&ast)
}

/// Frontend commun à `compile`, `check` et `run` : lecture du fichier, puis
/// [`frontend_str`] (imports résolus depuis le répertoire du fichier).
fn frontend(input_file: &Path) -> Result<Program, Diag> {
    let source = fs::read_to_string(input_file)
        .map_err(|e| format!("Impossible de lire le fichier {:?}: {}", input_file, e))?;

    let parent_dir = input_file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    let program = frontend_str(&source, &input_file.to_string_lossy(), Some(parent_dir))?;
    for w in diag::take_warnings() {
        eprintln!("{w}");
    }
    Ok(program)
}

/// Comme [`frontend`], avec les spans BCE (P3) pour le codegen.
fn frontend_info(
    input_file: &Path,
    allow_no_main: bool,
) -> Result<(Program, HashSet<(String, Span)>), Diag> {
    let source = fs::read_to_string(input_file)
        .map_err(|e| format!("Impossible de lire le fichier {:?}: {}", input_file, e))?;

    let parent_dir = input_file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    let (program, _symbols, bounds) = frontend_with_info(
        &source,
        &input_file.to_string_lossy(),
        Some(parent_dir),
        allow_no_main,
        HashMap::new(),
    )?;
    for w in diag::take_warnings() {
        eprintln!("{w}");
    }
    Ok((program, bounds))
}

/// Chaîne complète : frontend → LLVM IR → llc → gcc. Les intermédiaires sont
/// écrits dans `tmp` ; le binaire final dans `output_bin` ; si `ll_dest` est
/// fourni, l'IR y est copié (`--emit-llvm`).
fn build(
    input_file: &Path,
    output_bin: &Path,
    opt: OptLevel,
    debug_checks: bool,
    shared: bool,
    ll_dest: Option<&Path>,
    tmp: &TempDir,
) -> Result<(), Diag> {
    let (ast, bounds) = frontend_info(input_file, shared)?;

    // 4. Génération du code LLVM IR
    // Mode debug : les contrôles d'overflow arithmétique sont émis si
    // --debug est passé, ou implicitement quand aucune optimisation n'est
    // demandée (-O 0) — un build non optimisé est un build de debug.
    let debug_checks = debug_checks || opt == OptLevel::O0;
    diag::set_current(Span::NONE);
    let mut codegen = CodeGen::new(debug_checks);
    codegen.set_proven_bounds(bounds);
    let llvm_ir = codegen.generate(&ast)?;

    let ll_path = tmp.path().join("module.ll");
    fs::write(&ll_path, &llvm_ir).map_err(|e| {
        format!(
            "Impossible d'écrire le fichier LLVM IR {:?}: {}",
            ll_path, e
        )
    })?;

    // 5. Passe d'optimisation IR (`opt`) pour -O1 et plus : inlining,
    // SROA, dead-code… sur tout le module généré. `-O0` saute l'étape
    // (IR brute, débogage fidèle).
    let mut ll_for_llc = ll_path.clone();
    if opt != OptLevel::O0 {
        let llc_bin_probe = find_llc()?;
        let opt_bin = find_opt_tool(&llc_bin_probe)?;
        let opt_path = tmp.path().join("module.opt.ll");
        run_tool(
            Command::new(&opt_bin)
                // `-S` : `opt` écrit sinon du bitcode, et `--emit-llvm`
                // publierait un fichier binaire.
                .arg("-S")
                .arg(opt.opt_flag())
                .arg(&ll_path)
                .arg("-o")
                .arg(&opt_path),
            "opt",
        )?;
        ll_for_llc = opt_path;
    }

    if let Some(dest) = ll_dest {
        fs::copy(&ll_for_llc, dest)
            .map_err(|e| format!("Impossible d'écrire le fichier LLVM IR {:?}: {}", dest, e))?;
    }

    // 6. LLVM IR -> fichier objet (.o)
    let llc_bin = find_llc()?;
    let obj_path = tmp.path().join("module.o");
    run_tool(
        Command::new(&llc_bin)
            .arg(opt.llc_flag())
            .arg("-relocation-model=pic")
            .arg("-filetype=obj")
            .arg(&ll_for_llc)
            .arg("-o")
            .arg(&obj_path),
        "llc",
    )?;

    // 6. Runtime C (objet en cache) + édition de liens native avec gcc.
    // Les bibliothèques des blocs `extern "lib"` (FFI vague 1) s'ajoutent
    // après `-lm -pthread`, dans l'ordre de déclaration, dédoublonnées.
    let runtime_obj = runtime_object(tmp, opt)?;
    let mut gcc = Command::new("gcc");
    if cfg!(target_os = "linux") && !shared {
        gcc.arg("-rdynamic"); // noms de symboles pour les stack traces (P3)
    }
    if shared {
        gcc.arg("-shared").arg("-fPIC");
    }
    gcc.arg(&obj_path)
        .arg(&runtime_obj)
        .arg("-lm")
        .arg("-pthread");
    let mut libs: Vec<&str> = Vec::new();
    for e in &ast.extern_fns {
        if let Some(lib) = e.lib.as_deref()
            && !libs.contains(&lib)
        {
            libs.push(lib);
        }
    }
    for lib in libs {
        let valid_lib = !lib.is_empty()
            && !lib.starts_with('-')
            && !lib.starts_with('.')
            && lib
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
        if !valid_lib {
            return Err(Diag::from(format!(
                "Nom de bibliothèque externe invalide : '{}'",
                lib
            )));
        }
        gcc.arg(format!("-l{}", lib));
    }
    gcc.arg("-o").arg(output_bin);
    run_tool(&mut gcc, "gcc (édition de liens)")?;

    Ok(())
}

/// Exécute un outil externe (llc, gcc) en capturant sa sortie : rien n'est
/// écrit sur notre stdout. En cas d'échec, la sortie de l'outil est incluse
/// dans le message d'erreur ; en cas de succès, ses éventuels avertissements
/// sont relayés sur stderr.
fn run_tool(cmd: &mut Command, name: &str) -> Result<(), Diag> {
    let out = cmd.stdin(Stdio::null()).output().map_err(|e| {
        format!(
            "Impossible de lancer {} ({:?}) : {}",
            name,
            cmd.get_program(),
            e
        )
    })?;
    let mut diag = String::from_utf8_lossy(&out.stderr).into_owned();
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !stdout.trim().is_empty() {
        diag.push_str(&stdout);
    }
    if !out.status.success() {
        let (code, _) = exit_code_for(&out.status);
        let mut msg = format!("Échec de {} (code {})", name, code);
        if !diag.trim().is_empty() {
            msg.push_str(" :\n");
            msg.push_str(diag.trim_end());
        }
        return Err(msg);
    }
    if !diag.trim().is_empty() {
        eprint!("{}", diag);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Chemin de sortie
// ---------------------------------------------------------------------------

/// Sortie par défaut : `prog.ag` → `prog` ; un fichier sans extension `.ag`
/// (`prog`, `prog.txt`) → `<nom>.out`, pour ne jamais écraser la source.
/// Le binaire est produit dans le répertoire courant (comme auparavant).
pub fn default_output_path(input: &Path) -> PathBuf {
    let name = input.file_name().unwrap_or_else(|| OsStr::new("sortie"));
    if input.extension() == Some(OsStr::new("ag")) {
        PathBuf::from(input.file_stem().unwrap_or(name))
    } else {
        let mut s = OsString::from(name);
        s.push(".out");
        PathBuf::from(s)
    }
}

/// Calcule le chemin du binaire (`-o` ou défaut) et refuse qu'il désigne le
/// fichier source lui-même (ou un répertoire).
pub fn resolve_output_path(input: &Path, output: Option<&Path>) -> Result<PathBuf, Diag> {
    let out = match output {
        Some(o) => o.to_path_buf(),
        None => default_output_path(input),
    };
    ensure_not_input(input, &out)?;
    if out.is_dir() {
        return Err(format!(
            "Le chemin de sortie {:?} est un répertoire ; utilisez -o pour choisir un nom de fichier",
            out
        ));
    }
    Ok(out)
}

/// Erreur si `path` désigne le même fichier que la source `input`.
fn ensure_not_input(input: &Path, path: &Path) -> Result<(), Diag> {
    if same_file(input, path) {
        return Err(format!(
            "Le fichier de sortie {:?} est le fichier source lui-même : refus de l'écraser (choisissez un autre nom avec -o)",
            path
        ));
    }
    Ok(())
}

/// Vrai si les deux chemins existent et désignent le même fichier (même
/// périphérique et inode : couvre `./x`, chemins absolus, liens).
fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(ma), Ok(mb)) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                ma.dev() == mb.dev() && ma.ino() == mb.ino()
            }
            #[cfg(not(unix))]
            {
                let _ = (ma, mb);
                match (fs::canonicalize(a), fs::canonicalize(b)) {
                    (Ok(ca), Ok(cb)) => ca == cb,
                    _ => false,
                }
            }
        }
        _ => false,
    }
}

/// Fichier `.ll` conservé par `--emit-llvm`, à côté du binaire.
fn llvm_ir_path_for(output_bin: &Path) -> PathBuf {
    let ll = output_bin.with_extension("ll");
    if ll == output_bin {
        // Binaire déjà nommé `x.ll` : ne pas l'écraser avec l'IR.
        let mut s = output_bin.as_os_str().to_os_string();
        s.push(".ll");
        PathBuf::from(s)
    } else {
        ll
    }
}

// ---------------------------------------------------------------------------
// Statut de sortie
// ---------------------------------------------------------------------------

/// Code de sortie à propager pour le statut d'un programme, et message
/// éventuel pour stderr. Un programme tué par un signal N donne 128+N (comme
/// les shells) au lieu d'être signalé comme un succès.
pub fn exit_code_for(status: &ExitStatus) -> (i32, Option<String>) {
    if let Some(code) = status.code() {
        return (code, None);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            let name = signal_name(sig)
                .map(|n| format!(" ({})", n))
                .unwrap_or_default();
            let core = if status.core_dumped() {
                ", core dump"
            } else {
                ""
            };
            return (
                128 + sig,
                Some(format!(
                    "programme terminé par le signal {}{}{}",
                    sig, name, core
                )),
            );
        }
    }
    (1, Some("programme terminé de façon anormale".to_string()))
}

/// Nom symbolique des signaux courants.
fn signal_name(sig: i32) -> Option<&'static str> {
    // Numéros communs à Linux et aux BSD/macOS.
    let common = match sig {
        1 => Some("SIGHUP"),
        2 => Some("SIGINT"),
        3 => Some("SIGQUIT"),
        4 => Some("SIGILL"),
        5 => Some("SIGTRAP"),
        6 => Some("SIGABRT"),
        8 => Some("SIGFPE"),
        9 => Some("SIGKILL"),
        11 => Some("SIGSEGV"),
        13 => Some("SIGPIPE"),
        14 => Some("SIGALRM"),
        15 => Some("SIGTERM"),
        _ => None,
    };
    if common.is_some() {
        return common;
    }
    #[cfg(target_os = "linux")]
    {
        match sig {
            7 => return Some("SIGBUS"),
            10 => return Some("SIGUSR1"),
            12 => return Some("SIGUSR2"),
            _ => {}
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Répertoire temporaire (garde RAII)
// ---------------------------------------------------------------------------

/// Répertoire temporaire unique, supprimé (récursivement) à la destruction.
/// Création atomique (`mkdir` échoue s'il existe déjà) avec un nom
/// `prefixe-<pid>-<nanos>-<compteur>`, réessayé en cas de collision ;
/// permissions 0700 sous Unix.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(prefix: &str) -> io::Result<TempDir> {
        Self::new_in(&std::env::temp_dir(), prefix)
    }

    pub fn new_in(base: &Path, prefix: &str) -> io::Result<TempDir> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        for _ in 0..1000 {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = base.join(format!(
                "{}-{}-{}-{}",
                prefix,
                std::process::id(),
                now_nanos(),
                n
            ));
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&path) {
                Ok(()) => return Ok(TempDir { path }),
                Result::Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Result::Err(e) => return Result::Err(e),
            }
        }
        Result::Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "impossible de trouver un nom de répertoire temporaire libre",
        ))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn now_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Runtime C : compilation unique + cache
// ---------------------------------------------------------------------------

/// Drapeaux de compilation du runtime (hors niveau d'optimisation).
const RUNTIME_CFLAGS: &[&str] = &["-c", "-x", "c", "-fPIC", "-pthread"];

/// Objet du runtime C à lier. Cherché dans le cache
/// (`$XDG_CACHE_HOME/agni` ou `~/.cache/agni`, clé = hachage du source du
/// runtime + drapeaux + version d'agnic) ; sinon compilé dans `tmp` et, au
/// mieux, publié dans le cache par écriture atomique (fichier temporaire +
/// `rename`). Si le cache est inutilisable, on se replie sur la compilation
/// directe. `AGNI_NO_CACHE=1` désactive le cache.
/// Le runtime C (`runtime/runtime.c`) est POSIX (`mmap`/`fork`/`execvp`) :
/// sous Windows, la compilation native et le JIT ne peuvent pas le
/// lier. Erreur explicite plutôt qu'un échec gcc/clang cryptique.
/// `agnic check` (frontend seul) reste disponible.
fn ensure_runtime_portable() -> Result<(), Diag> {
    #[cfg(windows)]
    {
        Err(Diag::error(
            "le runtime natif d'Agni n'est pas encore porté sous Windows                  (runtime/runtime.c est POSIX : mmap/fork/execvp) :                  `agnic compile`/`run` indisponibles, seul `agnic check` fonctionne",
        ))
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

fn runtime_object(tmp: &TempDir, opt: OptLevel) -> Result<PathBuf, Diag> {
    ensure_runtime_portable()?;
    let gcc_flag = opt.gcc_flag();
    let cache = if cache_disabled() { None } else { cache_dir() };
    let Some(dir) = cache else {
        return compile_runtime(tmp, gcc_flag);
    };

    let key = runtime_cache_key(&runtime_source(), gcc_flag, AGNIC_VERSION);
    let cached = dir.join(format!("runtime-{:016x}.o", key));
    if fs::metadata(&cached)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
    {
        return Ok(cached);
    }

    let obj = compile_runtime(tmp, gcc_flag)?;
    // Publication au mieux : une erreur ici n'empêche pas la compilation.
    let _ = store_in_cache(&obj, &dir, &cached);
    Ok(obj)
}

fn compile_runtime(tmp: &TempDir, gcc_flag: &str) -> Result<PathBuf, Diag> {
    let src = tmp.path().join("agni_runtime.c");
    fs::write(&src, runtime_source())
        .map_err(|e| format!("Impossible d'écrire le runtime C temporaire : {}", e))?;
    let obj = tmp.path().join("agni_runtime.o");
    run_tool(
        Command::new("gcc")
            .args(RUNTIME_CFLAGS)
            .arg(gcc_flag)
            .arg(&src)
            .arg("-o")
            .arg(&obj),
        "gcc (runtime)",
    )?;
    Ok(obj)
}

fn store_in_cache(obj: &Path, dir: &Path, dest: &Path) -> io::Result<()> {
    ensure_cache_dir(dir)?;
    let partial = dir.join(format!(
        ".runtime-{}-{}.tmp",
        std::process::id(),
        now_nanos()
    ));
    let res = fs::copy(obj, &partial).and_then(|_| fs::rename(&partial, dest));
    if res.is_err() {
        let _ = fs::remove_file(&partial);
    }
    res
}

fn cache_disabled() -> bool {
    match std::env::var_os("AGNI_NO_CACHE") {
        Some(v) => !v.is_empty() && v != "0",
        None => false,
    }
}

/// `$XDG_CACHE_HOME/agni` (si absolu), sinon `$HOME/.cache/agni`.
fn cache_dir() -> Option<PathBuf> {
    cache_dir_from(
        std::env::var_os("XDG_CACHE_HOME").as_deref(),
        std::env::var_os("HOME").as_deref(),
    )
}

fn cache_dir_from(xdg: Option<&OsStr>, home: Option<&OsStr>) -> Option<PathBuf> {
    if let Some(x) = xdg.filter(|x| !x.is_empty()) {
        let p = PathBuf::from(x);
        if p.is_absolute() {
            return Some(p.join("agni"));
        }
    }
    let h = home.filter(|h| !h.is_empty())?;
    Some(PathBuf::from(h).join(".cache").join("agni"))
}

/// Clé du cache du runtime : FNV-1a 64 bits (stable entre versions de Rust,
/// contrairement à `DefaultHasher`) sur les champs préfixés par leur longueur.
fn runtime_cache_key(runtime_src: &str, gcc_flag: &str, version: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for &b in (bytes.len() as u64).to_le_bytes().iter().chain(bytes) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    feed(b"agni-runtime-v1");
    feed(runtime_src.as_bytes());
    feed(gcc_flag.as_bytes());
    feed(RUNTIME_CFLAGS.join(" ").as_bytes());
    feed(version.as_bytes());
    h
}

// ---------------------------------------------------------------------------
// Recherche de llc
// ---------------------------------------------------------------------------

/// Localise `llc` : (1) variable `AGNI_LLC` (chemin, ou nom cherché dans le
/// PATH) ; (2) outils LLVM de rustup (`<sysroot>/lib/rustlib/<hôte>/bin/llc`,
/// hôte lu dans `rustc -vV`) ; (3) `llc` puis `llc-<N>` dans le PATH.
fn find_llc() -> Result<PathBuf, Diag> {
    if let Some(v) = std::env::var_os("AGNI_LLC").filter(|v| !v.is_empty()) {
        let p = PathBuf::from(&v);
        let found = if p.is_absolute() || p.components().count() > 1 {
            is_executable(&p).then_some(p)
        } else {
            search_path(&v)
        };
        return found.ok_or_else(|| {
            Diag::error(format!(
                "AGNI_LLC={:?} ne désigne pas un exécutable llc (chemin inexistant ou non exécutable)",
                v
            ))
        });
    }

    let mut tried = Vec::new();
    if let Some(p) = llc_from_rustc_sysroot() {
        if is_executable(&p) {
            return Ok(p);
        }
        tried.push(format!("{:?}", p));
    }

    if let Some(p) = search_path(OsStr::new("llc")) {
        return Ok(p);
    }
    for v in (10..=40).rev() {
        if let Some(p) = search_path(OsStr::new(&format!("llc-{}", v))) {
            return Ok(p);
        }
    }
    tried.push("llc / llc-<version> dans le PATH".to_string());

    Err(format!(
        "Impossible de trouver le binaire 'llc' (LLVM). Cherché : {}.\n\
         Solutions : `rustup component add llvm-tools` (ou llvm-tools-preview), \
         installer LLVM (ex. `apt install llvm`), ou indiquer le chemin avec AGNI_LLC=/chemin/vers/llc",
        tried.join(", ")
    ))
}

/// Cherche le binaire `opt` (passe d'optimisation IR) : `AGNI_OPT`, à côté
/// du `llc` retenu, puis dans le PATH (`opt`, `opt-<version>`).
fn find_opt_tool(llc_path: &Path) -> Result<PathBuf, Diag> {
    if let Some(v) = std::env::var_os("AGNI_OPT").filter(|v| !v.is_empty()) {
        let p = PathBuf::from(&v);
        let found = if p.is_absolute() || p.components().count() > 1 {
            is_executable(&p).then_some(p)
        } else {
            search_path(&v)
        };
        return found.ok_or_else(|| {
            Diag::error(format!(
                "AGNI_OPT={:?} ne désigne pas un exécutable opt (chemin inexistant ou non exécutable)",
                v
            ))
        });
    }
    if let Some(dir) = llc_path.parent() {
        let sibling = dir.join(exe_name("opt"));
        if is_executable(&sibling) {
            return Ok(sibling);
        }
    }
    if let Some(p) = search_path(OsStr::new("opt")) {
        return Ok(p);
    }
    for v in (10..=40).rev() {
        if let Some(p) = search_path(OsStr::new(&format!("opt-{}", v))) {
            return Ok(p);
        }
    }
    Err(Diag::error(
        "Impossible de trouver le binaire 'opt' (LLVM, requis pour -O1 et plus). \
         Cherché : AGNI_OPT, à côté de llc, puis opt / opt-<version> dans le PATH. \
         Solutions : `rustup component add llvm-tools`, installer LLVM (`apt install llvm`), \
         ou indiquer le chemin avec AGNI_OPT=/chemin/vers/opt",
    ))
}

/// `<sysroot>/lib/rustlib/<hôte>/bin/llc` d'après `rustc --print sysroot` et
/// la ligne `host:` de `rustc -vV`.
fn llc_from_rustc_sysroot() -> Option<PathBuf> {
    let vv = Command::new("rustc")
        .arg("-vV")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !vv.status.success() {
        return None;
    }
    let host = parse_rustc_host(&String::from_utf8_lossy(&vv.stdout))?.to_string();

    let sr = Command::new("rustc")
        .args(["--print", "sysroot"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !sr.status.success() {
        return None;
    }
    let sysroot = String::from_utf8_lossy(&sr.stdout).trim().to_string();
    if sysroot.is_empty() {
        return None;
    }
    Some(
        Path::new(&sysroot)
            .join("lib")
            .join("rustlib")
            .join(host)
            .join("bin")
            .join(exe_name("llc")),
    )
}

/// Outils dont `agnic` dépend, pour `agnic toolchain` : le rapport, et `true`
/// quand `llc` et `gcc` sont tous les deux là.
pub fn toolchain_report() -> (String, bool) {
    let mut lines = vec![format!("agnic   {AGNIC_VERSION}")];
    let mut ok = true;
    let llc_path = match find_llc() {
        Ok(path) => {
            let from_env = std::env::var_os("AGNI_LLC").is_some_and(|v| !v.is_empty());
            let origin = if from_env {
                "variable AGNI_LLC"
            } else if llc_from_rustc_sysroot().is_some_and(|p| p == path) {
                "outils LLVM du sysroot rustup"
            } else {
                "PATH"
            };
            lines.push(format!(
                "llc     {} — {}{}",
                path.display(),
                origin,
                version_output_line(&path)
            ));
            Some(path)
        }
        Result::Err(e) => {
            ok = false;
            lines.push(format!("llc     introuvable : {}", e.message));
            None
        }
    };
    // `opt` n'est requis qu'à partir de -O1, mais -O2 est le niveau par
    // défaut : le signaler comme les autres outils du pipeline par défaut.
    match find_opt_tool(llc_path.as_deref().unwrap_or(Path::new("llc"))) {
        Ok(path) => lines.push(format!(
            "opt     {} — requis pour -O1 et plus{}",
            path.display(),
            version_output_line(&path)
        )),
        Result::Err(e) => {
            ok = false;
            lines.push(format!("opt     introuvable : {}", e.message));
        }
    }
    match search_path(OsStr::new("gcc")) {
        Some(path) => lines.push(format!(
            "gcc     {}{}",
            path.display(),
            first_output_line(&path, "--version")
        )),
        None => {
            ok = false;
            lines.push("gcc     introuvable dans le PATH".to_string());
        }
    }
    let from_env = std::env::var_os("AGNI_STD_DIR").is_some_and(|v| !v.is_empty());
    let std_path = std_dir();
    let std_ok = std_path.is_dir();
    if !std_ok {
        ok = false;
    }
    lines.push(format!(
        "stdlib  {}{}{}",
        std_path.display(),
        if from_env {
            " — variable AGNI_STD_DIR"
        } else {
            ""
        },
        if std_ok { "" } else { " — INTROUVABLE" }
    ));
    (lines.join("\n"), ok)
}

/// Première ligne de la sortie d'une commande, précédée d'un tiret cadratin ;
/// vide si la commande ne rend rien.
/// Ligne de version d'un outil (`--version`) : celle qui contient
/// « version » (llc met la sienne en deuxième ligne), sinon la première.
fn version_output_line(cmd: &Path) -> String {
    Command::new(cmd)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .ok()
        .and_then(|o| {
            let text = String::from_utf8_lossy(&o.stdout);
            text.lines()
                .find(|l| l.to_ascii_lowercase().contains("version"))
                .or_else(|| text.lines().next())
                .map(String::from)
        })
        .map(|l| format!(" — {l}"))
        .unwrap_or_default()
}

fn first_output_line(cmd: &Path, arg: &str) -> String {
    Command::new(cmd)
        .arg(arg)
        .stdin(Stdio::null())
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .map(String::from)
        })
        .map(|l| format!(" — {l}"))
        .unwrap_or_default()
}

/// Extrait le triple hôte de la sortie de `rustc -vV` (ligne `host: ...`).
fn parse_rustc_host(vv: &str) -> Option<&str> {
    vv.lines()
        .find_map(|l| l.trim().strip_prefix("host:"))
        .map(str::trim)
        .filter(|h| !h.is_empty())
}

/// Recherche d'un exécutable dans le PATH, en Rust pur (sans `which`).
fn exe_name(name: &str) -> String {
    #[cfg(windows)]
    {
        if name.to_ascii_lowercase().ends_with(".exe") {
            name.to_string()
        } else {
            format!("{name}.exe")
        }
    }
    #[cfg(not(windows))]
    {
        name.to_string()
    }
}

fn search_path(name: &OsStr) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let dirs: Vec<PathBuf> = std::env::split_paths(&path)
        .filter(|d| !d.as_os_str().is_empty())
        .collect();
    // Sous Windows, les outils du PATH portent l'extension `.exe`
    // (PATHEXT géré par CreateProcess pour Command, pas pour nous).
    for cand in [
        name.to_os_string(),
        OsStr::new(&exe_name(&name.to_string_lossy())).to_os_string(),
    ] {
        for d in &dirs {
            let p = d.join(&cand);
            if is_executable(&p) {
                return Some(p);
            }
        }
    }
    None
}

fn is_executable(p: &Path) -> bool {
    match fs::metadata(p) {
        Ok(m) if m.is_file() => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                m.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            {
                true
            }
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_level_parsing() {
        assert_eq!(OptLevel::parse("0"), Ok(OptLevel::O0));
        assert_eq!(OptLevel::parse("1"), Ok(OptLevel::O1));
        assert_eq!(OptLevel::parse("2"), Ok(OptLevel::O2));
        assert_eq!(OptLevel::parse("3"), Ok(OptLevel::O3));
        assert_eq!(OptLevel::parse("s"), Ok(OptLevel::Os));
        assert_eq!(OptLevel::parse("z"), Ok(OptLevel::Oz));
        assert_eq!(OptLevel::parse("S"), Ok(OptLevel::Os));
        assert_eq!(OptLevel::parse("O3"), Ok(OptLevel::O3));
        assert_eq!(OptLevel::parse("-O1"), Ok(OptLevel::O1));
        assert_eq!(OptLevel::parse("o0"), Ok(OptLevel::O0));
        for bad in ["", "4", "9", "fast", "-O", "O", "2x", "g", "-"] {
            let err = OptLevel::parse(bad).unwrap_err();
            assert!(err.contains("invalide"), "{:?} -> {}", bad, err);
        }
    }

    #[test]
    fn opt_level_flags() {
        // llc rejette -Os/-Oz : la taille se replie sur -O2 côté llc.
        assert_eq!(OptLevel::Os.llc_flag(), "-O2");
        assert_eq!(OptLevel::Oz.llc_flag(), "-O2");
        assert_eq!(OptLevel::O0.llc_flag(), "-O0");
        assert_eq!(OptLevel::O3.llc_flag(), "-O3");
        assert_eq!(OptLevel::Os.gcc_flag(), "-Os");
        assert_eq!(OptLevel::Oz.gcc_flag(), "-Os");
        assert_eq!(OptLevel::O1.gcc_flag(), "-O1");
        assert_eq!(OptLevel::Oz.to_string(), "-Oz");
    }

    #[test]
    fn default_output_paths() {
        assert_eq!(
            default_output_path(Path::new("prog.ag")),
            PathBuf::from("prog")
        );
        assert_eq!(
            default_output_path(Path::new("examples/namaste.ag")),
            PathBuf::from("namaste")
        );
        // Sans extension .ag : jamais le nom de la source.
        assert_eq!(
            default_output_path(Path::new("prog")),
            PathBuf::from("prog.out")
        );
        assert_eq!(
            default_output_path(Path::new("dir/prog.txt")),
            PathBuf::from("prog.txt.out")
        );
        assert_eq!(
            default_output_path(Path::new("नमस्ते.ag")),
            PathBuf::from("नमस्ते")
        );
    }

    #[test]
    fn output_must_not_overwrite_source() {
        let tmp = TempDir::new("agni-test").unwrap();
        let src = tmp.path().join("prog");
        fs::write(&src, "x").unwrap();

        // -o explicite vers la source (même chemin, ou chemin équivalent)
        assert!(resolve_output_path(&src, Some(&src)).is_err());
        let dotted = tmp.path().join(".").join("prog");
        let err = resolve_output_path(&src, Some(&dotted)).unwrap_err();
        assert!(err.contains("source"), "{}", err);

        // Défaut : `prog` -> `prog.out` (relatif au répertoire courant)
        assert_eq!(
            resolve_output_path(&src, None).unwrap(),
            PathBuf::from("prog.out")
        );

        // Autre fichier : accepté
        let other = tmp.path().join("bin");
        assert_eq!(resolve_output_path(&src, Some(&other)).unwrap(), other);

        // Répertoire : refusé
        assert!(resolve_output_path(&src, Some(tmp.path())).is_err());

        // --emit-llvm : `x.ll` comme binaire -> IR dans `x.ll.ll`
        assert_eq!(
            llvm_ir_path_for(Path::new("a/x.ll")),
            PathBuf::from("a/x.ll.ll")
        );
        assert_eq!(
            llvm_ir_path_for(Path::new("a/prog")),
            PathBuf::from("a/prog.ll")
        );
        assert_eq!(
            llvm_ir_path_for(Path::new("prog.out")),
            PathBuf::from("prog.ll")
        );
    }

    #[test]
    fn temp_dir_is_unique_and_removed_on_drop() {
        let a = TempDir::new("agni-test").unwrap();
        let b = TempDir::new("agni-test").unwrap();
        assert_ne!(a.path(), b.path());
        assert!(a.path().is_dir() && b.path().is_dir());

        let pa = a.path().to_path_buf();
        fs::create_dir(pa.join("sub")).unwrap();
        fs::write(pa.join("sub").join("f.o"), b"data").unwrap();
        fs::write(pa.join("module.ll"), b"ir").unwrap();
        drop(a);
        assert!(!pa.exists(), "le répertoire temporaire doit être supprimé");
        assert!(b.path().exists());
    }

    #[test]
    fn temp_dir_removed_on_error_path() {
        fn failing(keep: &mut PathBuf) -> Result<(), Diag> {
            let t = TempDir::new("agni-test").map_err(|e| e.to_string())?;
            *keep = t.path().to_path_buf();
            fs::write(t.path().join("x.o"), b"o").unwrap();
            Err("échec simulé".to_string())
        }
        let mut p = PathBuf::new();
        assert!(failing(&mut p).is_err());
        assert!(!p.as_os_str().is_empty());
        assert!(!p.exists());
    }

    #[test]
    fn temp_dir_retries_on_collision_and_uses_private_mode() {
        let base = TempDir::new("agni-test").unwrap();
        // Beaucoup de créations dans la même base : toutes distinctes.
        let dirs: Vec<TempDir> = (0..50)
            .map(|_| TempDir::new_in(base.path(), "x").unwrap())
            .collect();
        let mut names: Vec<_> = dirs.iter().map(|d| d.path().to_path_buf()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 50);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dirs[0].path()).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
    }

    #[cfg(unix)]
    #[test]
    fn exit_status_from_signal() {
        use std::os::unix::process::ExitStatusExt;
        // Statut « wait » brut : signal 11 (SIGSEGV), sans core dump.
        let (code, msg) = exit_code_for(&ExitStatus::from_raw(11));
        assert_eq!(code, 139);
        let msg = msg.unwrap();
        assert!(msg.contains("signal 11"), "{}", msg);
        assert!(msg.contains("SIGSEGV"), "{}", msg);

        let (code, msg) = exit_code_for(&ExitStatus::from_raw(6));
        assert_eq!(code, 134);
        assert!(msg.unwrap().contains("SIGABRT"));

        // Sortie normale avec code 42 : (42 << 8)
        let (code, msg) = exit_code_for(&ExitStatus::from_raw(42 << 8));
        assert_eq!(code, 42);
        assert!(msg.is_none());

        let (code, msg) = exit_code_for(&ExitStatus::from_raw(0));
        assert_eq!(code, 0);
        assert!(msg.is_none());
    }

    #[test]
    fn rustc_host_parsing() {
        let vv = "rustc 1.90.0 (abc 2025-01-01)\nbinary: rustc\ncommit-hash: abc\nhost: aarch64-apple-darwin\nrelease: 1.90.0\nLLVM version: 20.1\n";
        assert_eq!(parse_rustc_host(vv), Some("aarch64-apple-darwin"));
        assert_eq!(parse_rustc_host("binary: rustc\n"), None);
        assert_eq!(parse_rustc_host("host:   \n"), None);
    }

    #[test]
    fn cache_location_and_key() {
        assert_eq!(
            cache_dir_from(Some(OsStr::new("/c")), Some(OsStr::new("/h"))),
            Some(PathBuf::from("/c/agni"))
        );
        // XDG relatif ou vide : ignoré (spécification XDG)
        assert_eq!(
            cache_dir_from(Some(OsStr::new("rel")), Some(OsStr::new("/h"))),
            Some(PathBuf::from("/h/.cache/agni"))
        );
        assert_eq!(
            cache_dir_from(Some(OsStr::new("")), Some(OsStr::new("/h"))),
            Some(PathBuf::from("/h/.cache/agni"))
        );
        assert_eq!(cache_dir_from(None, None), None);

        let k = runtime_cache_key("src", "-O2", "0.1.0");
        assert_eq!(k, runtime_cache_key("src", "-O2", "0.1.0"));
        assert_ne!(k, runtime_cache_key("src2", "-O2", "0.1.0"));
        assert_ne!(k, runtime_cache_key("src", "-O0", "0.1.0"));
        assert_ne!(k, runtime_cache_key("src", "-O2", "0.1.1"));
        // Préfixe de longueur : pas d'ambiguïté de concaténation.
        assert_ne!(
            runtime_cache_key("ab", "-O2", "1"),
            runtime_cache_key("a", "b-O2", "1")
        );
    }
}
