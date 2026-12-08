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
    let ir = compile_to_ir(HELLO, None, false).expect("source valide");
    assert!(
        ir.contains("; ModuleID = 'agni'"),
        "en-tête de module absent :\n{ir}"
    );
    // `मुख्यम्` (mukhyam) est le point d'entrée : abaissé en `main` C (i32).
    assert!(
        ir.contains("define i32 @main()"),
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
    let ir = compile_to_ir(HELLO, None, true).expect("source valide");
    assert!(
        ir.contains("with.overflow"),
        "contrôles de débordement attendus en mode debug :\n{ir}"
    );
}

#[test]
fn frontend_reports_each_pass_in_order() {
    // Erreur lexicale : le parseur n'est jamais atteint.
    let err = frontend_str("karyam f() { mana x = \"a\\q\" ; }", None).unwrap_err();
    assert!(err.contains("échappement"), "{err}");

    // Erreur syntaxique.
    let err = frontend_str("karyam f() { mana x = (1 + ; }", None).unwrap_err();
    assert!(err.contains("Expression attendue"), "{err}");

    // Erreur de typage (parse réussi).
    let err = frontend_str(
        "karyam mukhyam() -> purnanka { mana x: purnanka = y ; pratigaccha 0 ; }",
        None,
    )
    .unwrap_err();
    assert!(err.contains("non déclarée"), "{err}");
}
