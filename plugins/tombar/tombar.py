"""Plug-in de exemplo do tipo medida: inclina a figura até ela tombar.

Só usa a biblioteca padrão do Python. O motor chama assim:

    python3 tombar.py PASTA

A PASTA traz pedido.json e fisica.json, já com o centro de massa e o contorno do apoio. A
figura tomba quando o centro de massa passa por cima de um lado desse contorno.
"""

import json
import math
import sys
from pathlib import Path

# Figura olhando para -Y: a direita dela é -X.
LADOS = ["esquerda", "costas-esquerda", "costas", "costas-direita", "direita",
         "frente-direita", "frente", "frente-esquerda"]


def lado(x, y):
    """Para onde aponta a direção, no corpo da figura."""
    return LADOS[round(math.atan2(y, x) / (math.pi / 4)) % 8]


def inclinar(centro, chao):
    """O lado por onde ela cai primeiro: graus, o meio desse lado e para onde é."""
    contorno, altura = chao["contorno_mm"], centro[2] - chao["z_mm"]
    if len(contorno) < 3 or altura <= 0:
        return None
    pior = None
    for (ax, ay), (bx, by) in zip(contorno, contorno[1:] + contorno[:1]):
        comprido = math.hypot(bx - ax, by - ay)
        if comprido == 0:
            continue
        # O contorno gira para a esquerda: para fora é a direita de quem anda nele.
        fora = ((by - ay) / comprido, (ax - bx) / comprido)
        ate = (ax - centro[0]) * fora[0] + (ay - centro[1]) * fora[1]
        graus = math.degrees(math.atan2(ate, altura))
        if pior is None or graus < pior[0]:
            pior = (graus, ((ax + bx) / 2, (ay + by) / 2, chao["z_mm"]), lado(*fora))
    return pior


def responder(pedido, fisica):
    nome = pedido.get("parametros", {}).get("peca")
    corpo, chao, dona = fisica["figura"], fisica["apoio"], fisica["pecas"][0]["nome"]
    if nome:
        achada = [p for p in fisica["pecas"] if p["nome"] == nome]
        if not achada:
            return {"erro": f"não há a peça {nome}"}
        corpo, chao, dona = achada[0], achada[0]["apoio"], nome
    elif len(fisica["pecas"]) > 1:
        dona = min(fisica["pecas"], key=lambda p: p["apoio"]["z_mm"])["nome"]
    r = inclinar(corpo["centro_de_massa_mm"], chao)
    if r is None:
        return {"erro": "o apoio não tem área: a figura não para em pé"}
    graus, ponto, para = r
    graus = round(graus, 1)
    texto = (f"inclina {graus} graus para {para} antes de tombar" if graus > 0
             else f"já tomba sozinha para {para}: o centro de massa está fora do apoio")
    if not all(p["fechada"] for p in fisica["pecas"]):
        texto += "; há peça aberta, e o peso dela é aproximado"
    return {"nota": graus, "unidade": "graus", "texto": texto,
            "pior": {"peca": dona, "ponto": [round(c, 3) for c in ponto], "valor": graus}}


def main(pasta):
    pasta = Path(pasta)
    ler = lambda nome: json.loads((pasta / nome).read_text(encoding="utf-8"))
    r = responder(ler("pedido.json"), ler("fisica.json"))
    (pasta / "resposta.json").write_text(json.dumps(r, ensure_ascii=False), encoding="utf-8")


if __name__ == "__main__":
    main(sys.argv[1])
