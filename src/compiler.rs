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
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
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

/// Valide un nom de bibliothèque externe déclaré par `extern "<lib>"`
/// (passé en `-l<lib>` au lieur natif et chargé via `--dlopen` en mode JIT).
///
/// Règle unique (la plus stricte, source de vérité partagée avec le parseur
/// et les chemins de lien natif/JIT) :
/// - chaîne non vide,
/// - ne commence ni par `-` ni par `.`,
/// - uniquement des caractères ASCII `[A-Za-z0-9_.-]` (pas de `+`, ni d'espace,
///   ni de séparateur de chemin).
pub fn is_valid_extern_lib_name(lib: &str) -> bool {
    !lib.is_empty()
        && !lib.starts_with('-')
        && !lib.starts_with('.')
        && lib
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

// ---------------------------------------------------------------------------
// Pile de travail du compilateur
// ---------------------------------------------------------------------------

/// Pile dont le compilateur a besoin. Le frontend et le codegen descendent
/// récursivement dans l'AST — profondeur bornée par
/// [`crate::parser::MAX_NESTING_DEPTH`], mais chaque niveau coûte plusieurs
/// kio de pile dans un build de debug : une pile de thread par défaut (2 à
/// 8 Mio) déborde dès quelques dizaines de niveaux, là où le pilote `agnic`
/// ([`run_on_compiler_stack`]) traite la limite entière.
pub const COMPILER_STACK_SIZE: usize = 512 * 1024 * 1024;

thread_local! {
    /// Vrai sur un thread dont la pile fait [`COMPILER_STACK_SIZE`] : le
    /// thread du pilote `agnic`, ou un worker ouvert par
    /// [`run_on_compiler_stack`]. Les points d'entrée du compilateur s'y
    /// exécutent alors directement, sans thread supplémentaire.
    static ON_COMPILER_STACK: Cell<bool> = const { Cell::new(false) };
}

/// Le thread courant a-t-il la pile du compilateur ?
pub fn on_compiler_stack() -> bool {
    ON_COMPILER_STACK.with(|on| on.get())
}

/// Déclare le thread courant comme ayant la pile du compilateur
/// ([`COMPILER_STACK_SIZE`] réservée par l'appelant) : les points d'entrée du
/// compilateur s'y exécutent alors directement, sans worker. À n'appeler que
/// sur un thread réellement créé avec cette pile — le pilote `agnic` et
/// [`run_on_compiler_stack`] le font déjà.
pub fn mark_on_compiler_stack() {
    ON_COMPILER_STACK.with(|on| on.set(true));
}

/// Exécute `f` sur un thread à pile de [`COMPILER_STACK_SIZE`], marqué comme
/// tel : tout le travail du compilateur déclenché depuis `f` s'y déroule. Sur
/// un thread qui a déjà cette pile, `f` s'exécute directement.
///
/// L'état thread-local des diagnostics (sources internées, warnings,
/// portion en cours) à la fin de `f` est transporté vers le thread appelant :
/// un [`Diag`] rendu par `f` s'y imprime avec ses extraits de code.
///
/// Si la pile ne peut pas être réservée (mémoire virtuelle limitée), `f`
/// s'exécute sur la pile du thread appelant, avec un avertissement sur
/// stderr. Une panique de `f` est relancée sur le thread appelant.
pub fn run_on_compiler_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    if on_compiler_stack() {
        return f();
    }
    // La fonction reste atteignable si le thread ne peut pas être créé
    // (`Builder::spawn` abandonne sa fermeture).
    let slot = Arc::new(Mutex::new(Some(f)));
    let worker_slot = Arc::clone(&slot);
    let spawned = std::thread::Builder::new()
        .name("agni-compilateur".to_string())
        .stack_size(COMPILER_STACK_SIZE)
        .spawn(move || {
            ON_COMPILER_STACK.with(|on| on.set(true));
            let f = worker_slot
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .take()
                .expect("fonction déjà récupérée");
            (f(), diag::take_state())
        });
    match spawned {
        Result::Ok(handle) => match handle.join() {
            Result::Ok((value, state)) => {
                diag::install_state(state);
                value
            }
            Result::Err(payload) => std::panic::resume_unwind(payload),
        },
        Result::Err(e) => {
            eprintln!(
                "⚠ agni : impossible de réserver la pile dédiée au compilateur ({e}), \
                 exécution sur la pile courante"
            );
            let f = slot
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .take()
                .expect("fonction déjà récupérée");
            f()
        }
    }
}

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
        run_on_compiler_stack(move || Self::compile_inner(options))
    }

    fn compile_inner(options: CompilerOptions) -> Result<PathBuf, Diag> {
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
        let input_file = input_file.to_path_buf();
        run_on_compiler_stack(move || frontend(&input_file).map(|_| ()))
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
        let (input_file, args) = (input_file.to_path_buf(), args.to_vec());
        run_on_compiler_stack(move || Self::run_inner(&input_file, debug_checks, &args))
    }

    fn run_inner(
        input_file: &Path,
        debug_checks: bool,
        args: &[OsString],
    ) -> Result<ExitStatus, Diag> {
        // Cache de binaires (P3) : un second `agnic run` du même source
        // (mêmes sources importées, stdlib et versions d'outils) réutilise le
        // binaire compilé.
        let cached = cached_run_bin(input_file, debug_checks);
        if let Some(bin) = cached.as_ref().filter(|p| {
            trusted_cache_artifact(p) && p.parent().is_some_and(|d| ensure_cache_dir(d).is_ok())
        }) {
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
        let (input_file, args) = (input_file.to_path_buf(), args.to_vec());
        run_on_compiler_stack(move || Self::run_jit_inner(&input_file, debug_checks, &args))
    }

    fn run_jit_inner(
        input_file: &Path,
        debug_checks: bool,
        args: &[OsString],
    ) -> Result<ExitStatus, Diag> {
        let tmp = TempDir::new("agni-jit")
            .map_err(|e| format!("Impossible de créer le répertoire temporaire : {}", e))?;
        let info = frontend_info(input_file, false)?;
        diag::set_current(Span::NONE);
        let mut cg = CodeGen::new(debug_checks);
        cg.set_proven_bounds(info.proven_bounds);
        cg.set_reclaim_hints(info.reclaim_hints);
        let ir = cg.generate(&info.program)?;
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
        // macOS / LLVM récent : le TLS du runtime peut être abaissé en TLS
        // émulé (`___emutls_get_address`, abaissé par clang sur Mach-O même
        // avec -fno-emulated-tls selon les versions). Ce symbole vit dans
        // l'archive compiler-rt du clang utilisé : on la charge au mieux.
        // Sans archive trouvée, on tente sans (les LLVM plus anciens
        // abaissent en TLS natif, résolu par le dyld hôte).
        #[cfg(target_os = "macos")]
        {
            let resource_dir = find_jit_tool("AGNI_CLANG", &["clang", "clang-21"])
                .ok()
                .map(|clang| cached_tool_output(&clang, "-print-resource-dir"))
                .map(|s| s.trim().to_string())
                .filter(|d| !d.is_empty());
            if let Some(dir) = resource_dir
                && let Some(builtins) = find_builtins_archive(Path::new(&dir))
            {
                cmd.arg(format!("--extra-archive={}", builtins.display()));
            }
        }
        // Bibliothèques des blocs `extern "lib"` : chargées avant le module,
        // comme `-l<lib>` au lien natif (validation identique à `build`).
        let mut libs: Vec<&str> = Vec::new();
        for e in &info.program.extern_fns {
            if let Some(lib) = e.lib.as_deref()
                && !libs.contains(&lib)
            {
                libs.push(lib);
            }
        }
        for lib in libs {
            if !is_valid_extern_lib_name(lib) {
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

/// Archive compiler-rt (builtins) du répertoire de ressources clang : elle
/// porte `___emutls_get_address`, requis quand le TLS du runtime a été
/// abaissé en TLS émulé sur Mach-O. Nommage variable selon les versions
/// (`libclang_rt.builtins-<arch>.a` / `libclang_rt.builtins_<arch>.a`).
#[cfg(target_os = "macos")]
fn find_builtins_archive(resource_dir: &Path) -> Option<PathBuf> {
    let lib = resource_dir.join("lib").join("darwin");
    let Ok(entries) = fs::read_dir(&lib) else {
        return None;
    };
    entries.flatten().map(|e| e.path()).find(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("libclang_rt.builtins") && n.ends_with(".a"))
    })
}

/// Chemin réel d'un objet partagé pour `lli --dlopen` : candidat direct,
/// sinon résolution via `ldconfig -p` (le fichier doit commencer par la
/// magie ELF — un script d'éditeur de liens glibc est exclu). `None` si
/// rien de chargeable n'est trouvé.
fn resolve_shared_object(soname: &str) -> Option<PathBuf> {
    fn is_elf(p: &Path) -> bool {
        // Seuls les 4 octets de magie sont lus : charger le `.so` entier
        // serait inutilement coûteux (bibliothèques parfois volumineuses).
        use std::io::Read as _;
        let Ok(mut f) = fs::File::open(p) else {
            return false;
        };
        let mut magic = [0u8; 4];
        f.read_exact(&mut magic).is_ok() && magic == [0x7f, b'E', b'L', b'F']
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

/// Résout un outil depuis sa variable d'environnement (`AGNI_LLC`, `AGNI_OPT`,
/// `AGNI_*` des outils JIT) : chemin absolu ou multi-segments vérifié tel quel,
/// sinon nom cherché dans le PATH. `None` si la variable est absente ou vide ;
/// `Some(Err)` si elle l'est mais ne désigne pas un exécutable. `what` est
/// inséré dans le message d'erreur après « un exécutable » (ex. `" llc"`).
fn tool_from_env(env_name: &str, what: &str) -> Option<Result<PathBuf, Diag>> {
    let v = std::env::var_os(env_name).filter(|v| !v.is_empty())?;
    let p = PathBuf::from(&v);
    let found = if p.is_absolute() || p.components().count() > 1 {
        is_executable(&p).then_some(p)
    } else {
        search_path(&v)
    };
    Some(found.ok_or_else(|| {
        Diag::error(format!(
            "{env_name}={:?} ne désigne pas un exécutable{what} (chemin inexistant ou non exécutable)",
            v
        ))
    }))
}

fn find_jit_tool(env_name: &str, names: &[&str]) -> Result<PathBuf, Diag> {
    if let Some(res) = tool_from_env(env_name, "") {
        return res;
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
            let clang_ver = cached_tool_output(&clang, "--version");
            let key = runtime_cache_key(
                &runtime_source(),
                // Étiquette distincte de l'ancienne compilation TLS émulé :
                // invalide les .ll en cache produits sans -fno-emulated-tls.
                "jit-llvm-natls",
                AGNIC_VERSION,
                &clang_ver,
                &host_target(),
            );
            d.join(format!("runtime-{key:016x}.ll"))
        })
    };
    if let Some(p) = &cache_path
        && p.is_file()
        && fs::metadata(p).is_ok_and(|m| m.len() > 0)
        && p.parent().is_some_and(|d| ensure_cache_dir(d).is_ok())
    {
        return Ok(p.clone());
    }
    let out_ll = tmp.path().join("runtime.ll");
    run_tool(
        Command::new(&clang)
            .args([
                "-emit-llvm",
                "-S",
                "-fPIC",
                "-pthread",
                "-O2",
                // TLS natif, pas émulé : le clang LLVM récent abaisse `__thread`
                // en TLS émulé sur Mach-O (`___emutls_get_address`), que le JIT
                // d'`lli` ne résout pas ; le TLV natif est lui résolu par le
                // dyld hôte via la plateforme MachO d'ORC. Sans effet sur ELF
                // (TLS natif déjà par défaut).
                "-fno-emulated-tls",
            ])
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
fn collect_run_imports(start: &Path) -> Option<Vec<PathBuf>> {
    use crate::token::TokenKind;

    fn versioned_candidates(dir: &Path, nom: &str, repo: &str, version: &str) -> Vec<PathBuf> {
        let mut v = Vec::new();
        // Chemin direct relatif avant le repli `.agni-packages` (même ordre
        // que la résolution d'import versionné du parseur).
        if repo.ends_with(".ag") {
            v.push(dir.join(repo));
        } else {
            v.push(dir.join(repo).join(format!("{nom}.ag")));
        }
        // `.agni-packages` du dossier importeur puis de ses ancêtres, via la
        // source de vérité unique `crate::fetch::package_install_path`.
        for anc in dir.ancestors() {
            let installed = crate::fetch::package_install_path(anc, repo, version);
            if repo.ends_with(".ag") {
                if installed.is_file() {
                    v.push(installed);
                    break;
                }
                continue;
            }
            if installed.is_dir() {
                v.push(installed.join(format!("{}.ag", nom)));
                v.push(installed.join("main.ag"));
                if let Ok(rd) = fs::read_dir(&installed) {
                    for entry in rd.flatten() {
                        let p = entry.path();
                        if p.extension().is_some_and(|e| e == "ag") {
                            v.push(p);
                        }
                    }
                }
                break;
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
        // Forme fichier versionnée : `aayaata "util.ag@v2";`
        if let Some((name, version)) = s.rsplit_once('@')
            && version
                .trim_start_matches('v')
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.')
            && !version.is_empty()
        {
            let single = name.trim_end_matches(".ag");
            let mut v = versioned_candidates(dir, single, single, version);
            let ag_repo = format!("{single}.ag");
            for anc in dir.ancestors() {
                let installed = crate::fetch::package_install_path(anc, &ag_repo, version);
                if installed.is_file() {
                    v.push(installed);
                    break;
                }
            }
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
            .filter(|p| !p.as_os_str().is_empty())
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
            // Au-delà, la clé serait tronquée et un fichier omis pourrait
            // changer sans invalider le cache : pas de cache du tout.
            return None;
        }
    }
    Some(out)
}

/// Crée le répertoire de cache en mode `0700` (Unix) et resserre les
/// permissions d'un répertoire préexistant trop ouvert : un binaire en cache
/// est exécuté sans vérification cryptographique, son emplacement ne doit
/// pas être accessible en écriture à d'autres utilisateurs ni être un lien
/// symbolique.
fn ensure_cache_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        let meta = fs::symlink_metadata(dir)?;
        if meta.file_type().is_symlink() {
            return Result::Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "le répertoire de cache ne peut pas être un lien symbolique",
            ));
        }
        if meta.permissions().mode() & 0o7777 != 0o700 {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(dir)
    }
}

/// Cible hôte compilée (`arch-os`), intégrée aux clés de cache.
fn host_target() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

/// Sortie d'un outil externe (`--version`, `-dumpmachine`, …) mémoïsée par
/// `(chemin, argument, taille, mtime)` pour éviter de relancer un sous-processus
/// à chaque appel tout en invalidant immédiatement si le binaire change.
fn cached_tool_output(tool: &Path, arg: &str) -> String {
    type CacheKey = (PathBuf, String, Option<(u64, Option<SystemTime>)>);
    static TOOL_OUTPUTS: OnceLock<Mutex<HashMap<CacheKey, String>>> = OnceLock::new();

    let meta = fs::metadata(tool)
        .ok()
        .map(|m| (m.len(), m.modified().ok()));
    let key = (tool.to_path_buf(), arg.to_string(), meta);
    let cache = TOOL_OUTPUTS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(cached) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return cached.clone();
    }
    let output = match Command::new(tool).arg(arg).stdin(Stdio::null()).output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
        Ok(out) => format!("err:{}:{}", tool.display(), out.status.code().unwrap_or(-1)),
        Result::Err(_) => format!("missing:{}", tool.display()),
    };
    cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, output.clone());
    output
}

