"""Testes do plug-in de exemplo de medida: o ângulo contra a conta de caderno."""

import json
import math
import runpy
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

FONTE = Path(__file__).resolve().parents[2] / "plugins/tombar/tombar.py"
sys.path.insert(0, str(FONTE.parent))

import tombar  # noqa: E402


def peca(nome="Figura", centro=(0, 0, 20), lado=10.0, z=0.0, fechada=True):
    m = lado / 2
    return {"nome": nome, "fechada": fechada, "centro_de_massa_mm": list(centro),
            "apoio": {"z_mm": z, "contorno_mm": [[-m, -m], [m, -m], [m, m], [-m, m]]}}


def corpo(*pecas):
    return {"figura": pecas[0], "apoio": pecas[0]["apoio"], "pecas": list(pecas)}


class Tombar(unittest.TestCase):
    def test_caixa_no_meio(self):
        r = tombar.responder({}, corpo(peca()))
        self.assertAlmostEqual(r["nota"], round(math.degrees(math.atan2(5, 20)), 1))
        self.assertEqual((r["unidade"], r["pior"]["peca"]), ("graus", "Figura"))
        self.assertIn("antes de tombar", r["texto"])

    def test_cai_para_o_lado_do_peso(self):
        r = tombar.responder({}, corpo(peca(centro=(3, 0, 20))))
        self.assertIn("para esquerda", r["texto"])
        self.assertEqual((r["nota"], r["pior"]["ponto"]), (5.7, [5, 0, 0]))
        r = tombar.responder({}, corpo(peca(centro=(0, -8, 20), fechada=False)))
        self.assertLess(r["nota"], 0)
        self.assertIn("já tomba sozinha para frente", r["texto"])
        self.assertIn("peça aberta", r["texto"])

    def test_uma_peca_so(self):
        figura = corpo(peca("Base"), peca("Topo", centro=(0, 0, 50), z=30))
        self.assertEqual(tombar.responder({}, figura)["pior"]["peca"], "Base")
        r = tombar.responder({"parametros": {"peca": "Topo"}}, figura)
        self.assertEqual((r["nota"], r["pior"]["peca"]), (14.0, "Topo"))
        self.assertIn("não há a peça", tombar.responder({"parametros": {"peca": "X"}}, figura)["erro"])

    def test_sem_apoio(self):
        p = peca()
        p["apoio"]["contorno_mm"] = [[0, 0]]
        self.assertIn("não para em pé", tombar.responder({}, corpo(p))["erro"])
        # Lado repetido no contorno não conta.
        p["apoio"]["contorno_mm"] = [[-5, -5], [5, -5], [5, -5], [5, 5], [-5, 5]]
        self.assertGreater(tombar.responder({}, corpo(p))["nota"], 10)

    def test_pelo_comando(self):
        with tempfile.TemporaryDirectory() as pasta:
            (Path(pasta) / "pedido.json").write_text("{}")
            (Path(pasta) / "fisica.json").write_text(json.dumps(corpo(peca())))
            with mock.patch.object(sys, "argv", ["tombar.py", pasta]):
                runpy.run_path(str(FONTE), run_name="__main__")
            self.assertEqual(json.loads((Path(pasta) / "resposta.json").read_text())["nota"], 14.0)


if __name__ == "__main__":
    unittest.main()
