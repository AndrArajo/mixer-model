#!/bin/sh
# O `./dev teste` por dentro do contêiner do motor. TEMPOS é a pasta dos tempos.
# Uso: tudo.sh leve (o que roda ao lado da parte em Python) ou tudo.sh pesado (os testes).
set -eu
. testes/scripts/fases.sh

# As provas com as figuras reais são compiladas uma vez só: ver o perfil `prova` no Cargo.toml.
# `--workspace`, e não `-p motor`: com `-p`, as bibliotecas ganham outras opções, e o motor seria
# compilado de novo para o `mixer` das entregas e dos casos.
real() {
  saida=$(mktemp)
  if cargo test -q --profile prova --workspace --locked --offline "$@" >"$saida" 2>&1; then
    cat "$saida"; rm -f "$saida"
  else
    cat "$saida"; explicar "$saida"; rm -f "$saida"; return 1
  fi
}

# Um teste por processo e um de cada vez, com todos os núcleos. São figuras de 2 milhões de
# triângulos: dois juntos passam de 3 GB. O tempo dos dois jeitos falta medir: 12B.1 do plano.
separados() {
  JUNTOS=1 RAYON_NUM_THREADS=3 \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="sh $PWD/testes/scripts/um_por_processo.sh" real "$@"
}

case "$1" in
  leve)
    fase "formatação" cargo fmt --all --check
    fase "avisos" cargo clippy -q --workspace --all-targets --locked --offline -- -D warnings
    if quer licenças; then
      fase "licenças" cargo deny --offline --locked check licenses bans sources
    fi ;;
  pesado)
    if quer unitários; then fase "unitários, com a cobertura" sh testes/scripts/cobertura.sh; fi
    # Arquivo novo em motor/tests entra sozinho nas leves.
    leves=
    for t in motor/tests/*.rs; do
      t=$(basename "$t" .rs)
      case "$t" in lista_de_areas|edicao_real|solidos_reais) ;; *) leves="$leves --test $t" ;; esac
    done
    alvos=
    if quer áreas; then areas=1 alvos="--test lista_de_areas"; fi
    if quer medidas; then medidas=1 alvos="$alvos $leves"; fi
    if quer edição; then edicao=1 alvos="$alvos --test edicao_real"; fi
    if quer sólidos; then solidos=1 alvos="$alvos --test solidos_reais"; fi
    [ -z "$alvos" ] || fase "compilar as provas reais" real --no-run $alvos
    # Os três testes de áreas dividem a mesma figura já preparada: vão no mesmo processo. Dois
    # por vez levam o mesmo tempo que os três juntos, com meio GB a menos.
    [ -z "${areas:-}" ] || fase "reais: áreas" real --test lista_de_areas -- --test-threads 2
    [ -z "${medidas:-}" ] || fase "reais: medidas, casos e fio" separados $leves
    [ -z "${edicao:-}" ] || fase "reais: edição" separados --test edicao_real
    [ -z "${solidos:-}" ] || fase "reais: sólidos" separados --test solidos_reais
    if [ -d casos/versoes ] && quer entregas; then
      fase "entregas para o fatiador" sh testes/scripts/entregas.sh "$TEMPOS/entregas"
    fi
    if quer casos; then
      fase "casos" cargo run -q --profile prova --locked --offline --bin mixer -- casos
    fi ;;
esac
