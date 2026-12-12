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

/// Le pilote s'exécute sur un thread à grande pile : le parser, le typeur et
/// le codegen descendent récursivement dans l'AST, et une expression plate de
/// quelques centaines de termes (`1 + 1 + …`) ou 2000 parenthèses dépassaient
/// la pile principale par défaut (abort, code 134) à toutes les étapes de la
/// chaîne. La pile virtuelle est réservée paresseusement par l'OS ; en cas
/// d'échec de création du thread, on retombe sur le thread courant.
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

fn main() {
    match std::thread::Builder::new()
        .name("agnic".to_string())
        .stack_size(512 * 1024 * 1024)
        .spawn(run_cli)
    {
        Ok(handle) => {
            if let Err(payload) = handle.join() {
                std::panic::resume_unwind(payload);
            }
        }
        Err(_) => run_cli(),
    }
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
                        println!("{}", format_token_kind(&tok.kind));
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
