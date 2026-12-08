#![no_main]

#[path = "support.rs"]
mod support;

use libfuzzer_sys::fuzz_target;

// Frontend complet, jusqu'à l'IR LLVM. Le codegen contient des `unreachable!`
// qui supposent un programme bien typé : un programme accepté par le
// typechecker ne doit jamais y tomber, en mode release comme en mode debug.
fuzz_target!(|data: &[u8]| {
    // Chaque itération est une compilation : ne pas garder les sources des précédentes.
    agni::diag::reset();
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(tokens) = agni::lexer::Lexer::new(source).tokenize() else {
        return;
    };
    let base_dir = support::empty_dir().clone();
    let Ok(program) = agni::parser::Parser::with_base_dir(tokens, base_dir).parse_program()
    else {
        return;
    };
    if agni::typechecker::TypeChecker::new().check(&program).is_err() {
        return;
    }
    let _ = agni::codegen::CodeGen::new(false).generate(&program);
    let _ = agni::codegen::CodeGen::new(true).generate(&program);
});
