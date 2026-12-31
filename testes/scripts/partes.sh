#!/bin/sh
# Que partes do `./dev teste` uma mudança pode afetar. Lê os arquivos mudados, um por linha, e
# escreve uma parte por linha, ou `tudo` quando não dá para garantir que o resto não muda.
# Quem usa é o `./dev teste mudou`. A prova dele é `teste_partes.sh`.
set -eu
while read -r a; do
  case "$a" in
    *.md | *.png | .gitignore | .claude/*) ;;
    deny.toml) echo licenças ;;
    # As provas reais só usam a biblioteca do motor: o comando não muda nada nelas.
    cli/src/*.rs) echo unitários entregas casos ;;
    motor/tests/figura/*) echo áreas medidas edição sólidos ;;
    motor/tests/lista_de_areas.* | motor/tests/nomes_de_areas.json) echo áreas ;;
    motor/tests/edicao_real.rs) echo edição ;;
    motor/tests/solidos_reais.rs) echo sólidos ;;
    motor/tests/*.rs) echo medidas ;;
    testes/conversor/* | conversor/*) echo conversor ;;
    testes/fatiador/* | fatiador/*) echo fatiador entregas ;;
    testes/plugins/*) echo plug-ins ;;
    plugins/*) echo plug-ins unitários ;;   # os testes do motor chamam os exemplos
    testes/scripts/*.py) ;;
    testes/scripts/rapido.sh) ;;            # não entra no ./dev teste
    testes/scripts/*) echo tudo ;;
    testes/*.rs | testes/*.json) echo unitários ;;
    *) echo tudo ;;
  esac
done | tr ' ' '\n' | LC_ALL=C sort -u
