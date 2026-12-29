# Quanto levou cada parte do `./dev teste`. Quem usa: `. testes/scripts/fases.sh`, com TEMPOS na
# pasta em que os números ficam: `fases` para as partes e `testes` para cada teste.

fase() {
  fase_nome=$1; shift
  echo "== $fase_nome"
  fase_inicio=$(date +%s)
  "$@"
  echo "$(($(date +%s) - fase_inicio)) $fase_nome" >>"$TEMPOS/fases"
}

resumo() {
  echo "== tempo de cada parte"
  awk '{s = $1; $1 = ""; printf "%5d s %s\n", s, $0}' "$TEMPOS/fases"
  [ -s "$TEMPOS/testes" ] || return 0
  echo "== os cinco testes mais lentos"
  # Sem `head`: ele fecharia o cano antes da hora, e o ./dev acusaria erro.
  sort -rn "$TEMPOS/testes" | awk 'NR <= 5 {printf "%7.1f s  %s\n", $1 / 1000, $2}'
}
