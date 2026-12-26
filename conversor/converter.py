"""Converte versões .blend do imaginu-3d em casos que o motor abre sem Blender.

  converter.py lista                      versões que os casos precisam
  converter.py versao TRABALHO vNN        converte uma versão
  converter.py casos                      monta os casos (antes, plano, depois)

Formato de casos/versoes/<trabalho>_<vNN>/:
  versao.json   objetos, materiais, imagens e medidas de conferência
  N.bin         por objeto: posições f32x3, triângulos u32x3, material u16,
                e UV f32x2 por canto quando houver (tudo little-endian)
Imagens ficam em casos/imagens/<sha256>.<ext>, sem repetir.
"""

import hashlib
import json
import re
import shutil
import sys
from pathlib import Path

AQUI = Path(__file__).parent
IMAGINU = Path("/imaginu")
TRABALHOS = IMAGINU / "modelos/trabalho"
CASOS = Path("/projeto/casos")


def historico(trabalho):
    h = json.loads((TRABALHOS / trabalho / "historico.json").read_text())
    versoes, descartes = {}, {}
    for x in h:
        v = x["versao"].split("_")[0]
        if x.get("acao") == "descartar":
            descartes[v] = x.get("motivo")
        elif "base" in x:
            versoes[v] = x
    return versoes, descartes


def lista_de_casos():
    for linha in (AQUI / "casos.txt").read_text().splitlines():
        if linha.strip() and not linha.startswith("#"):
            quem, motivo = linha.split("|")
            yield (*quem.split(), motivo.strip())


def arquivo_blend(trabalho, versao):
    achados = sorted((TRABALHOS / trabalho).glob(f"{versao}_*.blend"))
    if len(achados) != 1:
        sys.exit(f"{trabalho} {versao}: esperava 1 .blend, achei {len(achados)}")
    return achados[0]


def lista():
    vistos = {}
    for trabalho, versao, _ in lista_de_casos():
        base = historico(trabalho)[0][versao]["base"].split("_")[0]
        vistos[trabalho, base] = vistos[trabalho, versao] = True
    for trabalho, versao in vistos:
        if not (CASOS / "versoes" / f"{trabalho}_{versao}" / "versao.json").exists():
            print(trabalho, versao)


def guardar_imagem(img):
    """Copia os bytes originais da imagem, sem recomprimir."""
    if img.packed_file:
        dados = bytes(img.packed_file.data)
    else:
        import bpy

        caminho = Path(bpy.path.abspath(img.filepath))
        if not img.filepath or not caminho.is_file():
            return {"nome": img.name, "falta": img.filepath or "sem arquivo"}
        dados = caminho.read_bytes()
    ext = {"PNG": "png", "JPEG": "jpg"}.get(img.file_format, img.file_format.lower())
    pasta = CASOS / "imagens"
    pasta.mkdir(parents=True, exist_ok=True)
    destino = pasta / f"{hashlib.sha256(dados).hexdigest()}.{ext}"
    if not destino.exists():
        destino.write_bytes(dados)
    return {
        "nome": img.name,
        "arquivo": destino.name,
        "largura": img.size[0],
        "altura": img.size[1],
        "cor": img.colorspace_settings.name,
    }


def imagens_do_material(mat):
    if not mat or not mat.node_tree:
        return []
    return sorted({n.image.name for n in mat.node_tree.nodes if n.type == "TEX_IMAGE" and n.image})


