"""Converte versões .blend do imaginu-3d em casos que o motor abre sem Blender.

  converter.py lista                      versões que os casos precisam
  converter.py versao TRABALHO vNN        converte uma versão
  converter.py casos                      monta os casos (antes, plano, depois)
  converter.py arquivos                   copia arquivos reais de STL, OBJ e GLB
  converter.py referencia                 copia as medidas que o projeto antigo já fez
  converter.py medir VERSAO N             mede a espessura da peça N pelo método antigo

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
FORMATO = 2
# Operações cujo arquivo de entrada vai junto do caso, para a prova rodar sem o imaginu-3d.
COM_ARQUIVO = {"aplicar_posicoes", "refazer_face_npz", "trocar_tampa_npz", "trocar_peca_npz"}

# Arquivos feitos por outros programas, para provar os leitores do motor.
ARQUIVOS = [
    "modelos/saida/eudes47/eudes47_v06_121mm.stl",
    "modelos/saida/sololeving/sololeving_v174_120mm.glb",
    "modelos/entrada/sololeving/model.obj",
    "modelos/entrada/sololeving/model.mtl",
    "modelos/entrada/sololeving/diffuse_0.jpg",
    # Entradas de planos antigos, para a prova da etapa 6.
    "modelos/trabalho/eudes47/planos/oculos_C.npz",
    "modelos/trabalho/sololeving/regioes/pontas_impressao.json",
    # O logo da base, já sem fundo, para a prova da etapa 7.
    "modelos/trabalho/sololeving/pecas/v216_logo70_mascara.png",
]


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
        pronta = CASOS / "versoes" / f"{trabalho}_{versao}" / "versao.json"
        if not pronta.exists() or json.loads(pronta.read_text())["formato"] != FORMATO:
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


def material(mat):
    """Nome, cor base (linear) e a imagem ligada na cor base, se for uma só."""
    fim = {"nome": mat.name if mat else None, "cor": [1.0] * 4, "imagem_cor": None, "imagens": []}
    if not mat or not mat.node_tree:
        return fim
    nos = mat.node_tree.nodes
    fim["imagens"] = sorted({n.image.name for n in nos if n.type == "TEX_IMAGE" and n.image})
    for no in (n for n in nos if n.type == "BSDF_PRINCIPLED"):
        entrada = no.inputs["Base Color"]
        if not entrada.is_linked:
            fim["cor"] = list(entrada.default_value)
            continue
        achadas, fila, vistos = set(), [entrada], set()
        while fila:
            for elo in fila.pop().links:
                de = elo.from_node
                if de.name in vistos:
                    continue
                vistos.add(de.name)
                if de.type == "TEX_IMAGE" and de.image:
                    achadas.add(de.image.name)
                else:
                    fila.extend(de.inputs)
        if len(achadas) == 1:
            fim["imagem_cor"] = achadas.pop()
    return fim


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
            "materiais": [material(m) for m in me.materials],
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
        "formato": FORMATO,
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
        ops = json.loads(texto).get("operacoes", [])
        for o in ops:
            if o.get("op") in COM_ARQUIVO and (IMAGINU / o["arquivo"]).is_file():
                shutil.copyfile(IMAGINU / o["arquivo"], pasta / Path(o["arquivo"]).name)
        externos = sorted(set(re.findall(r'"([^"]+\.(?:npz|npy|png|jpg|json|obj|stl|blend))"', texto)))
        (pasta / "caso.json").write_text(json.dumps({
            "antes": f"{trabalho}_{base}",
            "depois": f"{trabalho}_{v}",
            "motivo": motivo,
            "descricao": reg.get("descricao"),
            "descartada": descartes.get(v),
            "operacoes": [o.get("op") for o in ops],
            # Entradas do plano, no imaginu-3d. Só as de COM_ARQUIVO são copiadas.
            "arquivos_do_plano": [{"caminho": e, "existe": (IMAGINU / e).is_file()} for e in externos],
            "resultados": reg.get("resultados"),
        }, ensure_ascii=False, indent=1))
        feitos += 1
    print(f"{feitos} casos montados em casos/casos")


def arquivos():
    pasta = CASOS / "arquivos"
    pasta.mkdir(parents=True, exist_ok=True)
    for a in ARQUIVOS:
        shutil.copyfile(IMAGINU / a, pasta / Path(a).name)
    print(f"{len(ARQUIVOS)} arquivos copiados em casos/arquivos")


def medir_de_novo(nome, i):
    """Roda a medida antiga de espessura nos triângulos que o motor recebe.

    O antigo corta os quadrados por outra diagonal, e isso sozinho já muda a
    medida. Com os mesmos triângulos, a diferença que sobra é do método.
    """
    import bpy
    import numpy as np

    sys.dont_write_bytecode = True
    sys.path.insert(0, str(IMAGINU / "ferramentas" / "py"))
    import nucleo
    from mathutils.bvhtree import BVHTree

    v = CASOS / "versoes" / nome
    o = json.loads((v / "versao.json").read_text())["objetos"][i]
    nv, nt = o["vertices"], o["triangulos"]
    with open(v / o["arquivo"], "rb") as f:
        co = np.fromfile(f, "<f4", nv * 3).reshape(-1, 3)
        tris = np.fromfile(f, "<u4", nt * 3).reshape(-1, 3)
    me = bpy.data.meshes.new("medir")
    me.vertices.add(nv)
    me.vertices.foreach_set("co", co.ravel())
    me.loops.add(nt * 3)
    me.loops.foreach_set("vertex_index", tris.astype(np.int32).ravel())
    me.polygons.add(nt)
    me.polygons.foreach_set("loop_start", np.arange(0, nt * 3, 3, dtype=np.int32))
    me.update(calc_edges=True)
    ob = bpy.data.objects.new("medir", me)
    bm = nucleo.bmesh_de(ob, recalc_normais=True)
    bm.verts.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    arvore = BVHTree.FromBMesh(bm)
    casca, casca_da_face = nucleo.cascas(me, bm)
    limpa = bpy.data.meshes.new("limpa")
    bm.to_mesh(limpa)
    idx = np.arange(0, nv, max(nv // 100_000, 1))
    t = nucleo.espessuras(arvore, co.astype(float), nucleo.normais(limpa), idx,
                          v_casca=casca, f_casca=casca_da_face)
    fim = np.full(nv, -1.0, "<f4")
    fim[idx] = t
    fim.tofile(CASOS / "referencia" / f"{nome}_{i}.mesmos_triangulos")
    print(f"{nome} {o['nome']}: {len(idx)} vértices medidos pelo método antigo")


def referencia():
    """Medidas do `analisar` antigo, para o motor comparar com as dele.

    casos/referencia/<versao>.json         números por peça
    casos/referencia/<versao>_N.espessura  f32 por vértice, só nos que o antigo
                                           mediu; os outros ficam com -1
    """
    import pickle

    import numpy as np

    pasta = CASOS / "referencia"
    pasta.mkdir(parents=True, exist_ok=True)
    feitas = com_espessura = 0
    for v in sorted((CASOS / "versoes").glob("*_v*")):
        trabalho, versao = v.name.split("_")
        achados = sorted((TRABALHOS / trabalho / "analise").glob(f"{versao}_*/relatorio.json"))
        if not achados:
            continue
        rel = json.loads(achados[0].read_text())
        objetos = json.loads((v / "versao.json").read_text())["objetos"]
        nv = {o["nome"]: o["vertices"] for o in objetos}
        medidos = [o for o in rel["objetos"] if nv.get(o["objeto"]) == o["vertices"]]
        (pasta / f"{v.name}.json").write_text(
            json.dumps({"perfil": rel["perfil"], "objetos": medidos, "rugosidade": rel.get("rugosidade")},
                       ensure_ascii=False, indent=1))
        feitas += 1
        cache = achados[0].with_name("_cache_analise.pkl")
        if not cache.exists():
            continue
        # Arquivo gravado pelo próprio projeto do André, nesta máquina.
        achou = []

        def procurar(x):
            if isinstance(x, dict):
                if "espessura" in x and isinstance(x["espessura"], np.ndarray):
                    achou.append(x["espessura"])
                for y in x.values():
                    procurar(y)
            elif isinstance(x, (list, tuple)):
                for y in x:
                    procurar(y)

        procurar(pickle.loads(cache.read_bytes()))
        for t in achou:
            donos = [i for i, o in enumerate(objetos) if o["vertices"] == len(t)]
            if len(donos) != 1:
                continue
            # O antigo sorteava 300 mil vértices e espalhava o valor para os vizinhos.
            fim = np.full(len(t), -1.0, "<f4")
            idx = np.arange(len(t))
            if len(t) > 300_000:
                idx = np.random.default_rng(7).choice(len(t), 300_000, replace=False)
            fim[idx] = np.where(np.isfinite(t[idx]), t[idx], np.inf)
            fim.tofile(pasta / f"{v.name}_{donos[0]}.espessura")
            com_espessura += 1
    print(f"{feitas} versões com medidas antigas; {com_espessura} peças com espessura ponto a ponto")


if __name__ == "__main__":
    comando = sys.argv[1:2]
    if comando == ["lista"]:
        lista()
    elif comando == ["versao"] and len(sys.argv) == 4:
        versao(*sys.argv[2:])
    elif comando == ["casos"]:
        casos()
    elif comando == ["arquivos"]:
        arquivos()
    elif comando == ["referencia"]:
        referencia()
    elif comando == ["medir"] and len(sys.argv) == 4:
        medir_de_novo(sys.argv[2], int(sys.argv[3]))
    else:
        sys.exit(__doc__)
