#!/bin/sh
# Équivalence lexer Rust (`agnic lex`) vs lexer Agni (`selfhost/lexer.ag`)
# sur tout le corpus .ag du dépôt : examples/, std/, lsp/,
# tests/programs/, tests/selfhost/.
#
# Les fichiers que le lexer Rust rejette (erreur lexicale, ex.
# tests/programs/fail/stray_underscore.ag) sont comptés à part et
# affichés : le flux de tokens n'y est pas comparable (le Rust ne rend
# aucun jeton, le lexer auto-hébergé n'a pas de chemin d'erreur).
# Tout autre écart fait échouer le script (code 1).
set -eu
cd "$(dirname "$0")/.."
cargo build -q
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

failures=""
lex_errors=""
count=0
for f in $(find examples std lsp tests/programs tests/selfhost -name '*.ag' | sort); do
    count=$((count + 1))
    if ! ./target/debug/agnic lex "$f" > "$WORK/rust.txt" 2> "$WORK/rust.err"; then
        lex_errors="$lex_errors $f"
        continue
    fi
    ./target/debug/agnic run selfhost/lexer.ag -- "$f" > "$WORK/agni.txt" 2> "$WORK/agni.err" \
        || { failures="$failures $f(erreur-selfhost)"; continue; }
    if ! diff -q "$WORK/rust.txt" "$WORK/agni.txt" > /dev/null; then
        failures="$failures $f"
    fi
done

echo "fichiers balayés : $count"
echo "erreurs lexicales Rust (hors comparaison) :$lex_errors"
if [ -n "$failures" ]; then
    echo "DIVERGENCES :$failures" >&2
    exit 1
fi
echo "lexer selfhost : équivalence OK sur les fichiers lexables"
