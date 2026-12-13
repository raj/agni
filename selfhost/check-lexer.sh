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
if [ -z "${AGNIC:-}" ]; then
    cargo build --locked -q
    AGNIC="./target/debug/agnic"
fi
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# Compiler une seule fois le lexer auto-hébergé dans le répertoire temporaire.
"$AGNIC" compile selfhost/lexer.ag -o "$WORK/lexer-selfhost" > /dev/null

# Lister sans expansion ni découpage sur les espaces (POSIX sh : fichier + read -r).
find examples std lsp tests/programs tests/selfhost -type f -name '*.ag' > "$WORK/files.raw"
LC_ALL=C sort "$WORK/files.raw" > "$WORK/files.txt"

failures=""
lex_errors=""
count=0
while IFS= read -r f; do
    [ -n "$f" ] || continue
    count=$((count + 1))
    if ! "$AGNIC" lex "$f" > "$WORK/rust.txt" 2> "$WORK/rust.err"; then
        lex_errors="${lex_errors}
  $f"
        continue
    fi
    if ! "$WORK/lexer-selfhost" "$f" > "$WORK/agni.txt" 2> "$WORK/agni.err"; then
        failures="${failures}
  $f (erreur-selfhost)"
        continue
    fi
    if ! diff -q "$WORK/rust.txt" "$WORK/agni.txt" > /dev/null; then
        failures="${failures}
  $f"
    fi
done < "$WORK/files.txt"

if [ "$count" -eq 0 ]; then
    echo "aucun fichier .ag trouvé" >&2
    exit 1
fi

echo "fichiers balayés : $count"
if [ -n "$lex_errors" ]; then
    printf 'erreurs lexicales Rust (hors comparaison) :%s\n' "$lex_errors"
else
    echo "erreurs lexicales Rust (hors comparaison) : aucune"
fi
if [ -n "$failures" ]; then
    printf 'DIVERGENCES :%s\n' "$failures" >&2
    exit 1
fi
echo "lexer selfhost : équivalence OK sur les fichiers lexables"
