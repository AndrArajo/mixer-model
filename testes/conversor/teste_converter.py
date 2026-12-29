"""Testes do conversor, com pastas de mentira e um .blend feito na hora.

O converter.py roda inteiro, como no terminal; só os três caminhos dele mudam.
"""

import contextlib
import hashlib
import io
import json
import pickle
import struct
import sys
import tempfile
import unittest
import zlib
from pathlib import Path

import bpy
import numpy as np

FONTE = Path(__file__).resolve().parents[2] / "conversor/converter.py"


def png(cor, lado=2):
    """Imagem PNG lisa, montada à mão para saber os bytes exatos."""
    def parte(nome, dados):
        corpo = nome + dados
        return struct.pack(">I", len(dados)) + corpo + struct.pack(">I", zlib.crc32(corpo))

    linhas = (b"\0" + bytes(cor) * lado) * lado
    return (b"\x89PNG\r\n\x1a\n"
            + parte(b"IHDR", struct.pack(">2I5B", lado, lado, 8, 2, 0, 0, 0))
            + parte(b"IDAT", zlib.compress(linhas)) + parte(b"IEND", b""))


class Base(unittest.TestCase):
    maxDiff = None

    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="mixer-")
        self.addCleanup(temp.cleanup)
        self.raiz = Path(temp.name)
        self.imaginu, self.casos = self.raiz / "imaginu", self.raiz / "casos"
        self.trabalho = self.imaginu / "modelos/trabalho/boneco"
        self.trabalho.mkdir(parents=True)
        self.casos.mkdir()
        (self.raiz / "casos.txt").write_text("# comentário\n\nboneco v02 | furo na mão\n")
        self.gravar(self.trabalho / "historico.json", [
            {"versao": "v01_inicio"},
            {"versao": "v02_furos", "base": "v01_inicio", "plano": "planos/p.json",
             "descricao": "fecha furos", "resultados": {"furos": 0}},
            {"versao": "v02_furos", "acao": "descartar", "motivo": "ficou torto"},
        ])

    def gravar(self, arquivo, dados):
        arquivo.parent.mkdir(parents=True, exist_ok=True)
        arquivo.write_text(json.dumps(dados))

    def ler(self, *partes):
        return json.loads(self.casos.joinpath(*partes).read_text())

    def rodar(self, *args):
        """Roda `converter.py args` e devolve o que ele escreveu."""
        texto = FONTE.read_text()
        for de, para in [("Path(__file__).parent", self.raiz), ('Path("/imaginu")', self.imaginu),
                         ('Path("/projeto/casos")', self.casos)]:
            self.assertEqual(texto.count(de), 1, de)
            texto = texto.replace(de, f"Path({str(para)!r})")
        antes, saida = (sys.argv, sys.path[:]), io.StringIO()
        sys.argv = [str(FONTE), *args]
        try:
            with contextlib.redirect_stdout(saida):
                exec(compile(texto, str(FONTE), "exec"), {"__name__": "__main__", "__file__": str(FONTE)})
        finally:
            sys.argv, sys.path[:] = antes
        return saida.getvalue()

    def recusa(self, texto, *args):
        with self.assertRaises(SystemExit) as e:
            self.rodar(*args)
        self.assertIn(texto, str(e.exception.code))


