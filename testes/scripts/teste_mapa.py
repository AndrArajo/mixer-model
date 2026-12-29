"""Testes do gerador do MAPA.md, num projeto de mentira."""

import contextlib
import io
import runpy
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mapa  # noqa: E402

ARQUIVOS = {
    "cli/src/main.rs": '''//! Comando `mixer`.
pub const COMANDOS: &[Comando] = comandos! {
    "versões" {
        "novo ENTRADA", "começa", trabalho::novo;
        "travar NOME", "não muda mais", |a, _| combinado::travar(a);
        "sessao NOME", "vários", |a, _| {
            trabalho::sessao(a, io::stdin())
        };
    }
    "medir" {
        "info ALVO", "resumo", info;
    }
};
"fora da tabela", "não entra", trabalho::nada;
''',
    "cli/src/trabalho.rs": "//! Cria e muda\n//! versões. Esta frase não entra.\n",
    "cli/src/versoes/mod.rs": "//! O trabalho.\n",
    "cli/src/versoes/combinado.rs": "//! Travas.\n",
    "motor/src/lib.rs": "//! Raiz.\n",
    "motor/src/operacoes/mod.rs": "//! As operações.\n",
    "motor/src/operacoes/registro.rs": "//! A lista.\nconst NOME: &'static str = $nome;\n",
    "motor/src/operacoes/escalar.rs": "//! Muda o tamanho.\nconst NOME: &'static str = \"escalar\";\n",
    "motor/src/operacoes/mover.rs": '//! Gira.\noperacao! {\n    Girar: "girar", "diz";\n}\noperacao! {\n    Puxar: "puxar",\n}\n',
    "motor/src/area/mod.rs": "//! Onde mexer.\n",
    "motor/src/area/cor.rs": "//! Cor.\nconst NOME: &'static str = \"nao_e_operacao\";\n",
    "testes/motor/cor.rs": "",
    "testes/motor/area/mod.rs": "",
    "testes/motor/area/lado.rs": "",
}


class Mapa(unittest.TestCase):
    def setUp(self):
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.raiz = Path(pasta.name)
        for nome, texto in ARQUIVOS.items():
            self.grava(nome, texto)
        troca = mock.patch.object(mapa, "RAIZ", self.raiz)
        troca.start()
        self.addCleanup(troca.stop)

    def grava(self, nome, texto):
        arquivo = self.raiz / nome
        arquivo.parent.mkdir(parents=True, exist_ok=True)
        arquivo.write_text(texto)

    def roda(self, *args):
        saida = io.StringIO()
        with contextlib.redirect_stdout(saida):
            mapa.principal(list(args))
        return saida.getvalue()

    def test_comando_fica_no_arquivo_que_o_faz(self):
        t = mapa.mapa()
        self.assertIn("- `trabalho.rs`: Cria e muda versões. Comandos: `novo`, `sessao`.\n", t)
        self.assertIn("- `main.rs`: Comando `mixer`. Comandos: `info`.\n", t)
        self.assertIn("- `versoes/combinado.rs`: Travas. Comandos: `travar`.\n", t)
        self.assertNotIn("fora", t)

    def test_operacao_vale_nos_dois_jeitos_de_declarar(self):
        t = mapa.mapa()
        self.assertIn("- `escalar.rs`: Muda o tamanho. Operações: `escalar`.\n", t)
        self.assertIn("- `mover.rs`: Gira. Operações: `girar`, `puxar`.\n", t)
        self.assertIn("- `registro.rs`: A lista.\n", t)
        self.assertNotIn("nao_e_operacao", t)

    def test_pastas_em_ordem_com_a_frase_delas(self):
        t = mapa.mapa()
        self.assertIn("## `motor/src/area`\n\nOnde mexer.\n", t)
        self.assertLess(t.index("motor/src/area"), t.index("motor/src/operacoes"))
        self.assertIn("- `testes/motor`: cor\n", t)
        self.assertIn("- `testes/motor/area`: lado\n", t)

    def test_arquivo_sem_frase_e_recusado(self):
        for texto in ("", "use x;\n", "//!\n//! Tarde demais.\n"):
            self.grava("motor/src/area/novo.rs", texto)
            with self.assertRaisesRegex(SystemExit, "motor/src/area/novo.rs: falta"):
                mapa.mapa()

    def test_mapa_velho_ou_ausente_reprova(self):
        with self.assertRaisesRegex(SystemExit, "velho"):
            self.roda("--conferir")
        self.assertIn("caracteres", self.roda())
        self.assertIn("em dia", self.roda("--conferir"))
        self.grava("motor/src/area/novo.rs", "//! Novo.\n")
        with self.assertRaisesRegex(SystemExit, "velho"):
            self.roda("--conferir")

    def test_pelo_comando(self):
        # A cópia mora no projeto de mentira, então é nele que ela escreve.
        self.grava("ferramenta/scripts/mapa.py", Path(mapa.__file__).read_text())
        copia = str(self.raiz / "ferramenta/scripts/mapa.py")
        with mock.patch.object(sys, "argv", [copia]), contextlib.redirect_stdout(io.StringIO()):
            runpy.run_path(copia, run_name="__main__")
        self.assertEqual((self.raiz / "MAPA.md").read_text(), mapa.mapa())


if __name__ == "__main__":
    unittest.main()
