#!/bin/sh
# Équivalence lexer Rust (`agnic lex`) vs lexer Agni (`selfhost/lexer.ag`)
# sur le corpus tests/selfhost/lexer_input.ag (P3, amorçage selfhost).
set -eu
cd "$(dirname "$0")/.."
cargo build -q
./target/debug/agnic lex tests/selfhost/lexer_input.ag > /tmp/opencode/lex-rust.txt
./target/debug/agnic run selfhost/lexer.ag -- tests/selfhost/lexer_input.ag > /tmp/opencode/lex-agni.txt
diff -u /tmp/opencode/lex-rust.txt /tmp/opencode/lex-agni.txt
echo "lexer selfhost : équivalence OK"
