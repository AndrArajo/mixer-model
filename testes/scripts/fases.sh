# Quanto levou cada parte do `./dev teste`. Quem usa: `. testes/scripts/fases.sh`, com TEMPOS na
# pasta em que os números ficam: `fases` para as partes e `testes` para cada teste.

fase() {
  fase_nome=$1; shift
  echo "== $fase_nome"
  fase_inicio=$(date +%s)
  "$@"
  echo "$(($(date +%s) - fase_inicio)) $fase_nome" >>"$TEMPOS/fases"
}

# Se esta parte foi pedida. Sem PARTES, todas foram. Os nomes estão em partes.sh.
quer() {
  [ -n "${PARTES:-}" ] || return 0
  case " $PARTES " in *" $1 "*) return 0 ;; esac
  echo "$1" >>"$TEMPOS/fora"
  return 1
}

resumo() {
  echo "== tempo de cada parte"
  awk '{s = $1; $1 = ""; printf "%5d s %s\n", s, $0}' "$TEMPOS/fases"
  [ -s "$TEMPOS/testes" ] || return 0
  echo "== os cinco testes mais lentos"
  # Sem `head`: ele fecharia o cano antes da hora, e o ./dev acusaria erro.
  sort -rn "$TEMPOS/testes" | awk 'NR <= 5 {printf "%7.1f s  %s\n", $1 / 1000, $2}'
}

# Lê a saída de testes ($1) e diz, para cada um que falhou, onde olhar e como repetir só ele.
explicar() {
  sed -n "s/^thread '\([^']*\)'.* panicked at \(.*\):[0-9]*:\$/\1 \2/p" "$1" | sort -u >"$1.falhas"
  [ -s "$1.falhas" ] || { rm -f "$1.falhas"; return 0; }
  echo "== o que falhou e o que fazer"
  while read -r teste onde; do
    onde=$(echo "$onde" | sed 's|^.*\.\./||')
    echo "- $teste"
    echo "    olhar: $onde"
    sed -n '1s|^//! |    esse arquivo cuida de: |p' "${onde%:*}" 2>/dev/null || true
    case "$onde" in
      motor/tests/*) echo "    repetir: ./dev teste (é prova com figura real; não entra no rapido)" ;;
      *) echo "    repetir só ele: ./dev rapido ${teste##*::}" ;;
    esac
  done <"$1.falhas"
  rm -f "$1.falhas"
  echo "  o que cada tipo de falha quer dizer: testes/LEIA.md"
}
