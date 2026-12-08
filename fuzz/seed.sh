#!/usr/bin/env bash
# Remplit les corpus de fuzzing avec tous les programmes .ag du dépôt.
#   fuzz/seed.sh            # fuzz/corpus/<cible>/ (non versionné)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

for target in fuzz_lexer fuzz_parser fuzz_frontend; do
  dir="fuzz/corpus/$target"
  mkdir -p "$dir"
  while IFS= read -r f; do
    cp "$f" "$dir/$(printf '%s' "$f" | tr '/' '_')"
  done < <(find examples std tests/programs lsp benches/programs -name '*.ag' -type f | sort)
  echo "$target : $(find "$dir" -type f | wc -l) fichiers"
done