class Comandos(Base):
    def test_pedido_errado_mostra_a_ajuda(self):
        for args in [(), ("voar",), ("versao", "boneco"), ("medir", "boneco_v01")]:
            self.recusa("converter.py lista", *args)

    def test_lista_so_o_que_falta(self):
        self.assertEqual(self.rodar("lista"), "boneco v01\nboneco v02\n")
        # Pronta no formato de hoje sai da lista; em formato antigo, continua.
        self.gravar(self.casos / "versoes/boneco_v01/versao.json", {"formato": 2})
        self.gravar(self.casos / "versoes/boneco_v02/versao.json", {"formato": 1})
        self.assertEqual(self.rodar("lista"), "boneco v02\n")

    def test_as_bases_impressas_estao_nos_casos(self):
        # A v215 já foi fixa no programa; agora as três vêm do casos.txt de verdade.
        linhas = FONTE.with_name("casos.txt").read_text().splitlines()
        casos = {linha.split("|")[0].strip() for linha in linhas}
        self.assertLessEqual({"sololeving v215", "sololeving v216", "sololeving v218"}, casos)

    def test_casos_junta_antes_plano_e_depois(self):
        plano = {"operacoes": [{"op": "reparar_furos", "mascara": "dados/m.npz"},
                               {"op": "limpar", "imagem": "dados/falta.png"}]}
        self.gravar(self.imaginu / "planos/p.json", plano)
        self.gravar(self.imaginu / "dados/m.npz", 0)
        self.assertIn("1 casos montados", self.rodar("casos"))
        self.assertEqual(self.ler("casos/boneco_v02/plano.json"), plano)
        self.assertEqual(self.ler("casos/boneco_v02/caso.json"), {
            "antes": "boneco_v01",
            "depois": "boneco_v02",
            "motivo": "furo na mão",
            "descricao": "fecha furos",
            "descartada": "ficou torto",
            "operacoes": ["reparar_furos", "limpar"],
            "arquivos_do_plano": [{"caminho": "dados/falta.png", "existe": False},
                                  {"caminho": "dados/m.npz", "existe": True}],
            "resultados": {"furos": 0},
        })

    def test_casos_leva_as_posicoes_calculadas_fora(self):
        self.gravar(self.imaginu / "planos/p.json", {"operacoes": [
            {"op": "aplicar_posicoes", "arquivo": "dados/pontos.npz"},
            {"op": "aplicar_posicoes", "arquivo": "dados/falta.npz"},
            {"op": "trocar_tampa_npz", "arquivo": "dados/tampa.npz"},
            {"op": "limpar", "arquivo": "dados/outro.npz"}]})
        self.gravar(self.imaginu / "dados/pontos.npz", [1, 2])
        self.gravar(self.imaginu / "dados/tampa.npz", [4])
        self.gravar(self.imaginu / "dados/outro.npz", 3)
        self.rodar("casos")
        self.assertEqual(self.ler("casos/boneco_v02/pontos.npz"), [1, 2])
        self.assertEqual(self.ler("casos/boneco_v02/tampa.npz"), [4])
        for nome in ("falta.npz", "outro.npz"):
            self.assertFalse((self.casos / "casos/boneco_v02" / nome).exists())

    def test_arquivos_copia_sem_mudar(self):
        pasta = self.imaginu / "modelos"
        nomes = ["saida/eudes47/eudes47_v06_121mm.stl", "saida/sololeving/sololeving_v174_120mm.glb",
                 "entrada/sololeving/model.obj", "entrada/sololeving/model.mtl",
                 "entrada/sololeving/diffuse_0.jpg",
                 "trabalho/eudes47/planos/oculos_C.npz",
                 "trabalho/sololeving/regioes/pontas_impressao.json",
                 "trabalho/sololeving/pecas/v216_logo70_mascara.png"]
        for n in nomes:
            (pasta / n).parent.mkdir(parents=True, exist_ok=True)
            (pasta / n).write_bytes(n.encode())
        self.assertIn("8 arquivos copiados", self.rodar("arquivos"))
        for n in nomes:
            self.assertEqual((self.casos / "arquivos" / Path(n).name).read_bytes(), n.encode())


