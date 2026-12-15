#!/bin/sh
# Équivalence parseur Rust (`agnic parse`) vs parseur Agni
# (`selfhost/parser/parser.ag`) sur tout le corpus .ag du dépôt :
# examples/, std/, lsp/, tests/programs/, tests/selfhost/.
#
# Format comparé : `docs/PLAN_SELFHOST_PARSER.md` (S-expressions,
# chaînes préfixées par longueur, `nil`, spans optionnels).
# Catégories : équivalence (sorties identiques, code de sortie inclus —
# succès ou ligne `erreur l:c: message`), imports non suivis (mode
# fichier seul) et erreurs lexicales Rust, comptés à part. Toute
# divergence fait échouer le script (code 1).
#
# Pas de `set -e` : les comparaisons testent des codes de sortie.
set -u
cd "$(dirname "$0")/.."
if [ -z "${AGNIC:-}" ]; then
    cargo build --locked -q || exit 1
    AGNIC="./target/debug/agnic"
fi
PARSER_BIN="${PARSER_BIN:-}"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# Compiler une seule fois le parseur auto-hébergé (sauf override de test).
if [ -z "$PARSER_BIN" ]; then
    "$AGNIC" compile selfhost/parser/parser.ag -o "$WORK/parser-selfhost" > /dev/null || exit 1
    PARSER_BIN="$WORK/parser-selfhost"
fi

find examples std lsp tests/programs tests/selfhost -type f -name '*.ag' > "$WORK/files.raw"
LC_ALL=C sort "$WORK/files.raw" > "$WORK/files.txt"

failures=""
imports=""
lex_errors=""
count=0
while IFS= read -r f; do
    [ -n "$f" ] || continue
    count=$((count + 1))
    "$AGNIC" parse "$f" > "$WORK/rust.txt" 2> "$WORK/rust.err"
    rc=$?
    # Imports non suivis (mode fichier seul) : hors comparaison.
    if grep -q "import non suivi en mode fichier seul" "$WORK/rust.txt"; then
        imports="${imports}
  $f"
        continue
    fi
    # Erreurs lexicales Rust (pas de ligne `erreur …` canonique propre au
    # parseur) : hors comparaison, comptées à part.
    if [ "$rc" -ne 0 ] && ! grep -q "^erreur " "$WORK/rust.txt"; then
        lex_errors="${lex_errors}
  $f"
        continue
    fi
    "$PARSER_BIN" "$f" > "$WORK/agni.txt" 2> "$WORK/agni.err"
    rc_agni=$?
    if [ "$rc" -eq 0 ] && [ "$rc_agni" -ne 0 ]; then
        failures="${failures}
  $f (erreur-selfhost inattendue)"
        continue
    fi
    if [ "$rc" -ne 0 ] && [ "$rc_agni" -eq 0 ]; then
        failures="${failures}
  $f (erreur-selfhost absente)"
        continue
    fi
    if ! diff -q "$WORK/rust.txt" "$WORK/agni.txt" > /dev/null; then
        failures="${failures}
  $f"
        continue
    fi
    if [ "$rc" -eq 0 ]; then
        "$AGNIC" parse --spans "$f" > "$WORK/rust-spans.txt" 2>/dev/null
        "$PARSER_BIN" --spans "$f" > "$WORK/agni-spans.txt" 2>/dev/null
        if ! diff -q "$WORK/rust-spans.txt" "$WORK/agni-spans.txt" > /dev/null; then
            failures="${failures}
  $f (spans)"
        fi
    fi
done < "$WORK/files.txt"

if [ "$count" -eq 0 ]; then
    echo "aucun fichier .ag trouvé" >&2
    exit 1
fi

echo "fichiers balayés : $count"
if [ -n "$imports" ]; then
    printf 'imports non suivis (mode fichier seul) :%s\n' "$imports"
else
    echo "imports non suivis (mode fichier seul) : aucun"
fi
if [ -n "$lex_errors" ]; then
    printf 'erreurs lexicales Rust (hors comparaison) :%s\n' "$lex_errors"
else
    echo "erreurs lexicales Rust (hors comparaison) : aucune"
fi
if [ -n "$failures" ]; then
    printf 'DIVERGENCES :%s\n' "$failures" >&2
    exit 1
fi
echo "parseur selfhost : équivalence OK sur les fichiers comparables"
