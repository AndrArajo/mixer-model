---
name: imprimir-e-regras
description: Preparar para a impressora e configurar regras no Mixer Model: perfil, material, folga, limite, exportação e fatiador. Use para dizer se uma figura pode ser impressa, ajustar `perfis.json`, `regras.json` ou `encaixes.json`, exportar STL ou 3MF, criar regra; e investigar aviso, impedimento ou número de impressão fixo no código.
---

# Imprimir e regras

## Do modelo ao arquivo
1. `mixer imprimir NOME` diz o que atrapalha, onde, e sugere o plano. `pedir NOME preparar` acerta altura, chão e os consertos seguros.
2. `mixer validar NOME` confere a versão inteira.
3. `mixer primeira ARQUIVO SAIDA.png` mostra a primeira camada e o que o brim tapa.
4. `mixer exportar NOME --formatos stl,3mf`. O que impede, impede: aceitar é decisão da pessoa, com motivo.
5. `./dev fatiar PASTA` abre no PrusaSlicer e reprova se ele avisar algo.

Pergunte bico, material e orientação quando mudarem o resultado. Ao dizer "pode imprimir", diga também o que não foi provado: folga real, suporte e resistência só a impressão mostra.

## Configuração
Vale a última que disser: motor, pasta de quem usa, trabalho, linha de comando. `mixer config` mostra cada valor e de onde veio; `mixer config conferir` acha erro.

| Arquivo | Guarda |
|---|---|
| `perfis.json` | impressora, bico, camada, material, mesa |
| `encaixes.json` | folga por tipo, pino, cupom |
| `regras.json` | medida, limite, área e força: `impede`, `avisa` ou `desligada` |
| `pinceis.json` | pincéis de esculpir |

Escreva só o que muda, com `herda`. Para um teste, `--ajustar perfis.fdm.parede_min_mm=1.5`. Os padrões ficam em `motor/padroes/`; a preferência de uma pessoa ou projeto vai na pasta dela, não ali.

## Mudar o código
Camadas em `motor/src/configuracao/`; medidas que uma regra pode usar em `motor/src/medir/regras.rs`; diagnóstico e entrega em `motor/src/versoes/imprimir.rs` e `exportar.rs`; comandos em `cli/src/impressao/`.

- **Nenhum número de impressão no código:** parede, folga, camada e material vêm da configuração.
- Regra nova usa medida que existe; se falta a medida, comece pela skill `medir-e-ver`.
- Todo problema traz código estável, lugar, valor, limite, causa provável e conserto.
- Mudou regra ou padrão: rode `./dev mixer casos` antes e depois e mostre todo veredito que mudou.
- Regra ou validador só de um projeto vai para a configuração ou um plug-in dele.
