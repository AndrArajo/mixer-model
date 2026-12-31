"""Abre e fatia no PrusaSlicer o que o motor exportou, e diz o que ele reclama.

Só para teste: o motor não precisa do fatiador. Uso, pelo ./dev:
  ./dev fatiar PASTA_OU_ARQUIVO... [--camada MM] [--primeira ARQ.json]

Reprova quando o fatiador avisa qualquer coisa, quando a malha chega aberta nele ou quando
não sai G-code. Com --primeira, compara a primeira camada com a prévia do `mixer primeira`.
Com --guardar PASTA, o que passou sem aviso não é fatiado de novo enquanto o arquivo, o
fatiador, as opções e este programa forem os mesmos. O que reprovou nunca fica guardado.
"""

import argparse
import functools
import hashlib
import json
import math
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

FORMATOS = (".stl", ".3mf")
MESA = 256
# O que os cuidados do motor pedem: brim só por fora, e suporte onde a peça fica no ar.
OPCOES = {
    "nozzle-diameter": "0.4", "filament-diameter": "1.75", "first-layer-height": "0.2",
    "bed-shape": f"0x0,{MESA}x0,{MESA}x{MESA},0x{MESA}", "center": f"{MESA // 2},{MESA // 2}",
    "brim-type": "outer_only", "brim-width": "5",
}
# Conserto que ele faz calado ao abrir: a malha não chegou boa.
CONSERTOS = {"degenerate_facets": "face(s) sem área", "edges_fixed": "aresta(s) coladas",
             "facets_removed": "face(s) tiradas", "facets_added": "face(s) inventadas",
             "facets_reversed": "face(s) viradas", "backwards_edges": "aresta(s) ao contrário"}
LIGADAS = ["support-material", "support-material-auto"]


def rodar(args):
    r = subprocess.run(["prusa-slicer", *args], capture_output=True, text=True, check=False)
    return r.returncode, r.stdout + r.stderr


def malhas(texto):
    """As peças que o fatiador achou no arquivo, com o que ele diz de cada uma."""
    l = []
    for linha in texto.splitlines():
        if linha.startswith("[") and linha.endswith("]"):
            l.append({})
        elif " = " in linha and l:
            nome, valor = linha.split(" = ", 1)
            l[-1][nome.strip()] = valor.strip()
    return [m for m in l if "number_of_facets" in m]


def reclamacoes(texto):
    """Tudo o que não é a contagem de passos nem o aviso de que terminou."""
    fora = re.compile(r"^\s*(\d+ => .*|Slicing result exported to .*|)$")
    return [l.strip() for l in texto.splitlines() if not fora.match(l)]


@functools.cache
def versao():
    """O nome e o número do fatiador, que ele diz na primeira linha da ajuda."""
    return rodar(["--help"])[1].splitlines()[0]


def soma(arquivo, camada, mais):
    """Um número que muda quando muda qualquer coisa de que o resultado depende."""
    opcoes = [OPCOES | {"layer-height": str(camada)} | (mais or {}), LIGADAS, versao(),
              Path(arquivo).suffix.lower(), Path(__file__).read_text(encoding="utf-8")]
    h = hashlib.sha256(json.dumps(opcoes, sort_keys=True).encode())
    with open(arquivo, "rb") as f:
        while b := f.read(1 << 20):
            h.update(b)
    return h.hexdigest()


def fatiar_ou_lembrar(pasta, arquivo, saida, camada, mais):
    """O mesmo de `fatiar`, e se a resposta já estava guardada na `pasta`."""
    guardado = Path(pasta) / f"{soma(arquivo, camada, mais)}.json"
    try:
        return [], json.loads(guardado.read_text()), True
    except (OSError, ValueError):   # nunca foi feito, ou o arquivo se estragou
        avisos, pecas = fatiar(arquivo, saida, camada, mais)
    if not avisos:
        guardado.parent.mkdir(parents=True, exist_ok=True)
        novo = guardado.with_suffix(f".{os.getpid()}")
        novo.write_text(json.dumps(pecas))
        novo.replace(guardado)   # quem parar no meio não deixa meia resposta
    return avisos, pecas, False


def fatiar(arquivo, saida, camada=0.16, mais=None):
    """Os avisos do fatiador para um arquivo, e as peças que ele viu. Sem aviso, serve."""
    avisos = []
    codigo, texto = rodar(["--info", str(arquivo)])
    pecas = malhas(texto)
    if codigo or not pecas:
        avisos.append("não abriu: " + " ".join(reclamacoes(texto))[:300])
    for i, m in enumerate(pecas):
        if m.get("manifold") != "yes":
            avisos.append(f"peça {i + 1} aberta: {m.get('open_edges', '?')} arestas soltas")
        avisos += [f"peça {i + 1} consertada: {m[c]} {diz}" for c, diz in CONSERTOS.items()
                   if int(m.get(c, 0))]
    opcoes = OPCOES | {"layer-height": str(camada)} | (mais or {})
    args = [f"--{n}={v}" for n, v in opcoes.items()] + [f"--{n}" for n in LIGADAS]
    codigo, texto = rodar(["--export-gcode", *args, "-o", str(saida), str(arquivo)])
    avisos += reclamacoes(texto)
    if codigo or not saida.is_file():
        avisos.append(f"não fatiou (código {codigo})")
    return avisos, pecas


# ------------------------------------------------------------ a primeira camada

