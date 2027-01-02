---
name: encaixes-e-montagem
description: Peças que se encaixam no Mixer Model: separar em partes, pino, furo, rosca, baioneta, folga, zona livre, cupom e montagem. Use para dividir figura, conferir folga entre peças ou projeto inteiro, simular a montagem, escolher folga; e para mexer em `motor/src/montagem` ou investigar encaixe apertado, frouxo ou que bate.
---

# Encaixes e montagem

## Fazer

| Quero | Caminho |
|---|---|
| saber onde vale cortar | `pedir NOME separar`, sem área: só propõe |
| separar com tampa e pino | `pedir NOME separar "cabeça" encaixe=pinos` |
| pôr pinos em peças prontas | `pedir NOME encaixar pecas=corpo,cabeca` |
| medir a folga | `pecas-conferir`, com `--tipo` |
| saber se entra e sai | `montagem`, reto com `--passo` ou girando com `--giro` |
| julgar o projeto inteiro | `conferir-projeto ARQ.json` |
| descobrir a folga da impressora | `cupom`, depois `cupom serviu TIPO FOLGA` |
| proteger um espaço | `livre` |

## Cuidados
- **Folga é por lado ou no diâmetro?** Diga sempre qual. No motor, a de encaixe é por lado.
- A folga vem de `encaixes.json` ou do que a impressora da pessoa mostrou no cupom. Folga boa na conta não garante a peça impressa: isso só o cupom prova.
- Rosca se mede na fase certa, contra a contraparte de verdade. Baioneta se prova girando, nas duas pontas do curso.
- Aperto de propósito (negativo) só passa dentro da faixa do tipo. Não alargue a faixa para calar uma recusa.
- Peça de um lado só não prova encaixe. Faltando a contraparte, diga que não foi conferido.
- Pino que não cabe é recusado: use o tamanho que a recusa sugere, ou nenhum.

## Mudar o código
`motor/src/montagem/`: folga em `entre.rs`, fase da rosca em `fase.rs`, movimento em `caminho.rs`, corte e pinos em `corte.rs` e `propor.rs`, cupom em `cupom.rs`, projeto em `projeto.rs`, espaço reservado em `livre.rs`. Cortar e pôr pino: `motor/src/operacoes/entre_pecas/`. Comandos: `cli/src/impressao/pecas.rs` e `projeto.rs`.

- Teste apertado, certo e frouxo, cada um perto do limite, com folga conhecida pela equação.
- Depois de separar: as duas fechadas, volume somado igual ao de antes, folga pedida e caminho livre.
- Projeto que passa hoje não muda de veredito sem os números serem mostrados ao André.
