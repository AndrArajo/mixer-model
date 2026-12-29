#!/usr/bin/env python3
"""Escreve o MAPA.md: o que cada arquivo faz e onde fica cada comando e operação.

Tudo sai do próprio código, então o mapa não envelhece calado.
  mapa.py             escreve o MAPA.md
  mapa.py --conferir  reprova se o MAPA.md não for o de agora
"""

import re
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
CABECALHO = """# Mapa do código

Gerado por `./dev mapa`; não edite à mão. Ache aqui o arquivo, procure o nome nele com
`grep -n` e leia só o trecho. Os nomes públicos do motor estão em `motor/src/lib.rs`.
"""


def frase(arquivo):
    """A primeira frase do comentário que abre o arquivo."""
    linhas = []
    for linha in arquivo.read_text().splitlines():
        if not linha.startswith("//!") or linha.strip() == "//!":
            break
        linhas.append(linha[3:].strip())
    texto = " ".join(linhas)
    if not texto:
        sys.exit(f"{arquivo.relative_to(RAIZ)}: falta a primeira linha //! dizendo para que serve")
    return re.split(r"(?<=[.!?]) ", texto)[0]


def comandos(cli):
    """Comandos do mixer pelo arquivo que os faz, lidos da tabela do main.rs."""
    tabela = (cli / "main.rs").read_text().split("COMANDOS: &[Comando]", 1)[1].split("\n};", 1)[0]
    arquivos = {f.stem: str(f.relative_to(cli)) for f in cli.rglob("*.rs") if f.name != "mod.rs"}
    onde = {}
    for nome, faz in re.findall(r'^ {8}"([a-z-]+)[^\n]*?", "(.*?)(?=^ {8}"|^ {4}\}|\Z)', tabela, re.M | re.S):
        modulos = [m for m in re.findall(r"(\w+)::(?!uso\b)\w+", faz) if m in arquivos]
        onde.setdefault(arquivos[modulos[0]] if modulos else "main.rs", []).append(nome)
    return onde


def operacoes(codigo):
    """Operações que o arquivo declara, pela mão ou pela macro `operacao!`."""
    # O molde da macro traz `$nome` no lugar do texto, e por isso fica de fora.
    achadas = re.findall(r"NOME: &'static str = \"(\w+)\"|operacao! *\{\s*[^:]+: \"(\w+)\"", codigo)
    return [a or b for a, b in achadas]


def mapa():
    motor, cli = RAIZ / "motor/src", RAIZ / "cli/src"
    t = [CABECALHO, "## Comandos (`cli/src`)\n"]
    onde = comandos(cli)
    for f in sorted(cli.rglob("*.rs")):
        nome = str(f.relative_to(cli))
        faz = ", ".join(f"`{c}`" for c in onde.get(nome, []))
        t.append(f"- `{nome}`: {frase(f)}" + (f" Comandos: {faz}." if faz else ""))
    for pasta in sorted(p for p in motor.iterdir() if p.is_dir()):
        t.append(f"\n## `motor/src/{pasta.name}`\n\n{frase(pasta / 'mod.rs')}\n")
        for f in sorted(pasta.rglob("*.rs")):
            if f == pasta / "mod.rs":
                continue
            ops = operacoes(f.read_text()) if pasta.name == "operacoes" else []
            faz = ", ".join(f"`{o}`" for o in ops)
            t.append(f"- `{f.relative_to(pasta)}`: {frase(f)}" + (f" Operações: {faz}." if faz else ""))
    t.append("\n## Testes\n")
    testes = RAIZ / "testes"
    pastas = [testes, *sorted(p for p in testes.rglob("*") if p.is_dir()), RAIZ / "motor/tests"]
    for pasta in pastas:
        # O `mod.rs` só junta os outros da pasta.
        nomes = sorted(f.stem for f in pasta.glob("*.*") if f.suffix in (".rs", ".py", ".sh") and f.name != "mod.rs")
        if nomes:
            t.append(f"- `{pasta.relative_to(RAIZ)}`: {', '.join(nomes)}")
    return "\n".join(t) + "\n"


def principal(args):
    novo, arquivo = mapa(), RAIZ / "MAPA.md"
    if args == ["--conferir"]:
        if not arquivo.exists() or arquivo.read_text() != novo:
            sys.exit("o MAPA.md está velho; rode ./dev mapa")
        print("o MAPA.md está em dia")
    else:
        arquivo.write_text(novo)
        print(f"MAPA.md com {len(novo)} caracteres")


if __name__ == "__main__":
    principal(sys.argv[1:])
