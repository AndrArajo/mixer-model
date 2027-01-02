---
name: peca-por-formula
description: Peça técnica por fórmula no Mixer Model: medidas com nome, contas e passos. Use para criar base, tampa, adaptador, rosca, furo, texto ou contorno com `construir`; trocar medida; juntar com a figura; liberar a casca com encaixe exato; e mexer em `motor/src/formula` ou investigar medida, passo ou peça mista que deu errado.
---

# Peça por fórmula

A peça guarda a receita, não os triângulos. Eles só saem na hora de juntar, conferir ou exportar. A geometria em si (rosca, folga, canto) está na skill `modelagem-3d`.

## Fazer

| Quero | Pedido |
|---|---|
| peça nova, ou parte numa que existe | `construir` |
| trabalho novo, sem arquivo | `mixer novo --nome N`, e depois `construir` |
| mudar uma medida | `trocar peca=base medida=diametro valor=70` |
| guardar o objeto real, que muda junto e não se imprime | `construir ... contraparte_de=base` |
| esculpir a casca e manter encaixe exato | `esculpir peca=base exato=pinos,furos` |
| sulco, relevo ou pintura na pele da figura | `contornar` |
| várias formas de uma vez | operação `peca_formula`, com `passos` |

Campos em `mixer ref VERBO`.

- **Dê nome ao que pode mudar** e ligue uma medida à outra por conta: `"tubo + 2 * folga(pino)"`. Folga vem de `folga(tipo)`, nunca de número solto.
- **Medida que falta:** pergunte. Medida tirada da peça real só vira confirmada (`confirmar`) quando a pessoa disser.
- **Texto:** `altura` é o corpo da fonte; `altura_letra`, a altura do que se vê.
- **Encaixe de `folga(tipo)`** tem de existir em `encaixes.json`; `rosca`, por exemplo, não vem nos padrões.
- **Furo e rebaixo** passam um pouco da face que atravessam; faces no mesmo plano deixam lasca.
- **Depois de trocar,** confira o que mais mudou: parede que afinou, furo com `altura` que deixou de atravessar. Furo sem `altura`, `texto="{aro:.1f}"` e `contraparte_de` acompanham sozinhos.
- Prove o encaixe com `pecas-conferir` contra a outra peça, não só olhando a medida.

## Mudar o código

`motor/src/formula/`: tipos em `mod.rs`, medidas e contas em `contas.rs`, malha em `gerar.rs`, formas em `formas.rs`, `contorno.rs`, `rosca.rs` e `letras.rs`, troca em `mudar.rs`, casca e parte exata em `mista.rs` e `guarda.rs`. Pedidos em `motor/src/pedido/por_formula.rs`; operações em `motor/src/operacoes/solido/por_formula.rs`.

- Peça guardada por versão antiga abre e dá a mesma malha. Campo novo é opcional e, ausente, vale o de antes.
- Um pedido só, em passos ou pelo arquivo: mesma malha e mesmo veredito.
- O erro da curva cai sempre para o lado da folga.
- O teste compara com a equação da forma, não com o número que o programa deu.
- Trocar a medida e voltar devolve os mesmos bits.
- Formato de CAD (STEP) não entra no motor: a fórmula sai em `insumos` e um plug-in converte.
