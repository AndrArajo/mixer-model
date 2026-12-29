# Monta a versão para usar em outros projetos: o programa, a licença de cada biblioteca e a
# soma. Só grava em publicar/, fora do Git: mandar para o GitHub é outro passo, com ordem.
set -e
cd /projeto
cargo build -q --release --locked --offline --bin mixer
v=$(/cache/target/release/mixer --version | cut -d' ' -f2)
nome=mixer-v$v-linux-x86_64
t=$(mktemp -d)
cp /cache/target/release/mixer "$t/mixer"
strip "$t/mixer"
{
  echo "Bibliotecas dentro do mixer $v e a licença de cada uma:"
  cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-unknown-linux-gnu |
    python3 -c 'import json, sys
for p in sorted(json.load(sys.stdin)["packages"], key=lambda p: (p["name"], p["version"])):
    if p["source"]:
        print(p["name"], p["version"], "-", p["license"], "-", p["repository"] or "")'
  echo "Manifold v4.0.0 - Apache-2.0 - https://github.com/elalish/manifold"
} >"$t/LICENCAS.txt"
mkdir -p publicar
# Sem data nem dono: o mesmo programa dá sempre a mesma soma.
tar -C "$t" --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -cf - LICENCAS.txt mixer |
  gzip -9n >"publicar/$nome.tar.gz"
(cd publicar && sha256sum "$nome.tar.gz" >"$nome.tar.gz.sha256" && cat "$nome.tar.gz.sha256" && ls -l "$nome.tar.gz")
rm -rf "$t"
