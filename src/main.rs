use agni::compiler::{Compiler, CompilerOptions, OptLevel, exit_code_for, toolchain_report};
use agni::fetch::FetchOptions;
use clap::{Parser as ClapParser, Subcommand};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(ClapParser)]
#[command(name = "agnic")]
#[command(version)]
#[command(
    about = "🔥 Compilateur natif Agni (अग्नि) basé sur le sanskrit et LLVM",
    long_about = "Agni (अग्नि) est un langage de programmation inspiré de la structure formelle du sanskrit, compilé directement en binaire natif via LLVM."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Compile un fichier source .ag en exécutable machine natif
    Compile {
        /// Fichier source Agni (.ag)
        file: PathBuf,

        /// Nom du binaire natif de sortie
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Conserve le fichier LLVM IR intermédiaire (.ll)
        #[arg(long)]
        emit_llvm: bool,

        /// Niveau d'optimisation (0, 1, 2, 3, s, z). `s` et `z` optimisent le
        /// runtime pour la taille (gcc -Os) ; llc ne connaissant que -O0..-O3,
        /// le code Agni est alors compilé en -O2.
        #[arg(short = 'O', long, default_value = "2", value_parser = OptLevel::parse)]
        opt_level: OptLevel,

        /// Active les contrôles d'overflow arithmétique en mode debug (implicite avec -O 0)
        #[arg(long)]
        debug: bool,

        /// Produire une bibliothèque partagée (.so) des fonctions `export` (P3) ; `main` devient optionnel
        #[arg(long)]
        shared: bool,
    },

    /// Vérifie la syntaxe et le typage statique sans produire de binaire
    Check {
        /// Fichier source Agni (.ag)
        file: PathBuf,
    },

    /// Compile et exécute immédiatement un fichier Agni (.ag)
    Run {
        /// Fichier source Agni (.ag)
        file: PathBuf,

        /// Active les contrôles d'overflow arithmétique en mode debug
        #[arg(long)]
        debug: bool,

        /// Exécution JIT en mémoire via lli (P3) : ni llc ni lien natif
        #[arg(long)]
        jit: bool,

        /// Arguments transmis au programme, après `--` (obligatoire :
        /// sans lui, `--debug`/`--jit` après le fichier sont appliqués)
        #[arg(last = true, num_args = 0..)]
        args: Vec<OsString>,
    },

    /// Affiche les jetons d'un fichier (référence pour le lexer auto-hébergé)
    Lex {
        /// Fichier source Agni (.ag)
        file: PathBuf,
    },

    /// Affiche l'AST d'un fichier seul au format canonique
    /// (référence pour le parseur auto-hébergé)
    Parse {
        /// Fichier source Agni (.ag)
        file: PathBuf,

        /// Offsets de source (@début.fin) sur chaque nœud
        #[arg(long)]
        spans: bool,

        /// Suivre les imports et résoudre les noms (programme complet)
        #[arg(long)]
        resolve: bool,
    },

    /// Diagnostique l'environnement : llc, gcc, bibliothèque standard
    Toolchain,

    /// Serveur de langage LSP sur stdio (diagnostics réels, hover,
    /// définition, complétion) branché sur le compilateur
    Lsp,

    /// Installe les paquets versionnés d'un programme (registre local ou dépôts distants verrouillés dans agni.lock)
    Fetch {
        /// Fichier source Agni (.ag)
        file: PathBuf,

        /// Réinstaller même si le paquet est déjà présent (sans modifier agni.lock)
        #[arg(long)]
        force: bool,

        /// Accepter les nouveaux commits distants et mettre à jour agni.lock
        #[arg(long)]
        update_lock: bool,
    },

    /// Formate un fichier .ag (indentation canonique, sur place)
    Format {
        /// Fichier source Agni (.ag)
        file: PathBuf,

        /// Ne rien écrire : échoue (code 1) si le fichier diffère du format canonique
        #[arg(long)]
        check: bool,
    },
}

/// Écrit `s` sur stdout en ignorant les erreurs d'écriture (le canal est
/// utilisé pour les sorties d'information ; un sink fermé ne doit pas
/// paniquer).
fn print_stdout(s: &str) {
    use std::io::Write as _;
    let _ = std::io::stdout().write_all(s.as_bytes());
}

