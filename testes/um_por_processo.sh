#!/bin/sh
# Roda cada teste de um executável num processo próprio, de um núcleo só. Com a
# medição ligada, vários núcleos no mesmo processo brigam pelos contadores.
# O cargo chama assim: um_por_processo.sh EXECUTAVEL [opções]
set -eu
export EXECUTAVEL="$1" RAYON_NUM_THREADS=1
lista=$(mktemp)
"$EXECUTAVEL" --list --format terse | sed -n 's/: test$//p' >"$lista"
xargs -P "${CARGO_BUILD_JOBS:-3}" -I'{}' sh -c '
  i=$(date +%s%N); s=$("$EXECUTAVEL" --exact "$1" 2>&1) || { echo "$s"; exit 1; }
  [ -z "${TEMPOS:-}" ] || echo "tempo $(( ($(date +%s%N) - i) / 1000000 )) ms $1"
' - '{}' <"$lista"
echo "$(wc -l <"$lista") testes passaram"
rm -f "$lista"