/// Empreinte de `gcc` (version + cible `-dumpmachine`), mémoïsée.
fn gcc_fingerprint() -> String {
    match search_path(OsStr::new("gcc")) {
        Some(gcc) => format!(
            "{}\n{}",
            cached_tool_output(&gcc, "--version"),
            cached_tool_output(&gcc, "-dumpmachine")
        ),
        None => "missing:gcc".to_string(),
    }
}

/// Empreinte de la chaîne d'outils native (`target`, `gcc`, `llc`, `opt`) et
/// du compilateur lui-même (`agnic`), intégrée à la clé du cache de
/// `agnic run`.
#[derive(Clone)]
struct ToolchainFingerprint {
    target: String,
    gcc: String,
    llc: String,
    opt: String,
    agnic: String,
}

/// Empreinte du compilateur : version, chemin, taille et date de modification
/// de l'exécutable. Deux builds de même version génèrent du code différent
/// (développement, correctif du codegen) : ils ne doivent pas se partager
/// les binaires mis en cache par `agnic run`, sinon un programme recompilé
/// par un compilateur corrigé réexécute l'ancien binaire.
fn compiler_fingerprint() -> String {
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "?".to_string());
    let meta = std::env::current_exe()
        .ok()
        .and_then(|p| fs::metadata(p).ok());
    format!(
        "{AGNIC_VERSION}|{exe}|{:?}|{:?}",
        meta.as_ref().map(|m| m.len()),
        meta.as_ref().and_then(|m| m.modified().ok())
    )
}