def linhas(gcode):
    """Os trechos de plástico da primeira camada: de, até e a largura de cada um."""
    altura, inicio = float(OPCOES["first-layer-height"]), None
    x = y = saiu = 0.0
    camadas = 0
    tipo = ""
    # Área do filamento: a linha tem o volume dele, na altura da camada.
    fio = math.pi * float(OPCOES["filament-diameter"]) ** 2 / 4
    for l in gcode:
        if l.startswith(";LAYER_CHANGE"):
            camadas += 1
            if camadas > 1:
                return
        elif l.startswith(";TYPE:"):
            tipo = l[6:].strip()
        elif l.startswith(("G1 ", "G92 ")):
            c = {p[0]: float(p[1:]) for p in l.split(";")[0].split()[1:] if len(p) > 1}
            # O E é o total desde o último G92.
            plastico, saiu = c.get("E", saiu) - saiu, c.get("E", saiu)
            if l.startswith("G92"):
                continue
            inicio = (x, y)
            x, y = c.get("X", x), c.get("Y", y)
            mm = math.dist(inicio, (x, y))
            if camadas and plastico > 0 and mm > 0 and tipo != "Skirt":
                yield inicio, (x, y), plastico * fio / mm / altura


def aberto(previa, trechos):
    """Quanto dos rebaixos da prévia, em %, o fatiador deixou sem plástico."""
    lado, (x0, y0), filas = previa["lado_mm"], previa["origem"], previa["pontos"]
    rebaixo = {(i, j) for j, f in enumerate(filas) for i, c in enumerate(f) if c in "ox"}
    if not rebaixo:
        return 100.0
    resta = set(rebaixo)
    for (ax, ay), (bx, by), largura in trechos:
        r = largura / 2
        for j in range(int((min(ay, by) - r - y0) / lado), int((max(ay, by) + r - y0) / lado) + 1):
            for i in range(int((min(ax, bx) - r - x0) / lado),
                           int((max(ax, bx) + r - x0) / lado) + 1):
                if (i, j) not in resta:
                    continue
                px, py = x0 + (i + 0.5) * lado, y0 + (j + 0.5) * lado
                dx, dy = bx - ax, by - ay
                t = min(1.0, max(0.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
                if math.hypot(px - ax - t * dx, py - ay - t * dy) <= r:
                    resta.discard((i, j))
    return 100.0 * len(resta) / len(rebaixo)


def na_mesa(previa):
    """A prévia no lugar em que o fatiador põe a peça: no meio da mesa."""
    lado, filas = previa["lado_mm"], previa["pontos"]
    cheias = [(i, j) for j, f in enumerate(filas) for i, c in enumerate(f) if c in "#ox"]
    meio = [(min(c[k] for c in cheias) + max(c[k] for c in cheias) + 1) / 2 * lado
            for k in (0, 1)]
    return previa | {"origem": [MESA / 2 - m for m in meio]}


def main(args):
    p = argparse.ArgumentParser(prog="./dev fatiar", description="fatia o que o motor exportou")
    p.add_argument("alvos", nargs="+")
    p.add_argument("--camada", type=float, default=0.16)
    p.add_argument("--primeira", help="a prévia gravada por `mixer primeira --json`")
    p.add_argument("--brim", default="outer_only")
    p.add_argument("--guardar", metavar="PASTA", help="lembra aqui o que passou sem aviso")
    o = p.parse_args(args)
    arquivos = []
    for a in map(Path, o.alvos):
        achados = sorted(a.rglob("*")) if a.is_dir() else [a]
        arquivos += [f for f in achados if f.suffix.lower() in FORMATOS]
    if not arquivos:
        sys.exit("nenhum .stl ou .3mf para fatiar")
    ruins = 0
    with tempfile.TemporaryDirectory() as pasta:
        def um(par):
            saida = Path(pasta) / f"{par[0]}.gcode"
            mais, medido, lembrado = {"brim-type": o.brim}, None, False
            # A primeira camada se mede no G-code: aí é preciso fatiar mesmo.
            if o.guardar and not o.primeira:
                avisos, pecas, lembrado = fatiar_ou_lembrar(o.guardar, par[1], saida, o.camada, mais)
            else:
                avisos, pecas = fatiar(par[1], saida, o.camada, mais)
            if o.primeira and saida.is_file():
                previa = na_mesa(json.loads(Path(o.primeira).read_text()))
                with open(saida, encoding="utf-8") as g:
                    medido = aberto(previa, linhas(g)), previa["aberto_pct"]
            saida.unlink(missing_ok=True)
            return avisos, pecas, medido, lembrado

        # Dois de cada vez: abrir o arquivo usa um núcleo só, e fatiar usa todos.
        with ThreadPoolExecutor(2) as dois:
            for a, (avisos, pecas, medido, lembrado) in zip(arquivos, dois.map(um, enumerate(arquivos))):
                n = sum(int(m["number_of_facets"]) for m in pecas)
                fim = "; ".join(avisos) if avisos else "abriu e fatiou sem aviso"
                fim += " (guardado: o arquivo e o fatiador são os mesmos)" if lembrado else ""
                print(f"{a.name}: {len(pecas)} peça(s), {n} triângulos: {fim}", flush=True)
                ruins += bool(avisos)
                if medido:
                    print(f"  primeira camada: o fatiador deixa {medido[0]:.0f}% do rebaixo aberto; "
                          f"a prévia diz {medido[1]:.0f}%")
    return 1 if ruins else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
