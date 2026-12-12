#!/usr/bin/env bash
# Benchmarks comparatifs Agni / C / Rust sur les kernels partagés
# loop_arith et array_index (voir benches/comparative/RESULTS.md).
#
#   benches/compare.sh [--runs N] [--out fichier.md]
#
# Compile chaque kernel en Agni (-O2), C (gcc -O2) et Rust
# (-C opt-level=2), vérifie la même ligne de contrôle (.expected
# de benches/programs/), puis mesure le temps plancher de N
# lancements après échauffement et la mémoire pic (GNU time).
# Goose (le langage) n'est pas mesuré : absent de cette machine.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
RUNS=5
OUT=""

while [ $# -gt 0 ]; do
  case "$1" in
    --runs) [ $# -ge 2 ] || exit 2; RUNS="$2"; shift 2 ;;
    --out) [ $# -ge 2 ] || exit 2; OUT="$2"; shift 2 ;;
    -h|--help) echo "usage : benches/compare.sh [--runs N] [--out fichier.md]"; exit 0 ;;
    *) echo "usage : benches/compare.sh [--runs N] [--out fichier.md]" >&2; exit 2 ;;
  esac
done

if [ -n "${AGNIC:-}" ] && [ -x "$AGNIC" ]; then
  :
elif [ -x "$ROOT/target/release/agnic" ]; then
  AGNIC="$ROOT/target/release/agnic"
elif [ -x "$ROOT/target/debug/agnic" ]; then
  AGNIC="$ROOT/target/debug/agnic"
  echo "note : agnic debug utilisé (cargo build --release pour la mesure canonique)" >&2
else
  echo "agnic introuvable (cargo build --release ?)" >&2; exit 1
fi
command -v gcc >/dev/null || { echo "gcc introuvable" >&2; exit 1; }
command -v rustc >/dev/null || { echo "rustc introuvable" >&2; exit 1; }

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
now_ns() { date +%s%N; }
elapsed_ms() { awk -v s="$1" -v e="$2" 'BEGIN { printf "%.2f", (e - s) / 1000000 }'; }
min_of() { printf '%s\n' "$@" | sort -n | head -1; }

measure() { # $1 = binaire -> "min_ms rss_kb"
  local bin="$1"
  "$bin" > /dev/null # échauffement
  local times=()
  for _ in $(seq "$RUNS"); do
    local s e
    s=$(now_ns); "$bin" > /dev/null; e=$(now_ns)
    times+=("$(elapsed_ms "$s" "$e")")
  done
  local rss="-"
  if [ -x /usr/bin/time ]; then
    /usr/bin/time -f %M -o "$WORK/rss.txt" "$bin" > /dev/null 2>&1 || true
    rss="$(tr -d ' ' < "$WORK/rss.txt" 2>/dev/null || echo -)"
  fi
  printf '%s %s' "$(min_of "${times[@]}")" "$rss"
}

declare -A AGNI_T=() C_T=() RUST_T=() AGNI_R=() C_R=() RUST_R=()
for kernel in loop_arith array_index; do
  expected="$(cat "benches/programs/$kernel.expected")"
  "$AGNIC" compile "benches/programs/$kernel.ag" -O2 -o "$WORK/$kernel.agni" >/dev/null 2>&1
  gcc -O2 -o "$WORK/$kernel.cbin" "benches/comparative/$kernel.c"
  rustc -C opt-level=2 -o "$WORK/$kernel.rbin" "benches/comparative/$kernel.rs" 2>/dev/null
  for lang in agni c rust; do
    case "$lang" in
      agni) bin="$WORK/$kernel.agni" ;;
      c) bin="$WORK/$kernel.cbin" ;;
      rust) bin="$WORK/$kernel.rbin" ;;
    esac
    got="$("$bin")"
    [ "$got" = "$expected" ] || { echo "$kernel/$lang : contrôle inattendu : $got (attendu $expected)" >&2; exit 1; }
  done
  read -r t r <<< "$(measure "$WORK/$kernel.agni")"; AGNI_T[$kernel]=$t; AGNI_R[$kernel]=$r
  read -r t r <<< "$(measure "$WORK/$kernel.cbin")"; C_T[$kernel]=$t; C_R[$kernel]=$r
  read -r t r <<< "$(measure "$WORK/$kernel.rbin")"; RUST_T[$kernel]=$t; RUST_R[$kernel]=$r
done

{
  echo "# Benchmarks comparatifs Agni / C / Rust"
  echo
  echo "- date : $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "- machine : $(uname -srm), $(nproc) cœurs$(grep -m1 'model name' /proc/cpuinfo | sed 's/.*: //;s/^/, /')"
  echo "- commit : $(git rev-parse --short HEAD 2>/dev/null || echo '?')"
  echo "- versions : agnic $($AGNIC --version | head -1), gcc $(gcc -dumpfullversion), rustc $(rustc --version | cut -d' ' -f2)"
  echo "- protocole : comme benches/run.sh (échauffement, plancher de $RUNS lancements, -O2), ligne de contrôle .expected vérifiée pour les trois langages"
  echo "- Goose (le langage) : absent de cette machine (le binaire goose présent est l'outil de migrations SQL) — non mesuré"
  echo
  echo "| Kernel | Agni (ms) | C (ms) | Rust (ms) | Agni/C | Agni/Rust | RSS Agni/C/Rust (Ko) |"
  echo "| :--- | ---: | ---: | ---: | ---: | ---: | :--- |"
  for kernel in loop_arith array_index; do
    ratio_c="$(awk -v a="${AGNI_T[$kernel]}" -v c="${C_T[$kernel]}" 'BEGIN { printf "%.2f", a / c }')"
    ratio_r="$(awk -v a="${AGNI_T[$kernel]}" -v r="${RUST_T[$kernel]}" 'BEGIN { printf "%.2f", a / r }')"
    echo "| $kernel | ${AGNI_T[$kernel]} | ${C_T[$kernel]} | ${RUST_T[$kernel]} | $ratio_c | $ratio_r | ${AGNI_R[$kernel]} / ${C_R[$kernel]} / ${RUST_R[$kernel]} |"
  done
  echo
  echo "Temps plancher en millisecondes ; ratios > 1 : Agni plus lent que la référence."
  echo
  echo "Protocole : mêmes algorithmes et mêmes nombres d'itérations dans les"
  echo "trois langages (ligne de contrôle vérifiée). Différences de modèle à"
  echo "garder en tête en lisant les ratios : Agni vérifie les bornes à chaque"
  echo "accès tableau et construit ses tableaux par ajouts successifs"
  echo "(croissance), là où le C alloue une fois et le Rust itère sur une"
  echo "tranche. Aucune conclusion n'est tirée ici : interpréter les ratios" 
  echo "au vu de ces écarts de modèle."
} | tee "${OUT:-/dev/null}"