fn current_toolchain_fingerprint() -> Option<ToolchainFingerprint> {
    let llc_path = find_llc().ok()?;
    let opt_path = find_opt_tool(&llc_path).ok()?;
    Some(ToolchainFingerprint {
        target: host_target(),
        gcc: gcc_fingerprint(),
        llc: cached_tool_output(&llc_path, "--version"),
        opt: cached_tool_output(&opt_path, "--version"),
        agnic: compiler_fingerprint(),
    })
}

/// Calcule le hachage FNV-1a 64 bits du cache `agnic run` pour un jeu donné
/// de sources et une empreinte de chaîne d'outils.
fn run_cache_key_with_toolchain(
    input_file: &Path,
    debug_checks: bool,
    files: &std::collections::BTreeSet<PathBuf>,
    toolchain: &ToolchainFingerprint,
) -> Option<u64> {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for &b in (bytes.len() as u64).to_le_bytes().iter().chain(bytes) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    feed(b"agni-run-v6");
    feed(AGNIC_VERSION.as_bytes());
    // Le code généré dépend du compilateur lui-même, pas seulement de sa
    // version : deux builds de même version ne partagent pas le cache.
    feed(toolchain.agnic.as_bytes());
    feed(toolchain.target.as_bytes());
    feed(toolchain.gcc.as_bytes());
    feed(toolchain.llc.as_bytes());
    feed(toolchain.opt.as_bytes());
    // Le binaire lié embarque le runtime : tout changement de `runtime.c`
    // doit invalider le cache (la version seule ne suffit pas en dev).
    feed(runtime_source().as_bytes());
    feed(&[debug_checks as u8]);
    feed(input_file.to_string_lossy().as_bytes());
    // Mêmes intrants que la compilation : mots-clés alternatifs et outils choisis.
    if let Some(kw) = std::env::var_os("AGNI_KEYWORDS_FILE").filter(|v| !v.is_empty()) {
        feed(kw.to_string_lossy().as_bytes());
        if let Ok(bytes) = fs::read(&kw) {
            feed(&bytes);
        }
    }
    if let Some(llc) = std::env::var_os("AGNI_LLC").filter(|v| !v.is_empty()) {
        feed(llc.to_string_lossy().as_bytes());
    }
    if let Some(opt) = std::env::var_os("AGNI_OPT").filter(|v| !v.is_empty()) {
        feed(opt.to_string_lossy().as_bytes());
    }
    for f in files {
        feed(f.to_string_lossy().as_bytes());
        feed(&fs::read(f).ok()?);
    }
    Some(h)
}

