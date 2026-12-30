"""Plug-in de exemplo: recebe a fórmula da peça e devolve outra fórmula, não uma malha.

Só usa a biblioteca padrão do Python. O motor chama assim:

    python3 chanfrar.py PASTA

A PASTA traz pedido.json e formula.json. A fórmula nova fica em nova.json, e a resposta, em
resposta.json. O motor gera a peça, confere e só então aceita.
"""

import json
import sys
from pathlib import Path

SERVEM = ("caixa", "cilindro", "furo", "esticar")


def chanfrar(formula, mm, parte=None):
    """A mesma fórmula com a medida `chanfro` na borda de cima da parte."""
    nomes = [p.get("nome", "") for p in formula["passos"]]
    if parte is not None and parte not in nomes:
        raise ValueError(f"não há a parte {parte}. Há: {', '.join(n for n in nomes if n)}")
    forma = formula["passos"][nomes.index(parte) if parte is not None else 0]["forma"]
    if forma["tipo"] not in SERVEM:
        raise ValueError(f"{forma['tipo']} não leva chanfro. Serve: {', '.join(SERVEM)}")
    forma.pop("canto_topo", None)
    forma["chanfro_topo"] = "chanfro"
    formula.setdefault("medidas", {})["chanfro"] = mm
    return formula


def main(pasta):
    pasta = Path(pasta)
    parametros = json.loads((pasta / "pedido.json").read_text())["parametros"]
    formula = json.loads((pasta / "formula.json").read_text())["formula"]
    try:
        nova = chanfrar(formula, parametros["mm"], parametros.get("parte"))
        (pasta / "nova.json").write_text(json.dumps(nova, ensure_ascii=False))
        resposta = {"formula": "nova.json"}
    except ValueError as e:
        resposta = {"erro": str(e)}
    (pasta / "resposta.json").write_text(json.dumps(resposta, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1])
