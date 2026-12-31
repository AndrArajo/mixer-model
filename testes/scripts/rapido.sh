#!/bin/sh
# O `./dev rapido` por dentro do contêiner: formatação, avisos e testes unitários, sem medir
# cobertura. Uso: rapido.sh [parte do nome de um teste]... Sem nome, roda todos; `nenhum`
# deixa os testes de fora.
set -eu
TEMPOS=$(mktemp -d)
trap 'rm -rf "$TEMPOS"' EXIT
. testes/scripts/fases.sh

# Se algum teste daqui ($1) pode ter um destes nomes. Cada parte do nome, entre os `::`, tem de
# estar num arquivo, `mod` ou `fn`; onde uma macro cria os testes, vale o arquivo inteiro.
pode_ter() {
  onde=$1; shift
  { find "$onde" -name '*.rs'; grep -rhE '(fn|mod) ' "$onde"
    grep -rl macro_rules "$onde" | xargs -r cat; } >"$TEMPOS/nomes"
  for n in "$@"; do
    falta=
    for parte in $(echo "$n" | sed 's/::/ /g'); do
      grep -qF -- "$parte" "$TEMPOS/nomes" || falta=1
    done
    [ -n "$falta" ] || return 0
  done
  return 1
}

unitarios() {
  # Só compila o executável que pode ter o que foi pedido.
  alvos=
  if [ $# -eq 0 ] || pode_ter testes/cli "$@"; then alvos=--bins; fi
  if [ $# -eq 0 ] || pode_ter testes/motor "$@"; then alvos="$alvos --test unidade"; fi
  if [ $# -eq 0 ] || pode_ter testes/cli/comando.rs "$@"; then alvos="$alvos --test comando"; fi
  [ -n "$alvos" ] || { echo "nenhum teste unitário com esse nome: $*"; return 1; }
  cargo test --profile rapido --workspace $alvos --locked --offline \
    -- "$@" >"$TEMPOS/saida" 2>&1 || {
      grep -v '\.\.\. ok$' "$TEMPOS/saida"; explicar "$TEMPOS/saida"; return 1; }
  n=$(awk '/^test result: ok/ {n += $4} END {print n + 0}' "$TEMPOS/saida")
  [ "$n" -gt 0 ] || { echo "nenhum teste unitário com esse nome: $*"; return 1; }
  echo "$n testes passaram"
}

fase "formatação" cargo fmt --all --check
# Os avisos e os testes compilam em pastas separadas: vão juntos, e cada um fala na sua vez.
# Os dois em segundo plano: dentro de um `||`, o `set -e` não vale e a falha passaria calada.
( fase "avisos" cargo clippy -q --workspace --all-targets --locked --offline -- -D warnings ) \
  >"$TEMPOS/avisos" 2>&1 & avisos=$!
( [ "${1:-}" = nenhum ] || fase "unitários" unitarios "$@" ) & testes=$!
certo=1
wait "$testes" || certo=
wait "$avisos" || certo=
cat "$TEMPOS/avisos"
[ -n "$certo" ] || { echo "== reprovado"; exit 1; }
resumo