/// Clé du cache `agnic run` : FNV-1a sur la version, la cible, les versions
/// de `gcc`/`llc`/`opt`, le mode debug, le runtime embarqué et le contenu des
/// fichiers réellement importés par le programme (graphe des imports, stdlib
/// comprise). `None` si le cache est désactivé, si le fichier d'entrée est
/// absent ou illisible, ou si un outil requis est introuvable.
fn cached_run_bin(input_file: &Path, debug_checks: bool) -> Option<PathBuf> {
    if cache_disabled() || !input_file.is_file() {
        return None;
    }
    let dir = cache_dir()?;
    let toolchain = current_toolchain_fingerprint()?;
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
    let imports = collect_run_imports(input_file)?;
    files.extend(imports);
    let mut std_files = Vec::new();
    collect_ag(&std_dir(), &mut std_files, 0);
    files.extend(std_files);

    let h = run_cache_key_with_toolchain(input_file, debug_checks, &files, &toolchain)?;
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
        .map(|info| (info.program, info.symbols))
}

/// Programme vérifié, symboles LSP, spans BCE prouvés (P3) et hints de
/// récupération de Data Stack (PLAN_CORR_PILE_PAR_APPEL). Struct nommée :
/// ajouter un champ ne casse pas les appelants.
pub(crate) struct FrontendInfo {
    pub(crate) program: Program,
    pub(crate) symbols: Vec<crate::typechecker::SymbolInfo>,
    pub(crate) proven_bounds: HashSet<(String, Span)>,
    pub(crate) reclaim_hints: crate::typechecker::ReclaimHints,
}

