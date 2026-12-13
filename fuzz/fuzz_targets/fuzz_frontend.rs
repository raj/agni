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
//
// Le corps est exécuté sur un thread à grande pile (512 Mio, identique au
// pilote `agnic` dans `src/main.rs`) afin qu'un débordement de pile dans le
// harnais reflète le comportement réel du pilote.
fuzz_target!(|data: &[u8]| {
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };
    let source = source.to_owned();
    let base_dir = support::empty_dir().clone();
    support::run_with_large_stack(move || {
        let _ = agni::compile_to_ir(&source, "fuzz.ag", Some(base_dir.clone()), false);
        let _ = agni::compile_to_ir(&source, "fuzz.ag", Some(base_dir), true);
    });
});
