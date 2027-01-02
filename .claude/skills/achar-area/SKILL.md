---
name: achar-area
description: Achar e conferir a área certa numa figura do Mixer Model. Use para montar pedido como `camisa + costas - gola`; dar nome a partes; escolher por clique, caixa, traço, vértice ou grupo; travar ou liberar área; entender recibo ou área ambígua; e investigar por que a operação pegou área a mais ou a errada.
---

# Achar a área

Área errada foi uma das maiores causas de versão jogada fora. Confira sempre antes de mudar.

## Como fazer
1. `mixer partes NOME` lista as partes; `mixer etiquetas NOME SAIDA.png` mostra o número ou o nome de cada uma na imagem.
2. `mixer nomear NOME "cabeça > cabelo" "PEDIDO"` dá nome, que vale em todas as versões.
3. `mixer area NOME "camisa + costas - gola"` devolve o recibo: o que pegou, de que lado e que tamanho. **Leia o recibo.** Se não é o que se queria, corrija o pedido, não a operação.
4. Sem nome que sirva: clique na imagem que o motor gravou, caixa, ponto e raio, ou `mixer selecionar` para vértice, aresta e face, com `--guardar GRUPO`.

- **Lado é o da figura**, que olha para -Y: a direita dela fica em -X.
- Pedido que serve para mais de um lugar volta com opções. Mostre à pessoa; não escolha por ela.
- `mixer travar` protege área aprovada; `mixer aceitar-zona` libera. Só com ordem da pessoa.
- Diga o que espera, como `em "lâmina" (1 pedaço, até 30 mm): ...`: o motor recusa se pegar outra coisa.

## Mudar o código
Tudo em `motor/src/area/`: divisão em `partes.rs`, nomes em `mapa.rs`, leitura do pedido em `leitor.rs` e `frase.rs`, busca em `busca.rs`, recibo em `recibo.rs`, seleção em `selecao.rs`, o que se pode mexer em `zona.rs` e `travadas.rs`. Comandos em `cli/src/areas/`.

- Na dúvida, pergunta ou recusa. Nunca adivinha a área.
- Área com nome tem de ser achada de novo depois que a malha muda: teste numa versão refeita ou decimada.
- Área travada fica igual bit a bit, por qualquer operação.
- Prove na eudes47 e na sololeving; figura simples não mostra os erros daqui.