/// Frontend complet : programme, symboles LSP et spans BCE prouvés (P3).
pub(crate) fn frontend_with_info(
    source: &str,
    name: &str,
    base_dir: Option<PathBuf>,
    allow_no_main: bool,
    overlays: HashMap<PathBuf, String>,
) -> Result<FrontendInfo, Diag> {
    // Sur la pile du compilateur, directement ; sinon (appelant de la
    // bibliothèque sur un thread ordinaire) sur un worker à grande pile.
    if on_compiler_stack() {
        return frontend_with_info_inner(source, name, base_dir, allow_no_main, overlays);
    }
    let (source, name) = (source.to_string(), name.to_string());
    run_on_compiler_stack(move || {
        frontend_with_info_inner(&source, &name, base_dir, allow_no_main, overlays)
    })
}

fn frontend_with_info_inner(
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
    let info = TypeChecker::new()
        .allow_no_main(allow_no_main)
        .check_concrete_with_info(&ast)?;

    Ok(FrontendInfo {
        program: ast,
        symbols: info.symbols,
        proven_bounds: info.proven_bounds,
        reclaim_hints: info.reclaim_hints,
    })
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
    // Frontend et codegen ensemble sur la pile du compilateur (les deux
    // descendent récursivement dans l'AST).
    if on_compiler_stack() {
        return compile_to_ir_inner(source, name, base_dir, debug_checks);
    }
    let (source, name) = (source.to_string(), name.to_string());
    run_on_compiler_stack(move || compile_to_ir_inner(&source, &name, base_dir, debug_checks))
}

