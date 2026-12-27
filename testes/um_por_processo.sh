#!/bin/sh
# Roda cada teste de um executável num processo próprio, de um núcleo só: a memória volta
# toda no fim dele, e com a medição ligada vários núcleos brigariam pelos contadores.
# JUNTOS diz quantos ao mesmo tempo, e RAYON_NUM_THREADS, quantos núcleos cada um usa.
# SOZINHOS são os que rodam no fim, um de cada vez: os que medem tempo ou enchem a memória.
# TEMPOS é a pasta em que se anota, em `testes`, quantos ms levou cada um.
# O cargo chama assim: um_por_processo.sh EXECUTAVEL [opções]
set -eu
export EXECUTAVEL="$1" RAYON_NUM_THREADS="${RAYON_NUM_THREADS:-1}"
pasta=$(mktemp -d)
trap 'rm -rf "$pasta"' EXIT
listar() { "$EXECUTAVEL" --list --format terse "$@" | sed -n 's/: test$//p'; }
# Os marcados com `ignore` ficam de fora, como no `cargo test`.
listar --ignored >"$pasta/ignorados"
listar | grep -vxF -f "$pasta/ignorados" >"$pasta/todos" || true
[ -s "$pasta/todos" ] || { echo "nenhum teste em $EXECUTAVEL"; exit 1; }
echo "${SOZINHOS:-}" | tr ' ' '\n' | sed '/^$/d' >"$pasta/nomes"
grep -vxF -f "$pasta/nomes" "$pasta/todos" >"$pasta/juntos" || true
grep -xF -f "$pasta/nomes" "$pasta/todos" >"$pasta/sozinhos" || true

rodar() {
  xargs -P "$1" -I'{}' sh -c '
    i=$(date +%s%N); s=$("$EXECUTAVEL" --exact "$1" 2>&1) || { echo "$s"; exit 1; }
    [ -z "${TEMPOS:-}" ] || echo "$((($(date +%s%N) - i) / 1000000)) $1" >>"$TEMPOS/testes"
  ' - '{}' <"$2"
}
rodar "${JUNTOS:-${CARGO_BUILD_JOBS:-3}}" "$pasta/juntos"
rodar 1 "$pasta/sozinhos"
echo "$(wc -l <"$pasta/todos") testes passaram"
