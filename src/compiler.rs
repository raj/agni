use crate::codegen::CodeGen;
use crate::lexer::Lexer;
use crate::parser::Parser;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const RUNTIME_C: &str = include_str!("../runtime/runtime.c");

pub struct CompilerOptions {
    pub input_file: PathBuf,
    pub output_file: Option<PathBuf>,
    pub emit_llvm: bool,
    pub opt_level: String,
    /// Active les vérifications arithmétiques à l'exécution (débordement i64,
    /// division par zéro). Également impliqué par `-O 0`.
    pub debug_checks: bool,
}

pub struct Compiler;

impl Compiler {
    pub fn compile(options: CompilerOptions) -> Result<PathBuf, String> {
        let source = fs::read_to_string(&options.input_file)
            .map_err(|e| format!("Impossible de lire le fichier {:?}: {}", options.input_file, e))?;

        // 1. Analyse lexicale
        let mut lexer = Lexer::new(&source);
        let tokens = lexer.tokenize()?;

        // 2. Analyse syntaxique
        let parent_dir = options
            .input_file
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        let mut parser = Parser::with_base_dir(tokens, parent_dir);
        let ast = parser.parse_program()?;

        // 3. Vérification sémantique & typage statique
        let typechecker = crate::typechecker::TypeChecker::new();
        typechecker.check(&ast)?;

        // 4. Génération du code LLVM IR
        // Mode debug : les contrôles d'overflow arithmétique sont émis si
        // --debug est passé, ou implicitement quand aucune optimisation n'est
        // demandée (-O 0) — un build non optimisé est un build de debug.
        let opt_flag = match options.opt_level.trim_start_matches('-').to_lowercase().as_str() {
            "0" | "o0" => "-O0",
            "1" | "o1" => "-O1",
            "2" | "o2" => "-O2",
            "3" | "o3" => "-O3",
            "s" | "os" | "z" | "oz" => "-Os",
            _ => "-O2",
        };
        let debug_checks = options.debug_checks || opt_flag == "-O0";

        let codegen = CodeGen::new(debug_checks);
        let llvm_ir = codegen.generate(&ast)?;

        // Détermination du nom de sortie
        let stem = options
            .input_file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        let output_bin = options
            .output_file
            .unwrap_or_else(|| PathBuf::from(stem));

        // Écriture du fichier .ll temporaire ou persistant
        let ll_path = output_bin.with_extension("ll");
        fs::write(&ll_path, &llvm_ir)
            .map_err(|e| format!("Impossible d'écrire le fichier LLVM IR {:?}: {}", ll_path, e))?;

        // 4. Compilation LLVM IR -> Fichier Objet (.o)
        let llc_bin = find_llc()?;
        let obj_path = output_bin.with_extension("o");

        let llc_status = Command::new(&llc_bin)
            .arg(opt_flag)
            .arg("-relocation-model=pic")
            .arg("-filetype=obj")
            .arg(&ll_path)
            .arg("-o")
            .arg(&obj_path)
            .status()
            .map_err(|e| format!("Erreur lors de l'appel à llc ({:?}): {}", llc_bin, e))?;

        if !llc_status.success() {
            return Err("Échec de la compilation avec llc".to_string());
        }

        // 5. Édition de liens native avec GCC (libc / runtime Goose Data Stack)
        let temp_runtime_c = std::env::temp_dir().join(format!(
            "agni_runtime_{}_{}.c",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::write(&temp_runtime_c, RUNTIME_C)
            .map_err(|e| format!("Impossible d'écrire le runtime C temporaire : {}", e))?;

        let gcc_status = Command::new("gcc")
            .arg(&obj_path)
            .arg("-x")
            .arg("c")
            .arg(&temp_runtime_c)
            .arg(opt_flag)
            .arg("-lm")
            .arg("-pthread")
            .arg("-o")
            .arg(&output_bin)
            .status()
            .map_err(|e| format!("Erreur lors de l'appel à gcc: {}", e))?;

        let _ = fs::remove_file(&temp_runtime_c);

        if !gcc_status.success() {
            return Err("Échec de l'édition de liens avec gcc".to_string());
        }

        // Nettoyage des fichiers intermédiaires (sauf si --emit-llvm)
        let _ = fs::remove_file(&obj_path);
        if !options.emit_llvm {
            let _ = fs::remove_file(&ll_path);
        }

        Ok(output_bin)
    }

    pub fn check(input_file: &Path) -> Result<(), String> {
        let source = fs::read_to_string(input_file)
            .map_err(|e| format!("Impossible de lire le fichier {:?}: {}", input_file, e))?;

        let mut lexer = Lexer::new(&source);
        let tokens = lexer.tokenize()?;

        let parent_dir = input_file
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        let mut parser = Parser::with_base_dir(tokens, parent_dir);
        let ast = parser.parse_program()?;

        let typechecker = crate::typechecker::TypeChecker::new();
        typechecker.check(&ast)?;

        Ok(())
    }

    pub fn run(input_file: &Path, debug_checks: bool) -> Result<i32, String> {
        let temp_bin = std::env::temp_dir().join(format!(
            "agni_run_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));

        let compiled_bin = Self::compile(CompilerOptions {
            input_file: input_file.to_path_buf(),
            output_file: Some(temp_bin.clone()),
            emit_llvm: false,
            opt_level: "2".to_string(),
            debug_checks,
        })?;

        let status = Command::new(&compiled_bin)
            .status()
            .map_err(|e| format!("Erreur lors de l'exécution du binaire : {}", e))?;

        let _ = fs::remove_file(&compiled_bin);

        Ok(status.code().unwrap_or(0))
    }
}

fn find_llc() -> Result<PathBuf, String> {
    // 1. Chercher d'abord dans sysroot de rustc (qui embarque LLVM tools)
    if let Ok(output) = Command::new("rustc").arg("--print").arg("sysroot").output() {
        if output.status.success() {
            let sysroot = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let rust_llc = Path::new(&sysroot)
                .join("lib/rustlib/x86_64-unknown-linux-gnu/bin/llc");
            if rust_llc.exists() {
                return Ok(rust_llc);
            }
        }
    }

    // 2. Chercher dans le PATH
    if let Ok(output) = Command::new("which").arg("llc").output() {
        if output.status.success() {
            let p = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !p.is_empty() {
                return Ok(PathBuf::from(p));
            }
        }
    }

    Err("Impossible de trouver le binaire 'llc'. Installez les outils LLVM (rustup component add llvm-tools ou apt install llvm)".to_string())
}