/// Diagnostic canonique du parseur (`agnic parse`) : une ligne
/// `erreur ligne:colonne: message`, le message sans sa position finale
/// (`diag::strip_trailing_position`), la position recalculée depuis
/// l'étiquette principale comme `src/diag.rs`. C'est le format que le
/// parseur auto-hébergé doit reproduire à l'identique.
fn canonical_diag(e: &agni::diag::Diag, src: &str) -> String {
    let (line, col) = match e.labels.first().map(|(span, _)| *span) {
        Some(span) if span != agni::diag::Span::NONE => {
            // Position dans le fichier du span (un import en mode résolu
            // porte un offset dans SON fichier, pas dans le principal).
            let owned = agni::diag::source_at(span.file).map(|(_, t)| t);
            let text: &str = owned.as_deref().unwrap_or(src);
            let mut start = span.start.min(text.len());
            while start > 0 && !text.is_char_boundary(start) {
                start -= 1;
            }
            let upto = &text[..start];
            (
                upto.matches('\n').count() + 1,
                upto.rsplit('\n').next().unwrap_or("").chars().count() + 1,
            )
        }
        _ => (1, 1),
    };
    format!(
        "erreur {}:{}: {}\n",
        line,
        col,
        agni::diag::strip_trailing_position(&e.message)
    )
}

/// Rendu canonique d'un jeton pour `agnic lex`, référence du lexer
/// auto-hébergé (`selfhost/lexer.ag`) : identique au `Debug` de Rust
/// sauf l'échappement des chaînes — seuls `"`, `\\`, les contrôles
/// usuels (`\n` `\r` `\t`) et les autres C0/DEL (`\u{hex}`) sont
/// échappés ; tout le reste (dont les marques combinantes, que
/// `escape_debug` échapperait en `\u{...}`) est imprimé tel quel.
fn format_token_kind(kind: &agni::token::TokenKind) -> String {
    fn escape(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                    out.push_str(&format!("\\u{{{:x}}}", c as u32));
                }
                c => out.push(c),
            }
        }
        out
    }
    match kind {
        agni::token::TokenKind::Ident(s) => format!("Ident(\"{}\")", escape(s)),
        agni::token::TokenKind::StringLit(s) => format!("StringLit(\"{}\")", escape(s)),
        agni::token::TokenKind::FloatLit { value, text } => {
            format!(
                "FloatLit {{ value: {:?}, text: \"{}\" }}",
                value,
                escape(text)
            )
        }
        other => format!("{:?}", other),
    }
}

/// Le pilote s'exécute sur la pile du compilateur
/// ([`agni::compiler::run_on_compiler_stack`]) : le parseur, le typeur et le
/// codegen descendent récursivement dans l'AST (profondeur bornée par le
/// parseur), et chaque niveau coûte plusieurs kio de pile — la pile principale
/// par défaut y déborde. La pile virtuelle est réservée paresseusement par
/// l'OS ; en cas d'échec de création du thread, on retombe sur le thread
/// courant.
fn main() {
    agni::compiler::run_on_compiler_stack(run_cli)
}

fn run_cli() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Compile {
            file,
            output,
            emit_llvm,
            opt_level,
            debug,
            shared,
        } => {
            println!(
                "🔥 Compilation d'Agni : {:?} [Opt: {}] ...",
                file, opt_level
            );
            if debug {
                println!("🐞 Mode debug : contrôles d'overflow arithmétique activés");
            }
            match Compiler::compile(CompilerOptions {
                input_file: file,
                output_file: output,
                emit_llvm,
                opt_level,
                debug_checks: debug,
                shared,
            }) {
                Ok(out_path) => {
                    println!("✨ Succès ! Binaire natif généré : {:?}", out_path);
                }
                Err(e) => {
                    eprint!("❌ ");
                    agni::diag::print(&e);
                    exit(1);
                }
            }
        }
        Commands::Check { file } => {
            println!("🔍 Vérification statique de {:?} ...", file);
            match Compiler::check(&file) {
                Ok(()) => {
                    println!(
                        "✨ Code Agni valide : syntaxe et typage statique vérifiés avec succès !"
                    );
                }
                Err(e) => {
                    eprint!("❌ ");
                    agni::diag::print(&e);
                    exit(1);
                }
            }
        }
        Commands::Lsp => {
            exit(agni::lsp::serve());
        }
        Commands::Lex { file } => {
            let src = match fs::read_to_string(&file) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("❌ Impossible de lire {:?} : {}", file, e);
                    exit(1);
                }
            };
            match agni::lexer::Lexer::named(&file.to_string_lossy(), &src).tokenize() {
                Ok(tokens) => {
                    for tok in tokens {
                        print_stdout(&format!("{}\n", format_token_kind(&tok.kind)));
                    }
                }
                Err(e) => {
                    eprint!("❌ ");
                    agni::diag::print(&e);
                    exit(1);
                }
            }
        }
        Commands::Parse {
            file,
            spans,
            resolve,
        } => {
            let src = match fs::read_to_string(&file) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("❌ Impossible de lire {:?} : {}", file, e);
                    exit(1);
                }
            };
            let tokens = match agni::lexer::Lexer::named(&file.to_string_lossy(), &src).tokenize() {
                Ok(t) => t,
                Err(e) => {
                    print_stdout(&canonical_diag(&e, &src));
                    exit(1);
                }
            };
            let parsed = if resolve {
                let base_dir = file.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                agni::parser::Parser::with_base_dir(tokens, base_dir).parse_program()
            } else {
                agni::parser::Parser::new(tokens)
                    .single_file()
                    .parse_program_unresolved()
            };
            match parsed {
                Ok(program) => {
                    print_stdout(&agni::ast_dump::dump_program(&program, spans));
                }
                Err(e) => {
                    print_stdout(&canonical_diag(&e, &src));
                    exit(1);
                }
            }
        }
        Commands::Fetch {
            file,
            force,
            update_lock,
        } => match agni::fetch::fetch_imports_with_options(
            &file,
            FetchOptions { force, update_lock },
        ) {
            Ok(installed) => {
                for label in installed {
                    println!("installé {label}");
                }
            }
            Err(e) => {
                eprintln!("❌ {e}");
                exit(1);
            }
        },
        Commands::Format { file, check } => {
            let src = match fs::read_to_string(&file) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("❌ Impossible de lire {:?} : {}", file, e);
                    exit(1);
                }
            };
            let formatted = agni::format::format_source(&src);
            if check {
                if formatted != src {
                    eprintln!("❌ formatage différent : {:?}", file);
                    exit(1);
                }
            } else if let Err(e) = write_file_atomic(&file, &formatted) {
                eprintln!("❌ Impossible d'écrire {:?} : {}", file, e);
                exit(1);
            }
        }
        Commands::Toolchain => {
            let (report, ok) = toolchain_report();
            println!("{report}");
            if !ok {
                exit(1);
            }
        }

        Commands::Run {
            file,
            debug,
            jit,
            args,
        } => {
            // `run` n'écrit RIEN sur stdout en dehors de la sortie du programme :
            // les diagnostics du compilateur vont sur stderr.
            let result = if jit {
                Compiler::run_jit(&file, debug, &args)
            } else {
                Compiler::run(&file, debug, &args)
            };
            match result {
                Ok(status) => {
                    let (code, message) = exit_code_for(&status);
                    if let Some(m) = message {
                        eprintln!("❌ {} (code de sortie {})", m, code);
                    }
                    exit(code);
                }
                Err(e) => {
                    eprint!("❌ ");
                    agni::diag::print(&e);
                    exit(1);
                }
            }
        }
    }
}

