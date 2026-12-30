"""Testes do plug-in de exemplo de fórmula, sem o motor: uma fórmula entra e outra sai."""

import json
import runpy
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

FONTE = Path(__file__).resolve().parents[2] / "plugins/chanfrar/chanfrar.py"
sys.path.insert(0, str(FONTE.parent))

import chanfrar  # noqa: E402


def base():
    return {"medidas": {"d": 20}, "passos": [
        {"nome": "corpo", "forma": {"tipo": "cilindro", "diametro": "d", "altura": 5, "canto_topo": 1}},
        {"nome": "bola", "forma": {"tipo": "esfera", "raio": 3}}]}


class Chanfrar(unittest.TestCase):
    def test_vira_medida_com_nome(self):
        f = chanfrar.chanfrar(base(), 1.5)
        self.assertEqual(f["medidas"], {"d": 20, "chanfro": 1.5})
        self.assertEqual(f["passos"][0]["forma"],
                         {"tipo": "cilindro", "diametro": "d", "altura": 5, "chanfro_topo": "chanfro"})

    def test_recusa_a_parte_errada(self):
        with self.assertRaisesRegex(ValueError, "não há a parte pino. Há: corpo, bola"):
            chanfrar.chanfrar(base(), 1, "pino")
        with self.assertRaisesRegex(ValueError, "esfera não leva chanfro"):
            chanfrar.chanfrar(base(), 1, "bola")

    def rodar(self, parametros):
        with tempfile.TemporaryDirectory() as p:
            p = Path(p)
            (p / "pedido.json").write_text(json.dumps({"parametros": parametros}))
            (p / "formula.json").write_text(json.dumps({"formula": base()}))
            with mock.patch.object(sys, "argv", ["chanfrar.py", str(p)]):
                runpy.run_path(str(FONTE), run_name="__main__")
            r = json.loads((p / "resposta.json").read_text())
            nova = p / "nova.json"
            return r, json.loads(nova.read_text()) if nova.exists() else None

    def test_do_comeco_ao_fim(self):
        r, nova = self.rodar({"mm": 2, "parte": "corpo"})
        self.assertEqual((r, nova["medidas"]["chanfro"]), ({"formula": "nova.json"}, 2))
        r, nova = self.rodar({"mm": 2, "parte": "bola"})
        self.assertIn("não leva chanfro", r["erro"])
        self.assertIsNone(nova)


if __name__ == "__main__":
    unittest.main()
