#!/bin/sh
# Équivalence parseur Rust (`agnic parse --resolve`) vs parseur Agni
# (`selfhost/parser/parser.ag --resolve`) sur tout le corpus .ag du dépôt :
# examples/, std/, lsp/, tests/programs/, tests/selfhost/.
# Les imports sont suivis et les noms résolus des deux côtés : le corpus
# entier est comparé (étape 8 du plan).
#
# Format comparé : `docs/PLAN_SELFHOST_PARSER.md` (S-expressions,
# chaînes préfixées par longueur, `nil`, spans optionnels).
# Catégories : équivalence (sorties identiques, code de sortie inclus —
# succès ou ligne `erreur l:c: message`) ; les rejets lexicaux Rust sans
# ligne canonique sont comptés à part (vérifiés par `agnic lex`). Toute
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
lex_errors=""
count=0
while IFS= read -r f; do
    [ -n "$f" ] || continue
    count=$((count + 1))
    "$AGNIC" parse --resolve "$f" > "$WORK/rust.txt" 2> "$WORK/rust.err"
    rc=$?
    # Rejets lexicaux Rust sans ligne canonique : hors comparaison,
    # comptés à part (confirmés par `agnic lex`). Tout autre échec Rust
    # sans sortie canonique est une divergence.
    if [ "$rc" -ne 0 ] && ! grep -q "^erreur " "$WORK/rust.txt"; then
        if ! "$AGNIC" lex "$f" > /dev/null 2>&1; then
            lex_errors="${lex_errors}
  $f"
        else
            failures="${failures}
  $f (erreur Rust non canonique)"
        fi
        continue
    fi
    "$PARSER_BIN" --resolve "$f" > "$WORK/agni.txt" 2> "$WORK/agni.err"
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
        "$AGNIC" parse --resolve --spans "$f" > "$WORK/rust-spans.txt" 2>/dev/null
        "$PARSER_BIN" --resolve --spans "$f" > "$WORK/agni-spans.txt" 2>/dev/null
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
if [ -n "$lex_errors" ]; then
    printf 'erreurs lexicales Rust (hors comparaison) :%s\n' "$lex_errors"
else
    echo "erreurs lexicales Rust (hors comparaison) : aucune"
fi
if [ -n "$failures" ]; then
    printf 'DIVERGENCES :%s\n' "$failures" >&2
    exit 1
fi
echo "parseur selfhost : équivalence OK sur le corpus entier (résolu)"
