#![no_main]

#[path = "support.rs"]
mod support;

use libfuzzer_sys::fuzz_target;

// Lexer puis parser : toute entrée acceptée par le lexer est soit analysée,
// soit rejetée avec une erreur. Jamais un panic. Exécuté sur un thread à
// grande pile (512 Mio, identique au pilote `agnic` dans `src/main.rs`) afin
// que le comportement face à la récursion reflète celui du pilote.
fuzz_target!(|data: &[u8]| {
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };
    let source = source.to_owned();
    let base_dir = support::empty_dir().clone();
    support::run_with_large_stack(move || {
        let Ok(tokens) = agni::lexer::Lexer::new(&source).tokenize() else {
            return;
        };
        let _ = agni::parser::Parser::with_base_dir(tokens, base_dir).parse_program();
    });
});
