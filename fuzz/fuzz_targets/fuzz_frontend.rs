#![no_main]

#[path = "support.rs"]
mod support;

use libfuzzer_sys::fuzz_target;

// Frontend complet jusqu'à l'IR LLVM, via le même point d'entrée que
// le driver (`compile_to_ir` : lex → parse → résolution des imports →
// monomorphisation → typage avec bornes prouvées → codegen). Passer
// l'AST non monomorphisé au codegen (ancien harnais) fuzzait un chemin
// que le compilateur réel n'emprunte jamais. Le codegen contient des
// `unreachable!` qui supposent un programme bien typé : un programme
// accepté par le typechecker ne doit jamais y tomber, en mode release
// comme en mode debug.
fuzz_target!(|data: &[u8]| {
    // Chaque itération est une compilation : ne pas garder les sources des précédentes.
    agni::diag::reset();
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };
    let base_dir = support::empty_dir().clone();
    let _ = agni::compile_to_ir(source, "fuzz.ag", Some(base_dir.clone()), false);
    let _ = agni::compile_to_ir(source, "fuzz.ag", Some(base_dir), true);
});