class Versao(Base):
    def cubo(self, nome, lado=2.0):
        """Cubo com um canto na origem, seis quadrados virados para fora."""
        v = [(x, y, z) for z in (0, lado) for y in (0, lado) for x in (0, lado)]
        f = [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)]
        me = bpy.data.meshes.new(nome)
        me.from_pydata(v, [], f)
        ob = bpy.data.objects.new(nome, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob

    def imagem(self, nome, dados, guardada=False):
        arquivo = self.raiz / f"{nome}.png"
        arquivo.write_bytes(dados)
        img = bpy.data.images.load(str(arquivo))
        img.name, img.use_fake_user = nome, True
        if guardada:
            img.pack()
        return img

    def material(self, nome, *imagens):
        mat = bpy.data.materials.new(nome)
        nos, liga = mat.node_tree.nodes, mat.node_tree.links.new
        base = next(n for n in nos if n.type == "BSDF_PRINCIPLED").inputs["Base Color"]
        base.default_value = (0.5, 0.25, 0.125, 1)
        if imagens:
            # A imagem passa por outro nó antes de chegar na cor.
            meio = nos.new("ShaderNodeMixRGB")
            liga(meio.outputs[0], base)
            for entrada, img in zip(("Color1", "Color2"), imagens):
                no = nos.new("ShaderNodeTexImage")
                no.image = img
                liga(no.outputs["Color"], meio.inputs[entrada])
                liga(no.outputs["Alpha"], meio.inputs["Fac"])
        return mat

    def salvar(self, nome="v01_inicio"):
        bpy.ops.wm.save_as_mainfile(filepath=str(self.trabalho / f"{nome}.blend"), check_existing=False)

    def setUp(self):
        super().setUp()
        bpy.ops.wm.read_factory_settings(use_empty=True)

    def test_blend_tem_que_ser_um_so(self):
        self.recusa("esperava 1 .blend, achei 0", "versao", "boneco", "v01")
        for n in ("v01_a.blend", "v01_b.blend"):
            (self.trabalho / n).touch()
        self.recusa("achei 2", "versao", "boneco", "v01")

    def test_malha_matriz_e_medidas(self):
        corpo = self.cubo("Corpo")
        corpo.location = (1, 2, 3)
        corpo.modifiers.new("m", "SUBSURF")
        corpo.vertex_groups.new(name="mao")
        uv = corpo.data.uv_layers.new(name="mapa")
        cantos = np.arange(48, dtype=np.float32) / 48
        uv.uv.foreach_set("vector", cantos)
        self.cubo("Escondido").hide_viewport = True
        vazio = bpy.data.objects.new("Vazio", bpy.data.meshes.new("Vazio"))
        luz = bpy.data.objects.new("Luz", bpy.data.lights.new("Luz", "POINT"))
        for ob in (vazio, luz):
            bpy.context.scene.collection.objects.link(ob)
        self.salvar()
        # Sobra de uma conversão que parou no meio, e uma versão antiga pronta.
        for resto in ("boneco_v01.parcial/lixo", "boneco_v01/lixo"):
            self.gravar(self.casos / "versoes" / resto, 0)

        self.assertIn("boneco_v01: 3 objeto(s), 24 triângulos, 0 imagem(ns)",
                      self.rodar("versao", "boneco", "v01"))
        pasta = self.casos / "versoes/boneco_v01"
        self.assertEqual([p.name for p in pasta.parent.iterdir()], ["boneco_v01"])
        self.assertEqual({p.name for p in pasta.iterdir()}, {"versao.json", "0.bin", "1.bin", "2.bin"})

        d = self.ler("versoes/boneco_v01/versao.json")
        self.assertEqual((d["formato"], d["fora"], d["imagens"]), (2, ["Luz (LIGHT)"], []))
        self.assertEqual(d["origem"], "modelos/trabalho/boneco/v01_inicio.blend")
        c, escondido, vazio = d["objetos"]
        self.assertEqual([o["nome"] for o in d["objetos"]], ["Corpo", "Escondido", "Vazio"])
        self.assertEqual((c["vertices"], c["triangulos"], c["faces_no_blend"], c["uv"]), (8, 12, 6, "mapa"))
        self.assertEqual([l[3] for l in c["matriz"]], [1, 2, 3, 1])
        self.assertEqual((c["modificadores"], c["grupos_de_vertices"]), (["SUBSURF"], ["mao"]))
        self.assertIn("mapa", c["atributos"])
        self.assertEqual((c["visivel"], escondido["visivel"], escondido["uv"]), (True, False, None))
        self.assertEqual(c["conferencia"], {"minimo": [0, 0, 0], "maximo": [2, 2, 2], "area": 24, "volume": 8})
        self.assertEqual((vazio["vertices"], vazio["conferencia"]["minimo"]), (0, [0, 0, 0]))

        # Posição, triângulos, material e UV, na ordem que o motor lê.
        b = (pasta / "0.bin").read_bytes()
        self.assertEqual(len(b), 8 * 12 + 12 * 12 + 12 * 2 + 12 * 24)
        pos = np.frombuffer(b, "<f4", 24).reshape(-1, 3)
        tri = np.frombuffer(b, "<u4", 36, 96).reshape(-1, 3)
        self.assertEqual((pos.max(), tri.max()), (2, 7))
        x, y, z = (pos[tri[:, i]].astype(float) for i in range(3))
        self.assertAlmostEqual(np.einsum("ij,ij->i", x, np.cross(y, z)).sum() / 6, 8)
        lidos = np.frombuffer(b, "<f4", 72, 96 + 144 + 24)
        self.assertEqual(set(lidos), set(cantos))
        self.assertEqual((pasta / "1.bin").stat().st_size, 8 * 12 + 12 * 12 + 12 * 2)
        self.assertEqual((pasta / "2.bin").stat().st_size, 0)

    def test_materiais_e_imagens(self):
        azul, verde = png((0, 0, 255)), png((0, 255, 0), 4)
        a = self.imagem("azul", azul, guardada=True)
        v = self.imagem("verde", verde)
        self.imagem("azul de novo", azul)
        self.imagem("sumida", azul)
        ob = self.cubo("Corpo")
        for m in (self.material("lisa"), self.material("uma", a), self.material("duas", a, v), None):
            ob.data.materials.append(m)
        ob.data.polygons.foreach_set("material_index", [0, 1, 2, 3, 1, 1])
        self.salvar()
        (self.raiz / "sumida.png").unlink()
        (self.raiz / "azul.png").unlink()  # está dentro do .blend, não faz falta

        self.assertIn("4 imagem(ns)", self.rodar("versao", "boneco", "v01"))
        d = self.ler("versoes/boneco_v01/versao.json")
        lisa, uma, duas, nenhum = d["objetos"][0]["materiais"]
        self.assertEqual((lisa["nome"], lisa["cor"], lisa["imagem_cor"]), ("lisa", [0.5, 0.25, 0.125, 1], None))
        self.assertEqual((uma["imagem_cor"], uma["imagens"]), ("azul", ["azul"]))
        self.assertEqual((duas["imagem_cor"], duas["imagens"]), (None, ["azul", "verde"]))
        self.assertEqual(nenhum, {"nome": None, "cor": [1] * 4, "imagem_cor": None, "imagens": []})
        b = (self.casos / "versoes/boneco_v01/0.bin").read_bytes()
        usados = np.frombuffer(b, "<u2", 12, 8 * 12 + 12 * 12)
        self.assertEqual(np.bincount(usados).tolist(), [2, 6, 2, 2])

        arquivo = {n: f"{hashlib.sha256(b).hexdigest()}.png" for n, b in (("azul", azul), ("verde", verde))}
        i1, i2, falta, i3 = d["imagens"]
        self.assertEqual((i1["nome"], i1["arquivo"], i1["largura"], i1["cor"]), ("azul", arquivo["azul"], 2, "sRGB"))
        self.assertEqual((i2["nome"], i2["arquivo"]), ("azul de novo", arquivo["azul"]))
        self.assertEqual(falta["nome"], "sumida")
        self.assertIn("sumida.png", falta["falta"])
        self.assertEqual((i3["arquivo"], i3["altura"]), (arquivo["verde"], 4))
        # Bytes originais, e a repetida guardada uma vez só.
        guardadas = {p.name: p.read_bytes() for p in (self.casos / "imagens").iterdir()}
        self.assertEqual(guardadas, {arquivo["azul"]: azul, arquivo["verde"]: verde})

    def test_medir_usa_os_triangulos_do_motor(self):
        self.cubo("Corpo")
        self.salvar()
        self.rodar("versao", "boneco", "v01")
        (self.casos / "referencia").mkdir()
        py = self.imaginu / "ferramentas/py"
        py.mkdir(parents=True)
        # No lugar do módulo antigo, um que só anota o que recebeu.
        (py / "nucleo.py").write_text(
            "import bmesh, numpy as np\n"
            "def bmesh_de(ob, recalc_normais):\n"
            "    bm = bmesh.new(); bm.from_mesh(ob.data); return bm\n"
            "def cascas(me, bm):\n"
            "    return np.zeros(len(bm.verts)), np.zeros(len(bm.faces))\n"
            "def normais(me):\n"
            "    return np.array([v.normal for v in me.vertices])\n"
            "def espessuras(arvore, co, n, idx, v_casca, f_casca):\n"
            "    assert len(f_casca) == 12 and n.shape == co.shape == (8, 3)\n"
            "    return [arvore.ray_cast(co[i] - n[i] * 0.01, -n[i])[3] for i in idx]\n")
        self.addCleanup(sys.modules.pop, "nucleo", None)
        self.assertIn("boneco_v01 Corpo: 8 vértices", self.rodar("medir", "boneco_v01", "0"))
        t = np.fromfile(self.casos / "referencia/boneco_v01_0.mesmos_triangulos", "<f4")
        # De quina a quina do cubo de 2 mm.
        self.assertEqual(len(t), 8)
        self.assertTrue((abs(t - 12 ** 0.5) < 0.5).all(), t)


class Referencia(Base):
    def test_so_o_que_bate_com_a_versao(self):
        grande = 300_001
        for v, objetos in {
            "v01": [("a", 4), ("b", 5), ("c", 6), ("d", 6)],
            "v02": [("g", grande)],
            "v03": [("a", 4)],
            "v04": [("a", 4)],
        }.items():
            self.gravar(self.casos / f"versoes/boneco_{v}/versao.json",
                        {"objetos": [{"nome": n, "vertices": q} for n, q in objetos]})
        analise = self.trabalho / "analise"
        relatorio = {"perfil": "fdm", "rugosidade": [1], "objetos": [
            {"objeto": "a", "vertices": 4, "furos": 2},
            {"objeto": "b", "vertices": 99},
            {"objeto": "sumiu", "vertices": 4}]}
        self.gravar(analise / "v01_inicio/relatorio.json", relatorio)
        self.gravar(analise / "v02_furos/relatorio.json", {"perfil": "fdm", "objetos": []})
        self.gravar(analise / "v03_sem_cache/relatorio.json", relatorio)  # a v04 não tem análise

        medida = np.array([1, np.nan, 3, np.inf], "f4")
        (analise / "v01_inicio/_cache_analise.pkl").write_bytes(pickle.dumps({
            "a": {"espessura": medida},
            "outros": [{"espessura": np.ones(6, "f4")}, ({"espessura": "não é lista"},), 3]}))
        (analise / "v02_furos/_cache_analise.pkl").write_bytes(pickle.dumps(
            {"espessura": np.full(grande, 2, "f4")}))

        self.assertIn("3 versões com medidas antigas; 2 peças com espessura", self.rodar("referencia"))
        # Peça que mudou de tamanho ou sumiu não serve para comparar.
        self.assertEqual(self.ler("referencia/boneco_v01.json"),
                         {"perfil": "fdm", "objetos": relatorio["objetos"][:1], "rugosidade": [1]})
        nomes = {p.name for p in (self.casos / "referencia").iterdir()}
        self.assertEqual(nomes, {"boneco_v01.json", "boneco_v02.json", "boneco_v03.json",
                                 "boneco_v01_0.espessura", "boneco_v02_0.espessura"})
        t = np.fromfile(self.casos / "referencia/boneco_v01_0.espessura", "<f4")
        self.assertEqual(t.tolist(), [1, np.inf, 3, np.inf])
        # Na peça grande o antigo só mediu 300 mil; o resto fica marcado com -1.
        t = np.fromfile(self.casos / "referencia/boneco_v02_0.espessura", "<f4")
        self.assertEqual(((t == 2).sum(), (t == -1).sum()), (300_000, 1))


if __name__ == "__main__":
    unittest.main()
