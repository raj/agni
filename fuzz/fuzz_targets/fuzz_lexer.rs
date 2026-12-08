#![no_main]

use libfuzzer_sys::fuzz_target;

// Le lexer ne doit paniquer sur aucune entrée. Les sources Agni sont lues avec
// `fs::read_to_string`, qui refuse l'UTF-8 invalide avant lui : ces entrées
// sont donc écartées ici aussi.
fuzz_target!(|data: &[u8]| {
    // Chaque itération est une compilation : ne pas garder les sources des précédentes.
    agni::diag::reset();
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };
    let _ = agni::lexer::Lexer::new(source).tokenize();
});