def versao(trabalho, v):
    import bpy
    import numpy as np

    blend = arquivo_blend(trabalho, v)
    bpy.ops.wm.open_mainfile(filepath=str(blend), load_ui=False, use_scripts=False)

    final = CASOS / "versoes" / f"{trabalho}_{v}"
    pasta = final.with_name(final.name + ".parcial")
    shutil.rmtree(pasta, ignore_errors=True)
    pasta.mkdir(parents=True)

    objetos, fora = [], []
    for ob in sorted(bpy.data.objects, key=lambda o: o.name):
        if ob.type != "MESH":
            fora.append(f"{ob.name} ({ob.type})")
            continue
        me = ob.data
        me.calc_loop_triangles()
        nv, nt = len(me.vertices), len(me.loop_triangles)

        def ler(origem, campo, n, tipo):
            a = np.empty(n, dtype=tipo)
            origem.foreach_get(campo, a)
            return a

        pos = ler(me.vertices, "co", nv * 3, np.float32)
        tri = ler(me.loop_triangles, "vertices", nt * 3, np.int32)
        cantos = ler(me.loop_triangles, "loops", nt * 3, np.int32)
        mat = ler(me.loop_triangles, "material_index", nt, np.int32)
        uv = me.uv_layers.active
        nome = f"{len(objetos)}.bin"
        with open(pasta / nome, "wb") as f:
            f.write(pos.astype("<f4").tobytes())
            f.write(tri.astype("<u4").tobytes())
            f.write(mat.astype("<u2").tobytes())
            if uv:
                f.write(ler(uv.uv, "vector", len(me.loops) * 2, np.float32)
                        .reshape(-1, 2)[cantos].astype("<f4").tobytes())

        p = pos.reshape(-1, 3).astype(np.float64)
        a, b, c = (p[tri.reshape(-1, 3)[:, i]] for i in range(3))
        n = np.cross(b - a, c - a)
        objetos.append({
            "nome": ob.name,
            "arquivo": nome,
            "vertices": nv,
            "triangulos": nt,
            "faces_no_blend": len(me.polygons),
            "uv": uv.name if uv else None,
            "materiais": [{"nome": m.name if m else None, "imagens": imagens_do_material(m)}
                          for m in me.materials],
            "matriz": [list(l) for l in ob.matrix_world],
            "visivel": not (ob.hide_viewport or ob.hide_get()),
            "modificadores": [m.type for m in ob.modifiers],
            "atributos": sorted(a.name for a in me.attributes if not a.name.startswith(".")),
            "grupos_de_vertices": [g.name for g in ob.vertex_groups],
            "conferencia": {
                "minimo": p.min(0).tolist() if nv else [0, 0, 0],
                "maximo": p.max(0).tolist() if nv else [0, 0, 0],
                "area": float(np.linalg.norm(n, axis=1).sum() / 2),
                "volume": float(np.einsum("ij,ij->i", a, np.cross(b, c)).sum() / 6),
            },
        })

    dados = {
        "formato": 1,
        "origem": str(blend.relative_to(IMAGINU)),
        "salvo_no_blender": list(bpy.data.version),
        "lido_com_blender": bpy.app.version_string,
        "objetos": objetos,
        "fora": fora,
        "imagens": [guardar_imagem(i) for i in sorted(bpy.data.images, key=lambda i: i.name)
                    if i.type == "IMAGE"],
    }
    (pasta / "versao.json").write_text(json.dumps(dados, ensure_ascii=False, indent=1))
    shutil.rmtree(final, ignore_errors=True)
    pasta.rename(final)
    print(f"{final.name}: {len(objetos)} objeto(s), "
          f"{sum(o['triangulos'] for o in objetos)} triângulos, {len(dados['imagens'])} imagem(ns)")


def casos():
    feitos = 0
    for trabalho, v, motivo in lista_de_casos():
        versoes, descartes = historico(trabalho)
        reg = versoes[v]
        base = reg["base"].split("_")[0]
        pasta = CASOS / "casos" / f"{trabalho}_{v}"
        pasta.mkdir(parents=True, exist_ok=True)
        texto = (IMAGINU / reg["plano"]).read_text()
        (pasta / "plano.json").write_text(texto)
        externos = sorted(set(re.findall(r'"([^"]+\.(?:npz|npy|png|jpg|json|obj|stl|blend))"', texto)))
        (pasta / "caso.json").write_text(json.dumps({
            "antes": f"{trabalho}_{base}",
            "depois": f"{trabalho}_{v}",
            "motivo": motivo,
            "descricao": reg.get("descricao"),
            "descartada": descartes.get(v),
            "operacoes": [o.get("op") for o in json.loads(texto).get("operacoes", [])],
            # Entradas do plano que continuam no imaginu-3d; não são copiadas.
            "arquivos_do_plano": [{"caminho": e, "existe": (IMAGINU / e).is_file()} for e in externos],
            "resultados": reg.get("resultados"),
        }, ensure_ascii=False, indent=1))
        feitos += 1
    print(f"{feitos} casos montados em casos/casos")


if __name__ == "__main__":
    comando = sys.argv[1:2]
    if comando == ["lista"]:
        lista()
    elif comando == ["versao"] and len(sys.argv) == 4:
        versao(*sys.argv[2:])
    elif comando == ["casos"]:
        casos()
    else:
        sys.exit(__doc__)
