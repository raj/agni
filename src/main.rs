use agni::compiler::{Compiler, CompilerOptions, OptLevel, exit_code_for, toolchain_report};
use clap::{Parser as ClapParser, Subcommand};
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process::exit;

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

        /// Arguments transmis au programme, après `--`
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, num_args = 0..)]
        args: Vec<OsString>,
    },

    /// Affiche les jetons d'un fichier (référence pour le lexer auto-hébergé)
    Lex {
        /// Fichier source Agni (.ag)
        file: PathBuf,
    },

    /// Diagnostique l'environnement : llc, gcc, bibliothèque standard
    Toolchain,

    /// Serveur de langage LSP sur stdio (diagnostics réels, hover,
    /// définition, complétion) branché sur le compilateur
    Lsp,

    /// Installe les paquets versionnés d'un programme depuis le registre local
    Fetch {
        /// Fichier source Agni (.ag)
        file: PathBuf,

        /// Réinstaller même si le paquet est déjà présent
        #[arg(long)]
        force: bool,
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

fn main() {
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
                        println!("{:?}", tok.kind);
                    }
                }
                Err(e) => {
                    eprint!("❌ ");
                    agni::diag::print(&e);
                    exit(1);
                }
            }
        }
        Commands::Fetch { file, force } => match agni::fetch::fetch_imports(&file, force) {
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
                    eprintln!("formatage différent : {:?}", file);
                    exit(1);
                }
            } else if fs::write(&file, &formatted).is_err() {
                eprintln!("❌ Impossible d'écrire {:?}", file);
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
                Compiler::run_jit(&file, &args)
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