fn compile_to_ir_inner(
    source: &str,
    name: &str,
    base_dir: Option<PathBuf>,
    debug_checks: bool,
) -> Result<String, Diag> {
    let info = frontend_with_info(source, name, base_dir, false, HashMap::new())?;
    for w in diag::take_warnings() {
        eprintln!("{w}");
    }
    diag::set_current(Span::NONE);
    let mut cg = CodeGen::new(debug_checks);
    cg.set_proven_bounds(info.proven_bounds);
    cg.set_reclaim_hints(info.reclaim_hints);
    cg.generate(&info.program)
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

/// Comme [`frontend`], avec les spans BCE (P3) et les hints de
/// récupération pour le codegen.
fn frontend_info(input_file: &Path, allow_no_main: bool) -> Result<FrontendInfo, Diag> {
    let source = fs::read_to_string(input_file)
        .map_err(|e| format!("Impossible de lire le fichier {:?}: {}", input_file, e))?;

    let parent_dir = input_file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    let info = frontend_with_info(
        &source,
        &input_file.to_string_lossy(),
        Some(parent_dir),
        allow_no_main,
        HashMap::new(),
    )?;
    for w in diag::take_warnings() {
        eprintln!("{w}");
    }
    Ok(info)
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
    let info = frontend_info(input_file, shared)?;

    // 4. Génération du code LLVM IR
    // Mode debug : les contrôles d'overflow arithmétique sont émis si
    // --debug est passé, ou implicitement quand aucune optimisation n'est
    // demandée (-O 0) — un build non optimisé est un build de debug.
    let debug_checks = debug_checks || opt == OptLevel::O0;
    diag::set_current(Span::NONE);
    let mut codegen = CodeGen::new(debug_checks);
    codegen.set_proven_bounds(info.proven_bounds);
    codegen.set_reclaim_hints(info.reclaim_hints);
    let llvm_ir = codegen.generate(&info.program)?;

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
        // Les LLVM récents ont retiré `-Os`/`-Oz` de `opt` (« Use O2 in
        // conjunction with the optsize attribute instead ») : le codegen
        // n'émet pas d'attribut `optsize`, donc le repli `-O2` ne perd que
        // le choix du pipeline de passes, rien de sémantique. Ancien LLVM :
        // le drapeau d'origine fonctionne. Sonde sur le module réel,
        // sans écriture (`-disable-output`).
        let flag = match opt.opt_flag() {
            f @ ("-Os" | "-Oz") => {
                let probe = Command::new(&opt_bin)
                    .arg(f)
                    .arg("-disable-output")
                    .arg(&ll_path)
                    .stdin(Stdio::null())
                    .output();
                match probe {
                    Ok(p) if p.status.success() => f,
                    _ => "-O2",
                }
            }
            f => f,
        };
        run_tool(
            Command::new(&opt_bin)
                // `-S` : `opt` écrit sinon du bitcode, et `--emit-llvm`
                // publierait un fichier binaire.
                .arg("-S")
                .arg(flag)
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
    for e in &info.program.extern_fns {
        if let Some(lib) = e.lib.as_deref()
            && !libs.contains(&lib)
        {
            libs.push(lib);
        }
    }
    for lib in libs {
        if !is_valid_extern_lib_name(lib) {
            return Err(Diag::from(format!(
                "Nom de bibliothèque externe invalide : '{}'",
                lib
            )));
        }
        gcc.arg(format!("-l{}", lib));
    }
    // Édition de liens vers un fichier d'étape du répertoire cible, puis
    // `rename` atomique (cohérent avec `write_file_atomic`) : une compilation
    // interrompue ou concurrente ne laisse jamais un binaire tronqué à la
    // place du précédent. L'étape est unique (pid + compteur) et nettoyée en
    // cas d'échec.
    static LINK_STAGE_SEQ: AtomicU64 = AtomicU64::new(0);
    let out_parent = output_bin
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // Une étape nommée `.agnic-link-<pid>-<seq>.tmp` survit à un SIGKILL
    // entre gcc et le rename : on balaie celles dont le pid porteur est mort
    // (un pid vivant appartient peut-être à un build concurrent, on n'y
    // touche pas). Runtime non porté sous Windows : pas d'étapes à purger.
    #[cfg(unix)]
    purge_dead_link_stages(out_parent);
    let staged_bin = out_parent.join(format!(
        ".agnic-link-{}-{}.tmp",
        std::process::id(),
        LINK_STAGE_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    gcc.arg("-o").arg(&staged_bin);
    if let Result::Err(e) = run_tool(&mut gcc, "gcc (édition de liens)") {
        let _ = fs::remove_file(&staged_bin);
        return Err(e);
    }
    if let Result::Err(e) = fs::rename(&staged_bin, output_bin) {
        let _ = fs::remove_file(&staged_bin);
        return Err(Diag::from(format!(
            "installation du binaire {} impossible : {}",
            output_bin.display(),
            e
        )));
    }

    Ok(())
}

/// Supprime les étapes d'édition de liens (`.agnic-link-<pid>-<seq>.tmp`)
/// laissées au sol par des compilateurs tués entre gcc et le rename. La
/// vivacité d'un pid se vérifie par `kill -0` — PAS par `/proc/<pid>`,
/// inexistant sur macOS où tous les pids paraîtraient morts : des
/// compilations concurrentes (les corpus e2e compilent en parallèle dans
/// un même répertoire) se seraient volé leurs étapes en cours. `kill -0`
/// qui ne peut pas être lancé vaut vivant (prudence : ne pas supprimer).
#[cfg(unix)]
fn purge_dead_link_stages(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(rest) = name.strip_prefix(".agnic-link-") else {
            continue;
        };
        let Some(pid_str) = rest.split('-').next() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        if pid == std::process::id() {
            continue;
        }
        let alive = Command::new("kill")
            .arg("-0")
            .arg(pid.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if alive {
            continue;
        }
        let _ = fs::remove_file(entry.path());
    }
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

/// Nom symbolique des signaux courants. Utilisé uniquement par le chemin
/// Unix de `exit_code_for` (les codes de sortie Windows sont toujours
/// explicites, jamais des signaux).
#[cfg(unix)]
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
            // `mode` n'existe que sous Unix : hors Unix, `builder` n'a pas
            // besoin d'être mutable.
            #[cfg_attr(not(unix), allow(unused_mut))]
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

/// Artefact de cache (`agnic run`, objet runtime `.o`) digne de confiance :
/// fichier **régulier** (lu via `symlink_metadata` : un lien symbolique, même
/// vers un exécutable valide, est refusé), non vide, et appartenant à
/// l'utilisateur courant — un cache écrit ou remplacé par un autre uid est
/// ignoré, on recompile plutôt que d'exécuter du contenu douteux.
///
/// `std` n'expose pas `geteuid` : l'uid effectif est déduit du propriétaire
/// d'un fichier-sonde fraîchement créé dans le même répertoire (un fichier
/// créé par le processus appartient à son uid effectif). Une sonde impossible
/// à créer (répertoire non écrivable par nous) vaut « pas de confiance ».
#[cfg(unix)]
fn trusted_cache_artifact(p: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = fs::symlink_metadata(p) else {
        return false;
    };
    if !meta.is_file() || meta.len() == 0 {
        return false;
    }
    let Some(dir) = p.parent() else {
        return false;
    };
    let probe = dir.join(format!(
        ".agnic-euid-{}-{}",
        std::process::id(),
        now_nanos()
    ));
    // `create_new` : échoue si un lien ou fichier porte déjà ce nom.
    let created = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe);
    let probe_file = match created {
        Result::Ok(f) => f,
        Result::Err(_) => return false,
    };
    drop(probe_file);
    let uid = fs::symlink_metadata(&probe).map(|m| m.uid());
    let _ = fs::remove_file(&probe);
    uid.is_ok_and(|uid| uid == meta.uid())
}

/// Artefact de cache digne de confiance (hors unix : fichier régulier non vide,
/// sans contrôle de propriétaire).
#[cfg(not(unix))]
fn trusted_cache_artifact(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.len() > 0)
}

fn runtime_object(tmp: &TempDir, opt: OptLevel) -> Result<PathBuf, Diag> {
    ensure_runtime_portable()?;
    let gcc_flag = opt.gcc_flag();
    let cache = if cache_disabled() { None } else { cache_dir() };
    let Some(dir) = cache else {
        return compile_runtime(tmp, gcc_flag);
    };

    let key = runtime_cache_key(
        &runtime_source(),
        gcc_flag,
        AGNIC_VERSION,
        &gcc_fingerprint(),
        &host_target(),
    );
    let cached = dir.join(format!("runtime-{:016x}.o", key));
    if trusted_cache_artifact(&cached) && ensure_cache_dir(&dir).is_ok() {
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
/// contrairement à `DefaultHasher`) sur les champs préfixés par leur longueur
/// (source du runtime, drapeaux, version d'`agnic`, empreinte du compilateur
/// `gcc`/`clang` et cible).
fn runtime_cache_key(
    runtime_src: &str,
    gcc_flag: &str,
    version: &str,
    tool_version: &str,
    target: &str,
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for &b in (bytes.len() as u64).to_le_bytes().iter().chain(bytes) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    feed(b"agni-runtime-v2");
    feed(runtime_src.as_bytes());
    feed(gcc_flag.as_bytes());
    feed(RUNTIME_CFLAGS.join(" ").as_bytes());
    feed(version.as_bytes());
    feed(tool_version.as_bytes());
    feed(target.as_bytes());
    h
}

// ---------------------------------------------------------------------------
// Recherche de llc
// ---------------------------------------------------------------------------

/// Localise `llc` : (1) variable `AGNI_LLC` (chemin, ou nom cherché dans le
/// PATH) ; (2) outils LLVM de rustup (`<sysroot>/lib/rustlib/<hôte>/bin/llc`,
/// hôte lu dans `rustc -vV`) ; (3) `llc` puis `llc-<N>` dans le PATH.
///
/// Note de revue : `find_jit_tool`, `find_llc` et `find_opt_tool` partagent
/// le préfixe « variable d'environnement » (extrait ci-dessus dans
/// [`tool_from_env`]) mais divergent ensuite — ordres de recherche
/// différents (rustc sysroot en tête pour `llc`, en queue pour les outils
/// JIT), plages de versions distinctes (`llc-10..=40` vs `/usr/lib/llvm-21..17`)
/// et messages d'échec spécifiques (liste des chemins essayés pour `llc`).
/// Une factorisation complète paramétrée n'a pas été jugée sûre ici : elle
/// exigerait de réordonner des recherches observables ; les comportements
/// actuels sont donc préservés tel quel.
fn find_llc() -> Result<PathBuf, Diag> {
    if let Some(res) = tool_from_env("AGNI_LLC", " llc") {
        return res;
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
    if let Some(res) = tool_from_env("AGNI_OPT", " opt") {
        return res;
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
    fn trusted_cache_artifact_rejects_missing_empty_and_symlinks() {
        // Revue du 21/12 : l'artefact de cache est exécuté/lié — un lien
        // symbolique (même vers un binaire valide), un fichier vide ou
        // absent ne doit pas être digne de confiance ; un fichier régulier
        // du même utilisateur l'est.
        let dir = std::env::temp_dir().join(format!(
            "agnic-tca-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("reel");
        fs::write(&target, b"MZ ou ELF, peu importe").unwrap();

        assert!(
            !trusted_cache_artifact(&dir.join("absent")),
            "fichier absent"
        );
        assert!(!trusted_cache_artifact(&dir.join("reel.inexistant")));

        let empty = dir.join("vide");
        fs::write(&empty, b"").unwrap();
        assert!(!trusted_cache_artifact(&empty), "fichier vide");

        #[cfg(unix)]
        {
            let link = dir.join("lien");
            std::os::unix::fs::symlink(&target, &link).unwrap();
            // `symlink_metadata` : le lien lui-même n'est pas un fichier
            // régulier → refusé, même s'il vise un binaire valide.
            assert!(!trusted_cache_artifact(&link), "lien symbolique");
        }

        assert!(
            trusted_cache_artifact(&target),
            "fichier régulier de l'utilisateur"
        );

        let _ = fs::remove_dir_all(&dir);
    }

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

        let k = runtime_cache_key("src", "-O2", "0.1.0", "gcc 14.2", "x86_64-linux");
        assert_eq!(
            k,
            runtime_cache_key("src", "-O2", "0.1.0", "gcc 14.2", "x86_64-linux")
        );
        assert_ne!(
            k,
            runtime_cache_key("src2", "-O2", "0.1.0", "gcc 14.2", "x86_64-linux")
        );
        assert_ne!(
            k,
            runtime_cache_key("src", "-O0", "0.1.0", "gcc 14.2", "x86_64-linux")
        );
        assert_ne!(
            k,
            runtime_cache_key("src", "-O2", "0.1.1", "gcc 14.2", "x86_64-linux")
        );
        // Changement de version d'outil ou de cible : clé distincte (B4).
        assert_ne!(
            k,
            runtime_cache_key("src", "-O2", "0.1.0", "gcc 15.2", "x86_64-linux")
        );
        assert_ne!(
            k,
            runtime_cache_key("src", "-O2", "0.1.0", "gcc 14.2", "aarch64-linux")
        );
        // Préfixe de longueur : pas d'ambiguïté de concaténation.
        assert_ne!(
            runtime_cache_key("ab", "-O2", "1", "g", "t"),
            runtime_cache_key("a", "b-O2", "1", "g", "t")
        );
    }

    #[test]
    fn run_cache_key_changes_with_toolchain_and_target() {
        let tmp = TempDir::new("agni-run-key").unwrap();
        let src = tmp.path().join("p.ag");
        fs::write(&src, "karyam mukhyam() -> purnanka { pratigaccha 0; }\n").unwrap();
        let mut files = std::collections::BTreeSet::new();
        files.insert(src.clone());

        let base = ToolchainFingerprint {
            target: "x86_64-linux".to_string(),
            gcc: "gcc 15.2".to_string(),
            llc: "LLVM 22.1".to_string(),
            opt: "LLVM 22.1".to_string(),
            agnic: compiler_fingerprint(),
        };
        let k0 = run_cache_key_with_toolchain(&src, false, &files, &base).unwrap();
        assert_eq!(
            k0,
            run_cache_key_with_toolchain(&src, false, &files, &base).unwrap()
        );
        for alt in [
            ToolchainFingerprint {
                target: "aarch64-linux".to_string(),
                ..base.clone()
            },
            ToolchainFingerprint {
                gcc: "gcc 14.0".to_string(),
                ..base.clone()
            },
            ToolchainFingerprint {
                llc: "LLVM 21.0".to_string(),
                ..base.clone()
            },
            ToolchainFingerprint {
                opt: "LLVM 21.0".to_string(),
                ..base.clone()
            },
            // Même version, autre build du compilateur.
            ToolchainFingerprint {
                agnic: format!("{}|autre-build", base.agnic),
                ..base.clone()
            },
        ] {
            assert_ne!(
                k0,
                run_cache_key_with_toolchain(&src, false, &files, &alt).unwrap()
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn cached_tool_output_memoizes_subprocess_calls() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = TempDir::new("agni-tool-memo").unwrap();
        let counter = tmp.path().join("count.txt");
        let tool = tmp.path().join("fake-tool");
        fs::write(
            &tool,
            format!(
                "#!/bin/sh\nprintf x >> \"{}\"\necho \"fake-tool 1.0\"\n",
                counter.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();

        let v1 = cached_tool_output(&tool, "--version");
        let v2 = cached_tool_output(&tool, "--version");
        let v3 = cached_tool_output(&tool, "--version");
        assert_eq!(v1.trim(), "fake-tool 1.0");
        assert_eq!(v1, v2);
        assert_eq!(v2, v3);
        assert_eq!(
            fs::read_to_string(&counter).unwrap().len(),
            1,
            "l'outil ne doit être exécuté qu'une seule fois (mémoïsation)"
        );
    }

    #[cfg(unix)]
    #[test]
    fn ensure_cache_dir_tightens_existing_open_permissions() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let tmp = TempDir::new("agni-cache-perm").unwrap();
        let dir = tmp.path().join("cache");
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        ensure_cache_dir(&dir).unwrap();
        let mode = fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(
            mode, 0o700,
            "le dossier préexistant doit être resserré à 0700"
        );

        fs::set_permissions(&dir, fs::Permissions::from_mode(0o777)).unwrap();
        ensure_cache_dir(&dir).unwrap();
        let mode = fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);

        let link = tmp.path().join("cache_link");
        symlink(&dir, &link).unwrap();
        assert!(
            ensure_cache_dir(&link).is_err(),
            "un lien symbolique ne doit pas être accepté comme répertoire de cache"
        );
    }

    #[test]
    fn extern_lib_name_validation_rule() {
        for ok in ["m", "c", "sqlite3", "SDL3", "foo-bar_1.2", "z"] {
            assert!(is_valid_extern_lib_name(ok), "rejeté à tort : {ok:?}");
        }
        for bad in [
            "", "-lm", "-m", ".hidden", ".", "..", "stdc++", "a+b", "a/b", "a\\b", "a b", "libé",
        ] {
            assert!(!is_valid_extern_lib_name(bad), "accepté à tort : {bad:?}");
        }
    }
}
