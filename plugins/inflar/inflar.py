"""Plug-in de exemplo: empurra a área pela normal, com queda suave até a borda.

Só usa a biblioteca padrão do Python. O motor chama assim:

    python3 inflar.py PASTA

A PASTA traz pedido.json, recorte.ply e encaixe.json. A resposta fica nela, em
resposta.json, e o motor confere tudo antes de aceitar.
"""

import heapq
import json
import math
import struct
import sys
from pathlib import Path

TIPOS = {"float": "f", "uchar": "B", "int": "i"}


def abrir_ply(dados):
    """Separa o PLY do motor em cabeçalho, vértices, triângulos e o resto."""
    fim = dados.index(b"end_header\n") + len(b"end_header\n")
    linhas = [linha.split() for linha in dados[:fim].decode().splitlines()]
    contas = {linha[1]: int(linha[2]) for linha in linhas if linha[0] == "element"}
    campos = "".join(TIPOS[linha[1]] for linha in linhas
                     if linha[0] == "property" and linha[1] != "list")
    tem_uv = any(linha[-1] == "texcoord" for linha in linhas)
    vertice = struct.Struct("<" + campos)
    face = struct.Struct("<B3i" + ("B6f" if tem_uv else ""))
    meio = fim + vertice.size * contas["vertex"]
    pontos = [v[:3] for v in vertice.iter_unpack(dados[fim:meio])]
    faces = [f[1:4] for f in face.iter_unpack(dados[meio:])]
    return fim, vertice.size, pontos, faces


def trocar_pontos(dados, inicio, passo, pontos):
    """O mesmo PLY com os vértices em outro lugar. Cor e textura ficam."""
    novo = bytearray(dados)
    for i, ponto in enumerate(pontos):
        struct.pack_into("<3f", novo, inicio + i * passo, *ponto)
    return bytes(novo)


def normais(pontos, faces):
    """Direção para fora em cada vértice; face maior pesa mais."""
    soma = [[0.0, 0.0, 0.0] for _ in pontos]
    for face in faces:
        a, b, c = (pontos[v] for v in face)
        u, w = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        n = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        for v in face:
            for i in range(3):
                soma[v][i] += n[i]
    return [[x / (math.hypot(*n) or 1.0) for x in n] for n in soma]


def distancia_da_borda(pontos, faces, borda, limite):
    """Menor caminho pelas arestas até a borda, em mm, sem passar do limite."""
    vizinhos = [set() for _ in pontos]
    for a, b, c in faces:
        vizinhos[a].update((b, c))
        vizinhos[b].update((a, c))
        vizinhos[c].update((a, b))
    longe = [limite] * len(pontos)
    for v in borda:
        longe[v] = 0.0
    fila = [(0.0, v) for v in borda]
    heapq.heapify(fila)
    while fila:
        d, v = heapq.heappop(fila)
        if d > longe[v]:
            continue
        for w in vizinhos[v]:
            nova = d + math.dist(pontos[v], pontos[w])
            if nova < longe[w]:
                longe[w] = nova
                heapq.heappush(fila, (nova, w))
    return longe


def inflar(pontos, faces, borda, mm, queda):
    """Cada ponto anda pela normal: nada na borda, `mm` a partir de `queda`."""
    novos = []
    longe = distancia_da_borda(pontos, faces, borda, queda)
    for ponto, normal, d in zip(pontos, normais(pontos, faces), longe):
        t = d / queda
        anda = mm * t * t * (3 - 2 * t)
        # A borda sai com os mesmos números que entraram.
        novos.append(tuple(p + n * anda for p, n in zip(ponto, normal)) if anda else ponto)
    return novos


def main(pasta):
    pasta = Path(pasta)
    parametros = json.loads((pasta / "pedido.json").read_text())["parametros"]
    borda = json.loads((pasta / "encaixe.json").read_text())["borda"]
    dados = (pasta / "recorte.ply").read_bytes()
    inicio, passo, pontos, faces = abrir_ply(dados)
    novos = inflar(pontos, faces, borda, parametros["mm"], parametros.get("queda_mm", 3.0))
    (pasta / "novo.ply").write_bytes(trocar_pontos(dados, inicio, passo, novos))
    resposta = {"malha": "novo.ply", "texto": f"{len(novos) - len(borda)} vértices livres"}
    (pasta / "resposta.json").write_text(json.dumps(resposta, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1])
