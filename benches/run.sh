#!/usr/bin/env bash
# Mesures de performance d'Agni contre Agni (voir benches/README.md).
#
#   benches/run.sh [--compare <fichier.md>] [--runs N]
#
# Compile chaque programme de benches/programs en -O2, vérifie sa ligne de
# contrôle (<nom>.expected), le mesure N fois (temps plancher et médiane) et
# relève sa mémoire résidente pic. Écrit benches/results/<sha>.md et
# l'affiche. Avec --compare, ajoute l'écart des temps planchers en pourcentage
# par rapport au fichier donné (en général benches/BASELINE.md).
#
# Besoins : bash, GNU time (/usr/bin/time), les outils habituels du noyau.
# La variable AGNIC désigne le compilateur (target/release/agnic par défaut).

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

AGNIC="${AGNIC:-$ROOT/target/release/agnic}"
RUNS=5
RUNS_FRONTEND=20
FRONTEND_SRC="examples/sarva_jatayah.ag"
COMPARE=""

usage() {
  echo "usage : benches/run.sh [--compare <fichier.md>] [--runs N]" >&2
}

while [ $# -gt 0 ]; do
  case "$1" in
    --compare) [ $# -ge 2 ] || { usage; exit 2; }; COMPARE="$2"; shift 2 ;;
    --runs)    [ $# -ge 2 ] || { usage; exit 2; }; RUNS="$2"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) usage; exit 2 ;;
  esac
done

[ -x "$AGNIC" ] || { echo "agnic introuvable : $AGNIC (cargo build --release ?)" >&2; exit 1; }
[ -x /usr/bin/time ] || { echo "/usr/bin/time (GNU time) est requis" >&2; exit 1; }
if [ -n "$COMPARE" ] && [ ! -f "$COMPARE" ]; then
  echo "fichier de comparaison introuvable : $COMPARE" >&2
  exit 1
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

now_ns() { date +%s%N; }

# now_ns ; ...commande... ; -> durée en ms avec deux décimales
elapsed_ms() { awk -v s="$1" -v e="$2" 'BEGIN { printf "%.2f", (e - s) / 1000000 }'; }

min_of() { printf '%s\n' "$@" | sort -n | head -1; }

median_of() {
  printf '%s\n' "$@" | sort -n | awk '{ a[NR] = $1 } END { printf "%.2f\n", a[int((NR + 1) / 2)] }'
}

# Tableau d'un rapport : lignes « nom min_ms ».
parse_table() {
  awk -F'|' '/^\| [a-z_]+ \|/ {
    name = $2; ref = $3; gsub(/ /, "", name); gsub(/ /, "", ref);
    if (ref ~ /^[0-9.]+$/) print name, ref
  }' "$1"
}

# ----- Mesures ---------------------------------------------------------------

declare -A CUR_MIN=() CUR_MED=() CUR_RSS=()
ROWS=()

for src in benches/programs/*.ag; do
  name="$(basename "$src" .ag)"
  bin="$WORK/$name"
  if ! "$AGNIC" compile -O2 "$src" -o "$bin" >"$WORK/$name.compile.log" 2>&1; then
    echo "benchmarks/run.sh : échec de compilation de $name" >&2
    cat "$WORK/$name.compile.log" >&2
    exit 1
  fi
  if ! got="$("$bin")"; then
    echo "benchmarks/run.sh : $name a échoué à l'exécution" >&2
    exit 1
  fi
  expected="$(cat "benches/programs/$name.expected")"
  if [ "$got" != "$expected" ]; then
    echo "benchmarks/run.sh : $name : ligne de contrôle inattendue" >&2
    echo "  attendue : $expected" >&2
    echo "  obtenue  : $got" >&2
    exit 1
  fi

  "$bin" > /dev/null # échauffement
  times=()
  for _ in $(seq "$RUNS"); do
    s=$(now_ns); "$bin" > /dev/null; e=$(now_ns)
    times+=("$(elapsed_ms "$s" "$e")")
  done
  /usr/bin/time -f %M -o "$WORK/$name.rss" "$bin" > /dev/null
  rss="$(tr -d ' ' < "$WORK/$name.rss")"

  CUR_MIN[$name]="$(min_of "${times[@]}")"
  CUR_MED[$name]="$(median_of "${times[@]}")"
  CUR_RSS[$name]="$rss"
  ROWS+=("| $name | ${CUR_MIN[$name]} | ${CUR_MED[$name]} | $rss |")
done

# Temps du frontend seul : `agnic check` n'appelle ni llc ni gcc.
front_times=()
for _ in $(seq "$RUNS_FRONTEND"); do
  s=$(now_ns); "$AGNIC" check "$FRONTEND_SRC" > /dev/null 2>&1; e=$(now_ns)
  front_times+=("$(elapsed_ms "$s" "$e")")
done

# ----- Rapport ----------------------------------------------------------------

llc_bin="$(command -v llc || ls "$(rustc --print sysroot)"/lib/rustlib/*/bin/llc 2>/dev/null | head -1 || true)"

REPORT="$WORK/report.md"
{
  if [ -z "$(git status --porcelain -- src runtime std)" ]; then
    state="sources propres"
  else
    state="sources modifiées, non commitées"
  fi
  echo "# Benchmarks Agni — commit $(git rev-parse --short HEAD) ($state)"
  echo
  echo "- date : $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "- machine : $(uname -srm), $(nproc) cœurs, $(grep -m1 'model name' /proc/cpuinfo | sed 's/.*: //')"
  echo "- $("$AGNIC" --version), $(rustc --version), gcc $(gcc -dumpfullversion)"
  if [ -n "$llc_bin" ]; then
    echo "- $("$llc_bin" --version | sed -n '1,4p' | sed 's/^ *//' | tr '\n' ' ')"
  fi
  echo "- compilation en -O2 ; $RUNS mesures par programme après un échauffement ;"
  echo "  la ligne de contrôle de chaque programme est vérifiée avant la mesure"
  echo
  echo "## Programmes"
  echo
  echo "| Programme | Min (ms) | Médiane (ms) | Mémoire pic (Ko) |"
  echo "| :--- | ---: | ---: | ---: |"
  printf '%s\n' "${ROWS[@]}"
  echo
  echo "## Frontend"
  echo
  echo "\`agnic check $FRONTEND_SRC\`, $RUNS_FRONTEND lancements : min $(min_of "${front_times[@]}") ms, médiane $(median_of "${front_times[@]}") ms."
  echo

  if [ -n "$COMPARE" ]; then
    echo "## Comparaison avec $COMPARE"
    echo
    echo "| Programme | Référence (ms) | Actuel (ms) | Écart |"
    echo "| :--- | ---: | ---: | ---: |"
    while read -r name ref; do
      if [ -n "${CUR_MIN[$name]:-}" ]; then
        delta="$(awk -v c="${CUR_MIN[$name]}" -v r="$ref" 'BEGIN { printf "%+.1f", (c - r) * 100 / r }')"
        echo "| $name | $ref | ${CUR_MIN[$name]} | $delta % |"
      else
        echo "| $name | $ref | absent | |"
      fi
    done < <(parse_table "$COMPARE")
    echo
    echo "Écart calculé sur les temps planchers ; il est bruité en dessous de ±5 %."
    echo
  fi
} > "$REPORT"

mkdir -p benches/results
OUT="benches/results/$(git rev-parse --short HEAD).md"
cp "$REPORT" "$OUT"
cat "$REPORT"
echo "Rapport écrit dans $OUT"
