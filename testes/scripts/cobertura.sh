#!/bin/sh
# Roda os testes unitários do motor e do mixer e mede quanto do código eles
# percorrem. Reprova se o total ou algum arquivo ficar abaixo do mínimo.
# Uso: ./dev cobertura (tabela e linhas que faltam) ou ./dev teste (só o total).
set -eu
. testes/scripts/fases.sh
MINIMO=90
saida=$(mktemp)

# Os contadores da medição atrasam muito o desenho. Estas duas opções tiram os
# contadores de dentro dos laços e separam os testes, para não brigarem por eles.
export RUSTFLAGS="-C llvm-args=-do-counter-promotion=true"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="sh $PWD/testes/scripts/um_por_processo.sh"
cargo llvm-cov test --offline --locked --workspace \
  --bins --test unidade --test comando --no-fail-fast \
  --ignore-filename-regex testes/ --show-missing-lines \
  --fail-under-lines "$MINIMO" --fail-under-file-lines "$MINIMO" >"$saida" 2>&1 \
  || { cat "$saida"; explicar "$saida"; echo "reprovado: teste com erro ou arquivo abaixo de $MINIMO% das linhas"; exit 1; }

if [ "${1:-}" = tabela ]; then
  awk '/^[^ ]+\.rs .*%/ {printf "%-32s %7s\n", $1, $10}' "$saida"
  sed -n '/^Uncovered Lines/,$p' "$saida" | sed '1s/.*/Linhas sem teste:/; s|/projeto/||'
fi
sed -n 's/.*Finished .* in \(.*\)$/compilado para medir em \1/p' "$saida"
grep "testes passaram" "$saida"
awk '/^TOTAL/ {print "motor e mixer: " $10 " das linhas"}' "$saida"
rm -f "$saida"
