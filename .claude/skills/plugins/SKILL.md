---
name: plugins
description: Plug-ins e insumos do Mixer Model: programas à parte que só propõem e o motor confere. Use para decidir se algo é do motor ou plug-in; criar, testar ou rodar plug-in de operação, pedido, detector, validador, medida, alvo ou arquivo; montar insumos para IA ou CAD; e mexer em `motor/src/externo`.
---

# Plug-ins

O guia completo, com ficha e formatos, é `plugins/LEIA.md`. Leia a parte do tipo que for usar.

## Motor ou plug-in?
O motor dá insumos e padrões; não faz tudo. Pergunte: **outro projeto usaria isto igual?**

| Resposta | Vai para |
|---|---|
| sim, e é conta de geometria | motor |
| é número, limite ou gosto | configuração |
| é acabamento ou regra de um projeto | plug-in, ou o próprio projeto |
| usa IA, placa de vídeo, rede ou programa pesado | plug-in, sempre |
| depende de código GPL | programa à parte; nada copiado para o motor |

## Fazer um
1. Comece do exemplo mais perto em `plugins/`: `inflar` (muda forma), `tombar` (dá nota), `chanfrar` (devolve fórmula).
2. Se der, seja do tipo que devolve um **plano** com operações do motor: herda limite, trava e conferência sem repetir nada.
3. Na ficha, diga a verdade em `usa_gpu`, `custa_dinheiro` e `manda_para_fora`, e ponha tempo e mudança máxima.
4. `mixer plugin testar NOME`, depois `mixer plugin rodar NOME TRABALHO --area "ÁREA"`.
5. Plug-in de outro projeto mora na pasta de configuração ou no repositório dele, não aqui.

- `--autorizar fora` e `--autorizar dinheiro` só com ordem da pessoa, e valem para aquela vez. Modelo de cliente não sai da máquina.
- `mixer insumos` entrega a área em malha, vistas, mapas, física e fórmula, com o encaixe para trazer de volta.

## Mudar o código
`motor/src/externo/`: ficha em `ficha.rs`, execução em `plugin.rs`, detector e validador em `examinador.rs`, pacote em `insumos.rs`, física em `esforco.rs`. Comandos em `cli/src/fora/`.

- O que vem de fora é proposta: passa pela mesma zona, trava e conferência das operações da casa.
- Programa que trava, demora, responde errado ou some vira erro com saída, sem mudar a figura.
- Sem plug-in nenhum, tudo do motor continua igual.
- A ficha antiga continua valendo; campo novo é opcional.
