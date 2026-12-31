#!/bin/sh
# Prova do partes.sh: cada tipo de arquivo leva às partes certas, e o desconhecido, a tudo.
set -eu
cd "$(dirname "$0")"
espera() {
  veio=$(printf '%s\n' "$1" | tr ' ' '\n' | sh partes.sh | tr '\n' ' ' | sed 's/ $//')
  [ "$veio" = "$2" ] || { echo "partes de \"$1\": esperava \"$2\", veio \"$veio\""; exit 1; }
}
espera "PLANO.md MAPA.md" ""
espera motor/src/area/cor.rs tudo
espera motor/padroes/regras.json tudo
espera Cargo.lock tudo
espera arquivo_novo_sem_dono tudo
espera testes/scripts/tudo.sh tudo
espera cli/src/main.rs "casos entregas unitários"
espera testes/motor/area/cor.rs unitários
espera testes/motor/operacoes/blender.json unitários
espera motor/tests/solidos_reais.rs sólidos
espera motor/tests/figura/mod.rs "edição medidas sólidos áreas"
espera motor/tests/prova_nova.rs medidas
espera plugins/inflar/inflar.py "plug-ins unitários"
espera fatiador/fatiar.py "entregas fatiador"
espera deny.toml licenças
espera "deny.toml testes/cli/comando.rs PLANO.md" "licenças unitários"
espera "testes/cli/comando.rs dev" "tudo unitários"
echo "as partes estão certas"
