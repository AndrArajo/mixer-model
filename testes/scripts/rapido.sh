#!/bin/sh
# O `./dev rapido` por dentro do contêiner: formatação, avisos e testes unitários, sem medir
# cobertura. Uso: rapido.sh [parte do nome de um teste]... Sem nome, roda todos; `nenhum`
# deixa os testes de fora.
set -eu
TEMPOS=$(mktemp -d)
trap 'rm -rf "$TEMPOS"' EXIT
. testes/scripts/fases.sh

unitarios() {
  cargo test --workspace --bins --test unidade --test comando --locked --offline \
    -- "$@" >"$TEMPOS/saida" 2>&1 || {
      grep -v '\.\.\. ok$' "$TEMPOS/saida"; explicar "$TEMPOS/saida"; return 1; }
  n=$(awk '/^test result: ok/ {n += $4} END {print n + 0}' "$TEMPOS/saida")
  [ "$n" -gt 0 ] || { echo "nenhum teste unitário com esse nome: $*"; return 1; }
  echo "$n testes passaram"
}

fase "formatação" cargo fmt --all --check
fase "avisos" cargo clippy -q --workspace --all-targets --locked --offline -- -D warnings
[ "${1:-}" = nenhum ] || fase "unitários" unitarios "$@"
resumo
