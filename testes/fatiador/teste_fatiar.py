"""O teste do teste: o PrusaSlicer precisa aceitar um cubo fechado e reclamar do furado."""

import contextlib
import io
import json
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).parents[2] / "fatiador"))
import fatiar


def caixa(x0, y0, z0, x1, y1, z1):
    """Os 12 triângulos de uma caixa, virados para fora."""
    v = [(x, y, z) for z in (z0, z1) for y in (y0, y1) for x in (x0, x1)]
    faces = [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)]
    return [t for a, b, c, d in faces for t in ((v[a], v[b], v[c]), (v[a], v[c], v[d]))]


def stl(arquivo, triangulos):
    b = b"\0" * 80 + struct.pack("<I", len(triangulos))
    for t in triangulos:
        b += struct.pack("<12fH", 0, 0, 0, *[c for p in t for c in p], 0)
    arquivo.write_bytes(b)


def rodar(*args):
    tela = io.StringIO()
    with contextlib.redirect_stdout(tela):
        codigo = fatiar.main([str(a) for a in args])
    return codigo, tela.getvalue()


class Fatiar(unittest.TestCase):
    def setUp(self):
        p = tempfile.TemporaryDirectory()
        self.addCleanup(p.cleanup)
        self.pasta = Path(p.name)

    def test_fechado_passa_e_furado_avisa(self):
        cubo = caixa(0, 0, 0, 20, 20, 5)
        stl(self.pasta / "bom.stl", cubo)
        (self.pasta / "leia.txt").write_text("não é peça")
        codigo, tela = rodar(self.pasta)
        self.assertEqual((codigo, "sem aviso" in tela, "12 triângulos" in tela), (0, True, True))
        # Um cubo com um furo de propósito.
        stl(self.pasta / "furado.stl", cubo[:-1])
        codigo, tela = rodar(self.pasta)
        self.assertEqual(codigo, 1)
        self.assertIn("peça 1 consertada: 1 face(s) tiradas", tela)
        # E sem a tampa inteira, que ele não conserta.
        stl(self.pasta / "furado.stl", cubo[:2] + cubo[4:])
        _, tela = rodar(self.pasta / "furado.stl")
        self.assertIn("furado.stl: 1 peça(s), 10 triângulos: peça 1 aberta: 4 arestas", tela)

    def test_o_que_nao_abre_reprova(self):
        (self.pasta / "lixo.stl").write_text("nada")
        codigo, tela = rodar(self.pasta / "lixo.stl")
        self.assertEqual((codigo, "não abriu" in tela, "não fatiou" in tela), (1, True, True))
        with self.assertRaises(SystemExit):
            rodar(self.pasta / "nada.txt")

    def test_guarda_so_o_que_passou_e_so_enquanto_nada_muda(self):
        peca, lembra = self.pasta / "bom.stl", self.pasta / "lembra"
        cubo = caixa(0, 0, 0, 20, 20, 5)
        stl(peca, cubo)

        def vez(*mais):
            codigo, tela = rodar(peca, "--guardar", lembra, *mais)
            return codigo, "guardado:" in tela

        self.assertEqual([vez(), vez()], [(0, False), (0, True)])
        # Outra opção, outro fatiador e outra forma: fatia de novo.
        self.assertEqual(vez("--camada", "0.2"), (0, False))
        with mock.patch.object(fatiar, "versao", lambda: "outro"):
            self.assertEqual(vez(), (0, False))
        stl(peca, caixa(0, 0, 0, 20, 20, 6))
        self.assertEqual(vez(), (0, False))
        # Meia resposta não vale.
        for f in lembra.iterdir():
            f.write_text("[")
        self.assertEqual(vez(), (0, False))
        # O que reprova é refeito toda vez.
        quantos = len(list(lembra.iterdir()))
        stl(peca, cubo[:-1])
        self.assertEqual([vez(), vez()], [(1, False), (1, False)])
        self.assertEqual(len(list(lembra.iterdir())), quantos)

    def test_brim_por_dentro_tapa_o_furo(self):
        # Uma moldura de 20 mm com uma janela de 6 mm, e a prévia dela, a 0,5 mm por ponto.
        stl(self.pasta / "moldura.stl", caixa(0, 0, 0, 20, 7, 3) + caixa(0, 13, 0, 20, 20, 3)
            + caixa(0, 7, 0, 7, 13, 3) + caixa(13, 7, 0, 20, 13, 3))
        cheia, furada = "." + "#" * 40 + ".", "." + "#" * 14 + "o" * 12 + "#" * 14 + "."
        previa = {"lado_mm": 0.5, "origem": [-0.5, -0.5], "aberto_pct": 100.0,
                  "pontos": ["." * 42] + [cheia] * 14 + [furada] * 12 + [cheia] * 14 + ["." * 42]}
        (self.pasta / "p.json").write_text(json.dumps(previa))

        def fica(brim):
            _, tela = rodar(self.pasta / "moldura.stl", "--primeira", self.pasta / "p.json",
                            "--brim", brim)
            return int(tela.split("o fatiador deixa ")[1].split("%")[0])

        self.assertGreater(fica("no_brim"), 90)
        self.assertLess(fica("outer_and_inner"), 20)

    def test_peca_sem_rebaixo(self):
        self.assertEqual(fatiar.aberto({"lado_mm": 1, "origem": [0, 0], "pontos": ["##"]}, []), 100)


if __name__ == "__main__":
    unittest.main()
