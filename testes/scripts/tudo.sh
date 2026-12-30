#!/bin/sh
# O `./dev teste` por dentro do contêiner do motor. TEMPOS é a pasta dos tempos.
# Uso: tudo.sh leve (o que roda ao lado da parte em Python) ou tudo.sh pesado (os testes).
set -eu
. testes/scripts/fases.sh

# As provas com as figuras reais são compiladas uma vez só: ver o perfil `prova` no Cargo.toml.
real() {
  saida=$(mktemp)
  if cargo test -q --profile prova -p motor --locked --offline "$@" >"$saida" 2>&1; then
    cat "$saida"; rm -f "$saida"
  else
    cat "$saida"; explicar "$saida"; rm -f "$saida"; return 1
  fi
}

# Um teste por processo, dois de cada vez, com todos os núcleos em cada um. São figuras
# grandes: quem não cabe com outro em 4 GB, ou mede tempo, roda sozinho no fim.
separados() {
  JUNTOS=2 RAYON_NUM_THREADS=3 SOZINHOS="
    a_booleana_e_rapida_e_nao_estraga_nada eudes47_com_outros_triangulos
    o_tamanho_muda_pela_propria_area tudo_em_palavras_e_a_figura_inteira" \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="sh $PWD/testes/scripts/um_por_processo.sh" real "$@"
}

case "$1" in
  leve)
    fase "formatação" cargo fmt --all --check
    fase "avisos" cargo clippy -q --workspace --all-targets --locked --offline -- -D warnings
    fase "licenças" cargo deny --offline --locked check licenses bans sources ;;
  pesado)
    fase "unitários, com a cobertura" sh testes/scripts/cobertura.sh
    # Arquivo novo em motor/tests entra sozinho nas leves.
    leves=
    for t in motor/tests/*.rs; do
      t=$(basename "$t" .rs)
      case "$t" in lista_de_areas|edicao_real|solidos_reais) ;; *) leves="$leves --test $t" ;; esac
    done
    fase "compilar as provas reais" real --no-run $leves \
      --test lista_de_areas --test edicao_real --test solidos_reais
    # Os três testes de áreas dividem a mesma figura já preparada: vão no mesmo processo.
    fase "reais: áreas" real --test lista_de_areas
    fase "reais: medidas, casos e fio" separados $leves
    fase "reais: edição" separados --test edicao_real
    fase "reais: sólidos" separados --test solidos_reais
    [ ! -d casos/versoes ] || fase "entregas para o fatiador" sh testes/scripts/entregas.sh "$TEMPOS/entregas"
    fase "casos" cargo run -q --profile prova --locked --offline --bin mixer -- casos ;;
esac
