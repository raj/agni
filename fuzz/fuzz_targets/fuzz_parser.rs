#![no_main]

#[path = "support.rs"]
mod support;

use libfuzzer_sys::fuzz_target;

// Lexer puis parser : toute entrée acceptée par le lexer est soit analysée,
// soit rejetée avec une erreur. Jamais un panic.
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
    let _ = agni::parser::Parser::with_base_dir(tokens, base_dir).parse_program();
});
