"""Testes do plug-in de exemplo, sem o motor: um PLY de mentira entra e outro sai."""

import json
import math
import runpy
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

FONTE = Path(__file__).resolve().parents[2] / "plugins/inflar/inflar.py"
sys.path.insert(0, str(FONTE.parent))

import inflar  # noqa: E402


def chapa(n=9):
    """Quadrado de n × n vértices, de 1 em 1 mm, virado para cima."""
    pontos = [(float(x), float(y), 0.0) for y in range(n) for x in range(n)]
    faces = []
    for y in range(n - 1):
        for x in range(n - 1):
            a = y * n + x
            faces += [(a, a + 1, a + n + 1), (a, a + n + 1, a + n)]
    borda = [i for i, (x, y, _) in enumerate(pontos) if x in (0, n - 1) or y in (0, n - 1)]
    return pontos, faces, borda


def ply(pontos, faces, cor=False, uv=False):
    """O mesmo formato que o motor escreve."""
    texto = ["ply", "format binary_little_endian 1.0", "comment teste",
             f"element vertex {len(pontos)}", *(f"property float {e}" for e in "xyz")]
    if cor:
        texto += [f"property uchar {c}" for c in ("red", "green", "blue", "alpha")]
    texto += [f"element face {len(faces)}", "property list uchar int vertex_indices"]
    if uv:
        texto.append("property list uchar float texcoord")
    dados = "\n".join([*texto, "end_header", ""]).encode()
    for i, p in enumerate(pontos):
        dados += struct.pack("<3f", *p) + (bytes([i % 256, 2, 3, 255]) if cor else b"")
    for f in faces:
        dados += struct.pack("<B3i", 3, *f) + (struct.pack("<B6f", 6, *range(6)) if uv else b"")
    return dados


class Ply(unittest.TestCase):
    def test_le_com_e_sem_cor_e_textura(self):
        pontos, faces, _ = chapa(3)
        for cor in (False, True):
            for uv in (False, True):
                _, passo, p, f = inflar.abrir_ply(ply(pontos, faces, cor, uv))
                self.assertEqual((p, f), (pontos, faces))
                self.assertEqual(passo, 16 if cor else 12)

    def test_troca_so_a_posicao(self):
        pontos, faces, _ = chapa(3)
        dados = ply(pontos, faces, cor=True, uv=True)
        inicio, passo, _, _ = inflar.abrir_ply(dados)
        outros = [(x, y, 5.0) for x, y, _ in pontos]
        novo = inflar.trocar_pontos(dados, inicio, passo, outros)
        self.assertEqual(novo, ply(outros, faces, cor=True, uv=True))
        self.assertEqual(inflar.trocar_pontos(dados, inicio, passo, pontos), dados)


class Conta(unittest.TestCase):
    def test_normal_aponta_para_fora(self):
        pontos, faces, _ = chapa(3)
        for n in inflar.normais(pontos, faces):
            self.assertEqual(n, [0.0, 0.0, 1.0])
        # Vértice solto, sem face, não divide por zero.
        self.assertEqual(inflar.normais([(1, 1, 1)], []), [[0.0, 0.0, 0.0]])

    def test_distancia_anda_pelas_arestas_e_para_no_limite(self):
        pontos, faces, borda = chapa(9)
        longe = inflar.distancia_da_borda(pontos, faces, borda, 3.0)
        self.assertEqual(longe[4 * 9 + 1], 1.0)
        self.assertEqual(longe[4 * 9 + 2], 2.0)
        self.assertEqual(longe[4 * 9 + 4], 3.0, "o meio está a 4 mm, mas o limite é 3")
        self.assertTrue(all(longe[v] == 0 for v in borda))

    def test_borda_parada_e_meio_no_valor_pedido(self):
        pontos, faces, borda = chapa(9)
        for mm in (0.5, -0.5):
            novos = inflar.inflar(pontos, faces, borda, mm, 3.0)
            for v in borda:
                self.assertEqual(novos[v], pontos[v])
            self.assertAlmostEqual(novos[4 * 9 + 4][2], mm)
            # A 1 mm da borda: um terço do caminho na curva suave.
            t = 1 / 3
            self.assertAlmostEqual(novos[4 * 9 + 1][2], mm * t * t * (3 - 2 * t))
            maior = max(math.dist(a, b) for a, b in zip(pontos, novos))
            self.assertLessEqual(maior, abs(mm) + 1e-12)

    def test_peca_fechada_sem_borda_anda_inteira(self):
        pontos, faces, _ = chapa(3)
        novos = inflar.inflar(pontos, faces, [], 0.5, 3.0)
        self.assertEqual({z for _, _, z in novos}, {0.5})


class Programa(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="inflar-")
        self.addCleanup(temp.cleanup)
        self.pasta = Path(temp.name)
        self.pontos, self.faces, self.borda = chapa(9)
        (self.pasta / "recorte.ply").write_bytes(ply(self.pontos, self.faces))
        (self.pasta / "encaixe.json").write_text(json.dumps({"borda": self.borda}))

    def pedir(self, **parametros):
        (self.pasta / "pedido.json").write_text(json.dumps({"parametros": parametros}))

    def test_do_pedido_a_resposta(self):
        self.pedir(mm=0.4)
        with mock.patch.object(sys, "argv", ["inflar.py", str(self.pasta)]):
            runpy.run_path(str(FONTE), run_name="__main__")
        resposta = json.loads((self.pasta / "resposta.json").read_text())
        self.assertEqual(resposta["malha"], "novo.ply")
        self.assertEqual(resposta["texto"], "49 vértices livres")
        _, _, novos, faces = inflar.abrir_ply((self.pasta / "novo.ply").read_bytes())
        self.assertEqual(faces, self.faces)
        self.assertAlmostEqual(novos[4 * 9 + 4][2], 0.4, places=6)

    def test_mesma_entrada_mesma_saida(self):
        self.pedir(mm=-0.3, queda_mm=2)
        saidas = set()
        for _ in range(2):
            inflar.main(self.pasta)
            saidas.add((self.pasta / "novo.ply").read_bytes())
        self.assertEqual(len(saidas), 1)

    def test_pedido_sem_parametro_falha_sem_deixar_resposta(self):
        self.pedir()
        with self.assertRaises(KeyError):
            inflar.main(self.pasta)
        self.assertFalse((self.pasta / "resposta.json").exists())


class Ficha(unittest.TestCase):
    def test_ficha_completa_e_exemplo_dentro_dos_limites(self):
        ficha = json.loads((FONTE.parent / "plugin.json").read_text())
        self.assertEqual(ficha["nome"], FONTE.parent.name)
        for campo in ("versao", "licenca", "recebe", "devolve", "usa_gpu",
                      "custa_dinheiro", "manda_para_fora"):
            self.assertIn(campo, ficha)
        limites = ficha["parametros"]["properties"]["mm"]
        self.assertLessEqual(limites["minimum"], ficha["exemplo"]["mm"])
        self.assertLessEqual(ficha["exemplo"]["mm"], limites["maximum"])
        self.assertLessEqual(limites["maximum"], ficha["mudanca_max_mm"])


if __name__ == "__main__":
    unittest.main()
