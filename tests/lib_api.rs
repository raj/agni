//! Tests de l'API publique de la crate `agni` : les outils (fuzzing, LSP)
//! pilotent le compilateur sans passer par le binaire `agnic`.

use agni::{compile_to_ir, frontend_str};

const HELLO: &str = r#"
    karyam mukhyam() -> purnanka {
        mana phalam: purnanka = 6 * 7 ;
        mudraya("%ld\n", phalam) ;
        pratigaccha 0 ;
    }
"#;

#[test]
fn compile_to_ir_produces_a_complete_module_in_memory() {
    let ir = compile_to_ir(HELLO, "<test>", None, false).expect("source valide");
    assert!(
        ir.contains("; ModuleID = 'agni'"),
        "en-tête de module absent :\n{ir}"
    );
    // `मुख्यम्` (mukhyam) est le point d'entrée : abaissé en `main` C (i32).
    assert!(
        ir.contains("define i32 @main(i32 %argc, i8** %argv)"),
        "fonction main absente :\n{ir}"
    );
    assert!(
        ir.contains("@printf"),
        "déclarations du runtime absentes :\n{ir}"
    );
    assert!(
        !ir.contains("with.overflow"),
        "pas de contrôle en mode release :\n{ir}"
    );
}

#[test]
fn compile_to_ir_honours_debug_checks() {
    let ir = compile_to_ir(HELLO, "<test>", None, true).expect("source valide");
    assert!(
        ir.contains("with.overflow"),
        "contrôles de débordement attendus en mode debug :\n{ir}"
    );
}

#[test]
fn frontend_reports_each_pass_in_order() {
    // Erreur lexicale : le parseur n'est jamais atteint.
    let err = frontend_str("karyam f() { mana x = \"a\\q\" ; }", "<test>", None).unwrap_err();
    assert!(err.contains("échappement"), "{err}");

    // Erreur syntaxique.
    let err = frontend_str("karyam f() { mana x = (1 + ; }", "<test>", None).unwrap_err();
    assert!(err.contains("Expression attendue"), "{err}");

    // Erreur de typage (parse réussi).
    let err = frontend_str(
        "karyam mukhyam() -> purnanka { mana x: purnanka = y ; pratigaccha 0 ; }",
        "<test>",
        None,
    )
    .unwrap_err();
    assert!(err.contains("non déclarée"), "{err}");
}

#[test]
fn diagnostics_name_the_file_the_line_and_the_column() {
    let source = "karyam mukhyam() -> purnanka {\n    mana b: u8 = 1 ;\n    mana c = b + 300 ;\n    pratigaccha 0 ;\n}\n";
    let err = frontend_str(source, "démo.ag", None).unwrap_err();
    let text = agni::diag::render(&err);
    assert!(
        text.contains("démo.ag:3:14"),
        "fichier:ligne:colonne :\n{text}"
    );
    assert!(text.contains("^^^"), "extrait souligné :\n{text}");
    assert!(text.contains("Littéral 300 hors limites"), "{text}");
    // Sans position connue (erreur d'outil externe), le message reste seul.
    let bare = agni::diag::Diag::error("llc est introuvable");
    assert_eq!(
        agni::diag::render(&bare).trim_end(),
        "error: llc est introuvable"
    );
}

#[test]
fn binary_operator_mismatch_annotates_both_operands() {
    let source = concat!(
        "karyam mukhyam() -> purnanka {\n",
        "    mana g: u32 = 1 ;\n",
        "    mana i: i32 = 2 ;\n",
        "    mana c = g + i ;\n",
        "    pratigaccha 0 ;\n",
        "}",
    );
    let err = frontend_str(source, "op.ag", None).unwrap_err();
    let text = agni::diag::render(&err);
    assert!(text.contains("op.ag:4:14"), "{text}");
    assert!(text.contains("opérande gauche : 'u32"), "{text}");
    assert!(text.contains("opérande droit : 'i32"), "{text}");
}

#[test]
fn deep_nesting_is_rejected_by_a_diagnostic_from_an_ordinary_thread() {
    // Depuis un thread ordinaire (pile par défaut, 2 Mio), le frontend
    // travaille sur la pile du compilateur : un source trop profond rend un
    // diagnostic — avec son extrait, le registre des sources est transporté
    // vers le thread appelant — et non un débordement de pile.
    let deep = format!(
        "karyam mukhyam() -> purnanka {{ mana x = {}1{} ; pratigaccha x ; }}",
        "(".repeat(1100),
        ")".repeat(1100)
    );
    let err = frontend_str(&deep, "profond.ag", None).unwrap_err();
    assert!(err.contains("imbrication trop profonde"), "{err}");
    let text = agni::diag::render(&err);
    assert!(text.contains("profond.ag:1:"), "position perdue :\n{text}");
    assert!(text.contains("imbrication trop profonde"), "{text}");
    assert!(text.contains("┌─"), "extrait absent :\n{text}");
}

#[test]
fn deep_but_bounded_program_compiles_in_process() {
    // 500 niveaux de parenthèses et 500 opérations enchaînés, sous la limite
    // du parseur : acceptés, typés et compilés jusqu'à l'IR.
    let source = format!(
        "karyam mukhyam() -> purnanka {{ mana x = {}1{} ; mana y = {}1 ; pratigaccha x + y ; }}",
        "(".repeat(500),
        ")".repeat(500),
        "1 + ".repeat(500)
    );
    frontend_str(&source, "<test>", None).expect("source valide");
    let ir = compile_to_ir(&source, "<test>", None, false).expect("IR");
    assert!(ir.contains("define i32 @main"), "{ir}");
}

#[test]
fn compiler_stack_helper_marks_its_thread_and_propagates_panics() {
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let result = std::panic::catch_unwind(|| {
        agni::compiler::run_on_compiler_stack(|| {
            assert!(agni::compiler::on_compiler_stack());
            // Imbriqué : exécution directe, sans nouveau thread.
            assert_eq!(agni::compiler::run_on_compiler_stack(|| 42), 42);
            panic!("panique du worker");
        });
    });
    std::panic::set_hook(previous_hook);
    assert!(result.is_err(), "la panique du worker doit être relancée");
    // Le thread de test n'a pas été marqué par l'appel.
    assert!(!agni::compiler::on_compiler_stack());
    assert_eq!(agni::compiler::run_on_compiler_stack(|| "ok"), "ok");
}
