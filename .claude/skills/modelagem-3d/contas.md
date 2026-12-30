# Contas de geometria

Tudo em mm e radianos, salvo quando está escrito graus. São fórmulas de geometria elementar; o código diz como o motor as usa.

## Arco em lados retos

`n` lados numa volta de raio `r`, com erro máximo `e`:

| Caso | Erro | Lados |
|---|---|---|
| Pontos em cima do círculo (material) | `r · (1 − cos(π/n))`, para dentro | `n ≥ π / acos(1 − e/r)` |
| Lados tangentes (furo) | `r · (1/cos(π/n) − 1)`, para fora | `n ≥ π / acos(r / (r + e))` |

- Conta rápida: `n ≈ π · √(r / (2e))`. Raio 10 com erro 0,01 pede 71 lados; o motor arredonda para 72.
- Cilindro de Ø60 com 32 lados erra 0,14 mm, perto de uma folga inteira.
- No caso tangente, os cantos ficam em `r / cos(π/n)`.
- Numa volta inteira o motor usa múltiplo de quatro, para a largura sair certa em X e em Y.
- Volume do cilindro de `n` lados com pontos no círculo: `(n/2) · r² · sen(2π/n) · h`. Use este no teste quando a tolerância for apertada; `π r² h` é o limite.

Esfera tem erro nos dois sentidos, volta e altura: confira no meio das faces, não só no das arestas.

## Contorno plano

- Área com sinal: `½ Σ (xᵢ · yᵢ₊₁ − xᵢ₊₁ · yᵢ)`. Positiva é anti-horário.
- Recuar um contorno em `d`: num canto de ângulo interno `θ`, o ponto anda `d / sen(θ/2)` pela bissetriz. Canto agudo dispara; limite ou recuse.
- Arco convexo recuado em `d` fica com raio `r − d`. Se `d ≥ r`, ele some.
- Canto de raio `c` num ângulo interno `θ`: a tangência fica a `c / tan(θ/2)` da quina. Dois cantos no mesmo lado precisam caber nele somados. Em 90°, é o próprio `c`.
- Parede inclinada `α` graus: recuo na altura `h` é `h · tan(α)`.
- Arco por três pontos: não existe se eles estão alinhados. Compare a distância do ponto do meio até a corda com uma tolerância em mm.

## Sólido

- Volume: `⅙ Σ a · (b × c)`. Subtraia antes um ponto perto da peça: longe da origem, os termos grandes se cancelam e perdem casas.
- Malha fechada: cada aresta tem duas faces, uma em cada sentido.
- Euler: `V − E + F = 2 · (cascas − alças)`, valendo para superfície fechada em que cada vértice tem uma volta só de faces. Um furo passante soma uma alça; é bom para provar que o furo atravessou.
- Vão fechado por dentro é casca com volume negativo; não é defeito de sentido.
- Escala `s` por igual: comprimento `s`, área `s²`, volume `s³`. A parede também encolhe: confira depois.
- Normal com escala desigual: use a inversa transposta da matriz, e normalize.
- Determinante negativo é espelho: inverta o sentido dos triângulos.

## Folga

- Folga por lado `f`: `furo = pino + 2f` no diâmetro.
- Face inclinada: andar `d` numa direção abre só `d · |cos β|` entre as faces, com `β` entre a direção e a normal.
- Rosca de 60°: folga radial `f` abre só `f / 2` entre os flancos. Descer ou subir `a` no eixo abre `a · cos 30° ≈ 0,87a`. Por isso a fase importa ao medir macho com fêmea.

## Rosca métrica, perfil básico

- `H = (√3/2) · P ≈ 0,8660 P`
- Altura do filete: `⅝ H ≈ 0,5413 P` (é o `FILETE` de `formula/rosca.rs`)
- Diâmetro menor: `D − 1,0825 P`; diâmetro médio: `D − 0,6495 P`
- Ângulo da hélice no diâmetro médio `d₂`: `atan(P / (π d₂))`
- As medidas de cada norma estão em `motor/padroes/roscas.json`, com a fonte. Não as escreva de memória: confira na norma e anote de onde veio.

## Precisão

Distância entre dois `f32` vizinhos; o arredondamento é até metade disto:

| Coordenada perto de | Passo do `f32` |
|---|---|
| 1 mm | 0,00000012 mm |
| 100 mm | 0,0000076 mm |
| 250 mm | 0,000015 mm (de 256 em diante, 0,000031) |
| 1000 mm | 0,000061 mm |

- O STL binário guarda `f32`: dois pontos mais perto que isso viram um só, ou se cruzam, ao gravar.
- Ângulo entre vetores: `atan2(|a × b|, a · b)`. O `acos` do produto perde casas perto de 0° e de 180°.
- Tolerância de ângulo muda de efeito com o tamanho: a 100 mm, 0,01° já anda 0,017 mm. Prefira tolerância em mm.
- Não compare pontos por igualdade depois de girar. Dentro da fórmula eles vão para uma grade fixa (`levar`, em `formula/gerar.rs`).
