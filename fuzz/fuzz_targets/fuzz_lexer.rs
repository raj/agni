#![no_main]

#[path = "support.rs"]
mod support;

use libfuzzer_sys::fuzz_target;

// Le lexer ne doit paniquer sur aucune entrée. Les sources Agni sont lues avec
// `fs::read_to_string`, qui refuse l'UTF-8 invalide avant lui : ces entrées
// sont donc écartées ici aussi. Exécuté sur le même thread à pile de 512 Mio
// que le pilote `agnic` (`support::run_with_large_stack`).
fuzz_target!(|data: &[u8]| {
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };
    let source = source.to_owned();
    support::run_with_large_stack(move || {
        let _ = agni::lexer::Lexer::new(&source).tokenize();
    });
});
