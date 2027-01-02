---
name: medir-e-ver
description: Medir e desenhar no Mixer Model: defeitos, parede, balanço, seção, aspereza, distância e imagens. Use para responder como a figura está, comparar versões, gerar imagem de prova, corte, mapa ou vitrine; e para criar ou corrigir medida em `motor/src/medir` ou desenho em `motor/src/imagem`.
---

# Medir e ver

Número primeiro. Imagem só quando pedida, quando passou do limite, ou para a pessoa aprovar a aparência.

## Qual comando

| Pergunta | Comando |
|---|---|
| tamanho, peças, volume | `info` |
| furos, cascas, parede, balanço, apoio | `analisar` |
| o que está errado e como resolver | `problemas NOME` |
| um número de várias partes | `linha NOME 'mostrar nome, parede de partes onde parede < 1.2 até 5'` |
| aspereza, salto na emenda, vão, corte | `rugosidade`, `degrau`, `frestas`, `secao` |
| distância ou posição | `regua`, `ponto` |
| o que mudou | `comparar`, com `--imagem` |
| mostrar | `render`; para aprovar peça, `vitrine` |

## Ao responder
- Diga valor, unidade, limite e lugar. "Parede 0,62 mm no punho esquerdo; o mínimo é 0,8."
- Separe o que foi medido do que é estimativa, e diga o que não foi medido.
- Antes e depois usam a mesma câmera e a mesma luz. Olhe a imagem antes de mostrar.
- Olhe onde a mudança aconteceu, de perto: defeito pequeno some na figura inteira.
- Prova usa eudes47 e sololeving. Imagem de cliente não vai para o Git nem para serviço nenhum.

## Mudar o código
Medidas em `motor/src/medir/`, desenho em `motor/src/imagem/`, comandos em `cli/src/olhar/`.

- A medida não pode depender de como a superfície foi cortada em triângulos: teste a mesma forma com poucos e com muitos.
- Compare com forma de valor conhecido pela equação, inclusive logo abaixo e logo acima do limite.
- Mudou a conta? Rode `./dev mixer casos` antes e depois e mostre todo veredito que mudou.
- O limite não mora na medida: vem de `regras.json` e do perfil (skill `imprimir-e-regras`).
- Desenho novo: a imagem sai igual com qualquer número de núcleos.