/// Garde RAII : supprime le fichier temporaire sur tout chemin d'erreur ou de
/// panique, sauf s'il a été désarmé après le `rename` final.
struct TempFileGuard {
    path: PathBuf,
    armed: bool,
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Écrit `content` dans `file` de façon atomique :
/// - politique symlink explicite : résout d'abord tout lien symbolique via
///   `canonicalize` pour remplacer la cible atomiquement dans son propre
///   répertoire, sans jamais remplacer le lien par un fichier ordinaire ;
/// - conserve les permissions d'origine (et refuse d'écraser un fichier en
///   lecture seule) ;
/// - écrit dans un fichier temporaire unique (`create_new`) du même répertoire,
///   puis remplace la cible par `rename` ; tout échec nettoie le temporaire.
fn write_file_atomic(file: &Path, content: &str) -> io::Result<()> {
    let target = fs::canonicalize(file)?;
    let orig_perms = fs::metadata(&target)?.permissions();
    if orig_perms.readonly() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "fichier en lecture seule",
        ));
    }
    let parent = target.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "impossible de déterminer le répertoire parent",
        )
    })?;

    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);

    let (mut tmp_file, tmp_path) = {
        let mut created = None;
        for _ in 0..1000 {
            let seq = SEQ.fetch_add(1, Ordering::Relaxed);
            let cand = parent.join(format!(
                ".agnic-fmt-{}-{nanos}-{seq}.tmp",
                std::process::id()
            ));
            let mut opts = OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            match opts.open(&cand) {
                Ok(f) => {
                    created = Some((f, cand));
                    break;
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        created.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                "impossible de créer un fichier temporaire unique",
            )
        })?
    };

    let mut guard = TempFileGuard {
        path: tmp_path,
        armed: true,
    };
    tmp_file.write_all(content.as_bytes())?;
    tmp_file.flush()?;
    tmp_file.set_permissions(orig_perms)?;
    // Durabilité : flush les données et métadonnées sur le disque avant le
    // renommage, pour qu'un `rename` qui survit à un crash ne pointe jamais
    // vers un contenu perdu (fichier au contenu vide ou partiel).
    tmp_file.sync_all()?;
    drop(tmp_file);

    fs::rename(&guard.path, &target)?;
    guard.armed = false;
    // Durabilité du rename lui-même : sans fsync du répertoire, un crash
    // peut faire perdre le renommage (l'ancien fichier réapparaît, intact
    // — pas de corruption, mais la mise à jour disparaît). Meilleur effort :
    // certains systèmes de fichiers refusent l'ouverture de répertoires.
    #[cfg(unix)]
    if let Some(parent) = target.parent()
        && let Ok(dir) = std::fs::File::open(parent)
    {
        let _ = dir.sync_all();
    }
    Ok(())
}
