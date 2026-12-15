//! Agni (अग्नि) : compilateur du langage Agni, écrit en Rust et générant du
//! LLVM IR (assemblé par `llc`, puis lié par `gcc` avec le runtime C).
//!
//! La crate expose les passes du compilateur — [`lexer`], [`parser`],
//! [`typechecker`], [`codegen`], les règles de typage ([`ty`]) et le pilote
//! [`compiler`] — pour les outils
//! qui ne veulent que le compilateur : fuzzing, serveur LSP, mesures du
//! frontend. Le binaire `agnic` (`src/main.rs`) est une mince interface en
//! ligne de commande au-dessus.
//!
//! Deux points d'entrée suffisent la plupart du temps :
//!
//! - [`frontend_str`] : lexage, parse et typage d'un source déjà lu ;
//! - [`compile_to_ir`] : le module LLVM IR complet, entièrement en mémoire.
//!
//! Entre le parseur et le typeur, [`resolve`] développe les alias de types et
//! qualifie les noms selon leur espace de noms : le typeur et le codegen ne
//! re-résolvent rien.

pub mod ast;
pub mod ast_dump;
pub mod codegen;
pub mod compiler;
pub mod const_eval;
pub mod diag;
pub mod fetch;
pub mod format;
pub mod lexer;
pub mod lsp;
pub mod monomorph;
pub mod parser;
pub mod resolve;
pub mod token;
pub mod ty;
pub mod typechecker;
pub mod unicode_nfc;

pub use compiler::{compile_to_ir, frontend_str, frontend_str_with_symbols};
