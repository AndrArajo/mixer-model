#!/bin/sh
# Exporta os dois modelos reais, como o `mixer` faz, para o fatiador conferir depois.
# Uso, no contêiner do motor: entregas.sh PASTA
set -eu
cargo build -q --profile prova --locked --offline --bin mixer
fim=$1; mkdir -p "$fim"
feito=$(mktemp -d); trap 'rm -rf "$feito"' EXIT
# Uma cópia: quem mexer no código no meio da prova não muda o que ela roda.
cp "$CARGO_TARGET_DIR/prova/mixer" "$feito/mixer"
mixer() { "$feito/mixer" "$@"; }

um() {
  mixer importar "casos/versoes/$1" "$feito/$1.mixer" >/dev/null
  mixer novo "$feito/$1.mixer" --nome "$feito/$1" >/dev/null
}
sai() {
  mixer exportar "$feito/$1" --formatos stl,3mf --separadas --forcar "prova do fatiador" >/dev/null
  mv "$feito/$1/saida"/*.stl "$feito/$1/saida"/*.3mf "$fim/"
  rm -rf "${feito:?}/$1" "$feito/$1.mixer"
}

# As duas se tocam nelas mesmas em algumas arestas: sem isto, o STL sai aberto.
solta() { mixer corrigir "$feito/$1" --op '{"op": "desencostar", "zona": "tudo"}' >/dev/null; }
um eudes47_v06; solta eudes47_v06; sai eudes47_v06
um sololeving_v215; solta sololeving_v215; sai sololeving_v215
# Na v218 a base e os pinos se deitam no lado que vai na mesa, e só eles são novos.
um sololeving_v218
cat >"$feito/plano.json" <<'T'
{"zona": "tudo", "operacoes": [
  {"op": "mesa", "objeto": "Figura.base", "ponto": [32.296, -32.386, -0.247]},
  {"op": "mesa", "objeto": "Figura.pinos", "ponto": [45.33, -43.049, -0.334], "soltas": true},
  {"op": "apagar_peca", "objeto": "Figura.coluna"},
  {"op": "apagar_peca", "objeto": "Figura.personagem"},
  {"op": "apagar_peca", "objeto": "Figura.efeitos_proximos"}]}
T
mixer corrigir "$feito/sololeving_v218" "$feito/plano.json" >/dev/null
sai sololeving_v218
ls "$fim"
