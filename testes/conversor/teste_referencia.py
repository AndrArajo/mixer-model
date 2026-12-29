"""A referência do Blender guardada nos testes é a que o script faz hoje.

Quem compara o motor com ela é testes/motor/operacoes/blender.rs.
"""

import json
import runpy
import unittest
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
GUARDADA = RAIZ / "testes/motor/operacoes/blender.json"


def diferencas(a, b, onde=""):
    """Onde dois casos diferem. O último dígito pode mudar de uma máquina para outra."""
    if isinstance(a, dict) and isinstance(b, dict) and a.keys() == b.keys():
        return [d for k in a for d in diferencas(a[k], b[k], f"{onde}.{k}")]
    if isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        return [d for i, (x, y) in enumerate(zip(a, b)) for d in diferencas(x, y, f"{onde}[{i}]")]
    numeros = all(isinstance(x, (int, float)) and not isinstance(x, bool) for x in (a, b))
    igual = abs(a - b) <= 2e-4 * max(1, abs(a)) if numeros else a == b
    return [] if igual else [f"{onde}: {str(a)[:60]} != {str(b)[:60]}"]


class Referencia(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.m = runpy.run_path(str(RAIZ / "conversor/referencia_blender.py"))
        cls.casos = cls.m["tudo"]()

    def test_a_guardada_e_a_de_hoje(self):
        novos = json.loads(self.m["escrever"](self.casos))
        velhos = json.loads(GUARDADA.read_text())
        self.assertEqual([c["nome"] for c in novos], [c["nome"] for c in velhos])
        errados = {c["nome"]: diferencas(v, c)[:3] for v, c in zip(velhos, novos)}
        self.assertEqual({k: v for k, v in errados.items() if v}, {},
                         "refaça com ./dev referencia e rode ./dev teste")

    def test_so_ha_forma_simples(self):
        """Modelo de cliente nunca entra aqui: tudo é pequeno e feito pelo script."""
        self.assertLess(GUARDADA.stat().st_size, 1_000_000)
        for c in self.casos:
            for p in c["antes"] + c.get("depois", []):
                self.assertLess(len(p["p"]), 3000, c["nome"])

    def test_a_folga_e_a_combinada(self):
        self.assertEqual({c["tolerancia"] for c in self.casos} - {0.001, 0.05}, set())


if __name__ == "__main__":
    unittest.main()
