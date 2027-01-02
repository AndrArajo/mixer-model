# Escrita curta: rascunho para o André escolher (8.56)

Já funcionam ler e escrever a linha (parte 1), perguntar (parte 2) e o terminal com treino (parte 3); o resto ainda não. É o desenho da linha, tirado de necessidades que aconteceram de verdade nas figuras e nas peças técnicas. As fontes, com arquivo e linha, ficam em `trabalhos/necessidades_reais_fontes.md`, fora do Git.

## O que aconteceu de verdade

Foram lidos os registros de comandos, os diários e 412 planos diferentes. O dado mais limpo é o motivo escrito de cada uma das **94 versões descartadas** (71 de figura e 23 de peça):

| Causa | Vezes | A linguagem ajudaria? |
|---|---|---|
| Textura e pintura | 21 | Não. Falta a operação no motor (etapa 11) |
| A operação estragou a malha | 20 | Não. Quem resolve é a conferência, que já recusa malha aberta ou cruzada |
| Pegou área a mais ou a área errada | 12 | **Sim** |
| Valor errado, refeito com outro | 9 | **Sim** |
| Parede fina ou lasca em peça técnica | 8 | Só para achar. O conserto é na fórmula (etapa 8B) |
| Encaixe, zona livre ou montagem | 6 | Só para achar |
| Técnica ou programa de fora | 6 | Não |
| Etapa intermediária | 5 | Pouco: vários passos numa linha evitam algumas |
| Gosto | 3 | Não. Só ajuda a ver as opções lado a lado |
| Medida presa a outra, ou ao original | 2 | **Sim** |
| Leitura ou corte errado | 2 | Não |

Ou seja, a linguagem ataca direto 23 das 94, e ajuda a achar mais 14 antes. As outras 57 pedem motor, textura ou decisão de gente. A classificação é minha, pelo motivo escrito.

## As necessidades

| Nº | O que se queria | Como foi | Vezes | Situação |
|---|---|---|---|---|
| 1 | Achar o valor certo | Um pedido por valor. Na nuca da eudes47, 6 opções em duas rodadas. Num furo da sololeving, 5 versões seguidas mudando a medida e o jeito, uma delas com 27 min de conta | 9 versões descartadas | **Falta na linguagem** |
| 2 | Mexer só no lugar pedido | A área pegou mais: o corpo inteiro em vez de uma lâmina; 179 mil pedaços em vez de uma aba | 12 versões descartadas | Já no plano (8.21, 8.28) |
| 3 | Conferir encaixe, zona livre e parede da peça | Um script junta tudo a cada versão | 49 conferências, 16 com bloqueio | Já no plano, em parte (8.27, 8.46). Falta o verbo |
| 4 | Exportar com problemas já aceitos | A lista inteira é aceita de novo a cada entrega, mesmo igual à anterior (11, 11, 10 e 11 itens em quatro seguidas) | 11 entregas | **Falta na linguagem** |
| 5 | Passar um pedaço solto para outra peça | Coordenada escrita à mão. Uma versão perdida porque o ponto caiu na peça vizinha | 9 versões | **Falta na linguagem.** A operação existe |
| 6 | Ligar um pedaço solto ao corpo | 16 cilindros com os dois pontos calculados por script. Três não ligaram | 5 versões | **Falta operação:** achar os dois pontos |
| 7 | Corrigir a figura do começo e refazer os passos seguintes | Um plano novo com 49 formas e 8 transferências, repetindo cerca de 20 versões | 2 vezes | **Falta na linguagem** |
| 8 | Imprimir o encaixe com várias folgas | Um script por rodada, com número gravado | 27 jogos de teste | Folga: já existe no motor, falta o verbo. Outra medida da peça: falta a fórmula (8B) |
| 9 | Uma medida que não pode mudar | Mudar uma cota mexeu na distância entre dois furos. Em outra, o gancho saiu 2 mm mais curto que o original | 2 versões descartadas | **Falta na linguagem:** regra de distância |
| 10 | Repartir a entrega em impressões | Mudança em arquivo de configuração | 3 vezes | Já no plano (8.22, `entrega`) |
| 11 | Logo maior e mais fundo | Script e troca da tampa | 2 versões | Já dá: `gravar_logo` existe |
| 12 | Uma orelha igual à outra | Plano do espelho calculado à mão | 4 versões, contando a limpeza | Já no plano (8.59) |
| 13 | Óculos mais grossos | Três valores recusados neste motor; no outro projeto, enchimento por script e três versões | 3 pedidos e 3 versões | Plano B já no plano (8.30). Encher por trás: falta operação |

**Onde não ajudaria:** desenhar a peça (49 scripts, 5.123 linhas: é a etapa 8B e o CAD), esculpir rosto por imagem, pintar, e escolher por gosto.

**Peso das coordenadas:** 242 dos 412 planos têm ponto ou centro escrito à mão, e 144 usam arquivo feito por script. Área com nome é onde a linha mais simplifica.

## Ideias, em ordem

Ordem pelo número de vezes e pelo trabalho poupado. Custo: P pequeno, M médio, G grande.

| Nº | Ideia | Exemplo | Vezes | Poupa | Custo | Risco | Recomendo |
|---|---|---|---|---|---|---|---|
| 1 | Ensaiar vários valores de uma vez | `simular em "cabelo": alisar vezes={5 \| 10 \| 20}` | 9 descartadas | 3 a 6 pedidos viram 1 | M | Cada valor leva o seu tempo. Até 12, e só com `simular` | **Sim** |
| 2 | Dizer o que se espera e travar o resto | `em "lâmina" (1 pedaço, até 30 mm): ...` e `travar "rosto" porque "aprovado"` | 12 descartadas | até 1 versão por erro | P | Só protege se for escrito. O recibo mostra a área mesmo sem isso | **Sim** |
| 3 | Conferir numa linha | `conferir encaixe de "adaptador" com "lente" tipo=rosca`, `conferir montagem`, `conferir tudo` | 49 conferências | de 2 a 5 por versão | M | `tudo` demora na figura inteira | **Sim** |
| 4 | Aceite que continua valendo | `aceitar P3, P7 porque "vai com suporte"` | 11 entregas | 1 lista por entrega | M | Esconder piora. Volta a perguntar se o problema aumentar, mudar de lugar ou for novo | **Sim** |
| 5 | Passar um pedaço para outra peça | `em "lâmina do meio": passar para=Figura.base` | 9 versões | a coordenada à mão | P | Pegar o corpo: a espera (ideia 2) barra | **Sim** |
| 6 | Vários passos e áreas numa versão só | `em "camisa": alisar vezes=5; em "casaco": engrossar ate=1.2` | 193 dos 412 planos (47%) | 1 ou mais por tarefa | P | Um passo recusado derruba todos. A resposta diz qual | **Sim** |
| 7 | Refazer passos sobre outra versão | `refazer passos de v02 até v05 sobre v01` | 2, mas de uns 20 passos | dezenas de pedidos | M | Área que mudou. Para no passo que não couber e pergunta | **Sim** |
| 8 | Consertar problemas por filtro | `consertar problemas onde tipo = "parede" e peça = "Figura.base"` | 31 paredes finas na eudes47 e 81 na sololeving | dezenas viram 2 | M | Mexer em muito lugar. Sem `simular`, mostra a lista e pergunta | **Sim** |
| 9 | Ligar pedaço solto | `em "fio solto": ligar a="Figura.base" diametro=0.8` | 5 versões, 16 ligações | o script inteiro | M | É operação nova, e não só escrita. Sem ligação dos dois lados, recusa | **Sim**, por último |
| 10 | Cupom de folga | `cupom rosca folga={0.15 \| 0.20 \| 0.25}` | 27 jogos | 1 script por rodada | P | Só varia a folga. Outra medida espera a 8B | **Sim** |
| 11 | Regra de distância | `distância entre "furo de cima" e "furo de baixo" = 31.9 ± 0.1` | 2 descartadas | 1 versão por erro | M | Achar o meio do furo em malha | **Sim**, no arquivo |
| 12 | Ver, comparar, voltar e exportar | `ver "óculos" de frente`, `comparar v01 com v03`, `ir para v03`, `exportar stl` | dia a dia | 1 cada | P | As travas de hoje continuam | **Sim** |
| 13 | Motivo e perfil na linha | `... usando perfil=petg porque "ficou áspera"` | 411 dos 412 planos têm descrição | 1 anotação | P | Nenhum. Sem isto o plano não vai e volta sem perda | **Sim** |
| 14 | Escolher vendo as opções lado a lado | `simular em "cabelo": alisar vezes={5 \| 10 \| 20} com imagem`, depois `escolher 2` | 252 ensaios e 312 imagens montadas nas duas figuras | montar a imagem e repetir o pedido | M | Imagem gasta token: só sai quando pedida | **Sim**, junto da 1 |
| 15 | Trazer só um pedaço de outra versão | `em "queixo": como em v120` | 5 versões da sololeving, 2 delas só de cor | um script por vez | M | A emenda em volta. Se a superfície mudou demais, recusa. A cor espera a etapa 11 | **Sim** |
| 16 | Área pelo clique na imagem | `em clique 350,420 de "frente.png": alisar` | 39 pontos diferentes procurados à mão | 2 pedidos viram 1 | P | Clicar na parte errada: o recibo diz qual pegou | **Sim** |
| 17 | Achar em que versão o defeito nasceu | `onde nasceu P7` | 3 casos no diário | medir versão por versão | M | Demora: mede várias versões. Estava como "fica para depois" no plano | **Sim** |
| 18 | Deitar a peça na mesa em palavras | `deitar "Figura.base" com "fundo" na mesa` | 2 versões | a direção em números | P | Nenhum novo: a operação `mesa` já existe | **Sim** |
| 19 | Contar o que aconteceu na impressora | `não serviu rosca folga=0.20 porque "travou"` ou `serviu rosca folga=0.25` | 4 retornos: duas roscas, um pino que caiu e um logo que não apareceu | refazer a conta e lembrar na próxima peça | P | Um teste só pode enganar: vale para aquele perfil e material, e mostra de onde veio. O `cupom serviu` já existe; falta o "não serviu" | **Sim** |
| 20 | Exportar mais leve sem criar versão | `exportar stl ate=800000 triângulos` | 4 versões da sololeving só para isso; na eudes47, uma parada 11 mil triângulos acima do limite | 1 ou 2 versões por entrega | M | Perder detalhe ou abrir furo, como já aconteceu. Confere o arquivo leve antes de gravar, com limite em mm | **Sim** |
| 21 | Medir distância e diâmetro soltos | `mostrar distância de "mão direita" até "casaco"` | não contado | pouco | M | Mais de um sentido | Depois |
| 22 | Rodar um arquivo com várias linhas | `linha NOME --arquivo pedidos.txt` | não registrado | pouco | P | Script escondido. A ideia 7 e o arquivo da figura resolvem | Depois |
| 23 | Apontar para o pedido anterior (`em isso`) | | não registrado | pouco | P | Seleção escondida, que a 8.3 proíbe | Não |
| 24 | Dois nomes para o mesmo verbo | | não registrado | nada | P | O plano pede um jeito só | Não |

**Recomendação:** entram as de 1 a 20. A 9 é operação nova: fica para o fim da etapa ou sai, se você quiser fechar antes.

## O que já estava no plano também entra

As ideias acima se somam a estas, que você já tinha pedido:

| Item | Como se escreve |
|---|---|
| 8.59 Olhos, orelhas ou mãos iguais | `em "olho direito": igual a "olho esquerdo"` |
| 8.59 Aumentar uma parte | `em "mão direita": aumentar 10%` |
| 8.60 Área que faltou um trecho | `em "capa, crescer 3 mm": alisar` |
| 8.58 Medir numa parte e usar na outra | `em "braço esquerdo": engrossar ate=parede de "braço direito"` |
| 8.57 Juntar condições e fazer contas | `em partes onde parede < 0.8 e não em "rosto": engrossar` |
| 8.30 Plano B | `engrossar ate=1.6 senão ate=1.2 senão perguntar` |
| 8.61 Fazer mesmo com a recusa | `engrossar ate=1.2 aceitando parede "é só enfeite"` |
| 8.62 Ponto exato | `em ponto 10,5,30: mover z=0.5` |
| 8.65 Corte inclinado | `em "cabeça": separar` |
| 8.55 e 8.63 Imagem no pedido | `em "capa": engrossar ate=1.6 com imagem` |

Qualquer operação do motor, e o que vier de plug-in, também se escreve na linha com o nome dela.

**Sobre os olhos:** o motor de hoje copia só a forma (`espelhar_regiao`). Na sololeving, os olhos são quase só pintura, então igualar a forma muda pouco: falta copiar a cor junto. Na eudes47, que não tem cor, os olhos ficam atrás dos óculos e ainda não têm nome no mapa. Nada disso foi testado.

## Como se escreve

```
[simular] em ÁREA [onde CONDIÇÃO] [(ESPERA)]: AÇÃO [; AÇÃO] [; em OUTRA ÁREA: AÇÃO] [FINAIS]
[simular] AÇÃO SEM ÁREA [FINAIS]
mostrar COLUNAS de LISTA [onde CONDIÇÃO] [por COLUNA] [em ordem de COLUNA] [até N]
conferir | aceitar | travar | cupom | ver | comparar | onde nasceu | escolher | deitar | serviu | não serviu
ir para | desfazer | refazer | exportar | chamar
```

| Pedaço | O que pode ser |
|---|---|
| ÁREA | `"palavras"`, como hoje no `mixer area`; `tudo`; `partes`, junto com `onde`; `bola 10,5,30 raio 7`; `caixa -60,-60,74 até 60,80,130`; `ponto 10,5,30`; `clique 350,420 de "frente.png"`; `A3` |
| CONDIÇÃO | `parede < 0.8`, `entre 0.8 e 1.2`, `é um de "mão", "pé"`, com `não`, `e`, `ou` e parênteses |
| ESPERA | `(1 pedaço, até 40 mm)` |
| AÇÃO | verbo e valores: `engrossar ate=1.6`. Plano B: `engrossar ate=1.6 senão ate=1.2 senão perguntar` |
| AÇÃO SEM ÁREA | a que já diz em que mexe: `consertar P1 P3`, `unir pecas=...`, `encaixar pecas=...`, `preparar` |
| FINAIS | `aceitando parede "motivo"`, `usando perfil=petg`, `porque "motivo"`, `com imagem`, nesta ordem |
| LISTA | `partes`, `peças`, `problemas`, `versões` |

1. **Aspas são sempre área, nome ou texto.** Dentro delas vale a escrita de áreas de hoje, e `e` junta: `"camisa e calça"`. Fora delas, `e` restringe.
2. **Decimal com ponto.** Vírgula separa itens. Quem escreve `ate=1,2` recebe a correção `ate=1.2`.
3. **Ponto e vírgula separa passos.** A linha inteira é uma versão: ou passa tudo ou nada muda.
4. **Sem `em`, não mexe.** A figura inteira só com `em tudo`.
5. **Campos com o nome de hoje,** os do `mixer ref`. Maiúscula e acento não importam nas palavras da linha.
6. **As operações também entram:** `em "manga": suavizar iteracoes=5`. Se o nome é também de um pedido, vale o pedido; para a operação, `operação engrossar minimo_mm=1.2`.
7. **Valor complicado entra como JSON,** entre chaves ou colchetes. É o que garante a volta sem perda dos planos antigos.
8. **`simular` nunca grava.** `{a | b | c}` só vale com ele e no `cupom`.
9. **Os pedaços combinam com liberdade.** Os exemplos deste arquivo não são frases fixas: qualquer ÁREA, com qualquer CONDIÇÃO e ESPERA, aceita qualquer AÇÃO e os FINAIS. O que vale num verbo vale nos outros, também nos de plug-in. Combinação que não faz sentido é recusada com o motivo e o que caberia ali. Os testes montam combinações sozinhos, e não só as dos exemplos.
10. **"Qual versão" é um pedaço só da gramática.** Hoje é `v03`; a etapa 19 poderá aceitar também nome de caminho e marca, sem mudar o resto da escrita. A linha não tem regra própria de como voltar: chama as funções de `motor/src/versoes`, num lugar só.

**O que se pode perguntar de uma parte:** `parede` (a comum dela, em mm), `menor_parede` (a dos 5% mais finos), `area` (mm²), `largura`, `fundo`, `altura` (mm), `furos` e `pedacos` (contagem), `nome`, `peca`, `lado` (texto), `parte` (o número), `diametro` (só do que é redondo), `x`, `y`, `z` (o meio, em mm), e `em "ÁREA"`.

**Detalhes da parte 1:** o `em` vale para as ações seguintes, até outro `em` ou `sem área:`. `região "nome"` é a área guardada. Os outros campos de um plano antigo vão em `guardando {...}`, no fim.

### Perguntar (parte 2)

`mostrar` só responde: não cria versão e vai sozinho na linha.

```
mostrar parte, nome, parede de partes onde parede < 3 em ordem de parede até 5
mostrar contar, menor parede, somar area de partes por nome
mostrar codigo, texto de problemas onde impede = "sim"
mostrar "mão direita"
mostrar a.nome, b.nome, folga de partes a com partes b onde a par de b
```

- **Listas:** `partes`, `peças`, `problemas`, `versões`, uma `"ÁREA"`, ou duas listas lado a lado, `a com b`.
- **Contas nas colunas:** `contar`, `somar`, `menor`, `maior`, `média`. Com `por COLUNA`, uma linha para cada grupo.
- **Entre duas partes:** `a encosta em b`, `a perto de b até 2 mm`, `a par de b` (direita e esquerda), `a na mesma peça de b`, e mais condições com `e`.
- **Juntar listas:** `(partes onde A) unir (partes onde B)`, `cruzar` (só o que está nas duas) e `tirar`. Valem também no `em ...:`.
- **Quantas linhas:** 8, ou o que o `até` disser. A resposta conta quantas ficaram de fora.
- **Medida de outra área:** `engrossar ate=parede de "braço direito" + 0.2`. Pode ser `menor`, `maior`, `média` ou `típica`. É lida antes de mexer, e o recibo mostra o valor.

### Terminal e treino (parte 3)

```
./dev mixer linha NOME              abre o terminal na figura
./dev mixer linha --treino          o boneco, numa cópia que some no fim
./dev mixer linha --treino NOME     uma cópia do trabalho; vale também o arquivo de uma figura
```

- **Cada linha vale na hora**, mas fica no rascunho. `gravar [rótulo]` cria a versão. Quem sai sem gravar acha o rascunho na próxima vez.
- **Tab** mostra o que pode vir depois: áreas da figura, ações, campos e valores. **Seta para cima** repete a linha. Ctrl-C limpa a linha, e Ctrl-D sai.
- **Número:** quando o motor fica em dúvida, recusa ou acha uma palavra errada, cada saída que já é um pedido pronto ganha um número. Digitar `1` escolhe. O que depende de decisão, como "uma área menor", aparece sem número.
- **Comandos:** `desfazer` e `refazer` (a linha inteira, mesmo com várias ações), `imagem`, `json`, `nomes`, `ajuda AÇÃO`, `onde`, `info`, `sair`.
- **Palavra errada:** `em capa: engrosar at=1.2` volta com `quis dizer: em "capa": engrossar ate=1.2`. Só sugere; não faz sozinho.
- **Treino:** grava em `trabalhos/treinos/DATA.txt` o que foi digitado, a resposta e, no começo, a lista do que não foi entendido.

### Mais ações e as ordens (parte 4)

```
em "olho direito": igual a "olho esquerdo" com cor
em "mão direita": aumentar 10%                aumentar 0.5mm
em "capa": como em v02                         só essa área volta a ser como era na v02
em vértice 1234 de v03: ir para 10,5,30        em ponto 10,5,30: mover z=0.5
em "cabeça": separar                           separar direcao=0,-0.3,1 ponto=0,20,74
em "lâmina": passar para=Figura.base           o pedaço muda de peça
em "fio solto": ligar a=Figura diametro=0.8    prende com um cilindro fino
deitar "Figura.base" com "fundo" na mesa       que lado vai para a mesa da impressora
em "capa": engrossar ate=1.6 senão ate=1.2 senão perguntar
em "capa": engrossar ate=1.2 aceitando parede "é só enfeite"
simular em "capa": engrossar ate={1.2 | 1.6}   compara, e `escolher 2` fica com um
consertar problemas onde tipo = "furo"         mostra a lista antes
nomear "capa" = "capa + parte 12"              corrige o nome para as próximas vezes
```

- **`A3`:** `ver "ÁREA"` e `mixer area` dão um código para a área. Depois, `em A3: ...` usa a mesma, sem escrever de novo. Se ela mudou desde então, o motor recusa.
- **O que ficou de fora:** quando uma parte sem nome está ao lado da área e parece dela, o recibo avisa e traz a linha pronta para incluir.
- **`aceitando parede`** cria uma versão marcada como forçada e aceita, com o mesmo motivo, os problemas de parede das peças que o pedido mudou, como o `aceitar P3`: o `exportar` libera, e o motivo sai no diário e, no 3MF, nos cuidados. Vale nessa versão e nas que saem dela. Se a parede piorar, volta a travar. Peça que não cai, cruzamento, malha aberta, encaixe sem confirmar e parede de outra peça continuam travando. Área travada e mexer fora da área nunca passam.
- **`igual a`** acha o espelho sozinho. Leva só a forma; a cor vai com `com cor`. Áreas diferentes demais são recusadas.
- **`com imagem`** mostra antes e depois, com um close quando a mudança é pequena, e em cores quando a cor muda. `sem sombra` tira a sombra.
- **Ordens:** `ver`, `comparar v01 com v03`, `conferir tudo`, `aceitar`, `travar`, `zona livre`, `cupom`, `serviu`, `onde nasceu`, `chamar`, `exportar`, `ir para v03`. No terminal, `ajuda ordens` mostra um exemplo de cada.

### Peça por fórmula (etapa 8B)

```
construir peca=base forma=cilindro diametro=60 altura=4
construir peca=base parte=pinos forma=cilindro diametro=5 altura=4 x=20 z=4 vezes=3
construir peca=base parte=furo forma=furo diametro="pinos_diametro + 2 * folga(pino)" altura=4
construir peca=Figura parte=base forma=cilindro diametro=60 altura=4 z=-3
trocar peca=base medida=diametro valor=70                      `simular` antes mostra em mm o que muda
trocar medidas={"diametro": 70, "altura": 5}
esculpir peca=base exato=pinos,furo,apoio                      o resto se alisa; `exato=nada` larga a fórmula
em "olho direito": contornar marca=sulco comprimento=8 altura=4 largura=0.8 profundidade=0.4
em "olho direito": contornar marca=relevo comprimento=8 altura=4 largura=0.8 profundidade=0.4 espelhar="olho esquerdo"
trocar medida=contorno_largura valor=1
construir peca=base parte=passagem forma=furo diametro=3 x=10                  sem `altura`, atravessa e continua atravessando
construir peca=base parte=numero forma=texto faz=tirar texto="{diametro:.1f}" altura_letra=5 espessura=0.6 y=-15 z="altura - 0.5"
construir peca=eixo contraparte_de=base forma=cilindro diametro=pinos_diametro altura=8 x=20 z=8
em "base": mover x=5                                           peça vale como área, mesmo a que acabou de nascer
```

- **Do zero:** `mixer novo --nome NOME [--perfil P]`, sem arquivo, começa sem peça nenhuma; a primeira vem do `construir`.
- **Formas:** caixa, cilindro, furo, cone, esfera, anel, rosca (`rosca=M10x1`) e texto. Contorno, tubo e peça de vários passos vão em `passos=[...]`, com as medidas em `medidas={...}`.
- **Medida:** cada número ganha nome. A parte põe o dela na frente, como `pinos_diametro`. No lugar do número cabe uma conta com `+ - * /`, outra medida e `folga(TIPO)`.
- **Origem da medida:** `medidas={"aro": {"valor": 25.5, "fonte": "pesquisa", "encaixe": true}}`. A fonte é `medida`, `foto`, `pesquisa` ou `estimada`. Medida de encaixe sem confirmar trava o `exportar`; depois de medir na peça de verdade, `trocar peca=base confirmar=aro`. `mixer medida NOME` lista as do trabalho e as das peças; `--todas`, sem corte.
- **Furo:** sem `altura`, atravessa a peça para os dois lados. Com `canto` ou `chanfro`, diga a altura.
- **Texto:** `altura` é o corpo da fonte, e o número sai com uns 3/4 dela. `altura_letra` é a altura do que se vê, de baixo até em cima: com o mesmo valor, "25.5" e "gol" têm corpos diferentes. Diga um dos dois.
- **Medida dentro do texto:** `{aro}`, `{aro:.1f}` (de 0 a 6 casas, metade para cima) ou uma conta, `{aro + 2 * folga(pino):.2f}`. Muda junto com a medida. A chave de verdade é `{{` e `}}`. Cabem 60 letras, já com o número. Texto com letras separadas, como peça, pede `soltas=sim`.
- **Dentro de `passos`** valem os nomes da linha: `largura`, `fundo` e `altura` na caixa, `topo` no cone, `rosca` e `altura` na rosca, e `x`, `y`, `z`, `vezes`. Os de antes (`lados`, `diametro_topo`, `norma`, `comprimento`, `posicao`) continuam. No anel, `tubo` em `passos` é o raio do tubo; na linha é a grossura.
- **`trocar` sem `peca`:** com o mesmo valor em todas as peças, muda todas; com valores diferentes, pergunta em qual.
- **Contraparte:** o objeto real em que a peça encaixa. As medidas da peça valem nela pelo nome, e as dela levam o nome dela (`eixo_altura`). Trocar a medida na peça muda as duas numa versão só. Ela não vai para a impressora nem conta como defeito. No `projeto.json`, `{"trabalho": "../base", "peca": "eixo"}` entra no lugar de `{"stl": ...}`, com `versao` se não for a atual.
- **Parede fina, pedaço solto e peça que fecha** se conferem igual num pedido só, em passos separados e ao trocar medida.
- **Peça que já existe:** com `parte=`, a figura ou a peça recebe só aquela parte. Trocar a medida refaz a partir da figura sem ela: não sobra marca.
- **Esculpir:** alisar ou mover pontos de uma peça por fórmula é recusado até alguém dizer o que fica exato.
- **`contornar`:** `marca` é `sulco`, `relevo` ou `pintura`. Curva própria vai em `curva={...}`, e linha que não fecha leva `aberta`. Não cabe na área ou a pele dobra demais: recusa e diz onde.

### Arquivo da figura (parte 5)

`figura.txt` fica na pasta do trabalho e diz como a figura precisa ficar, e não o que fazer. O motor mede, mostra o que falta e faz só isso. Rodar de novo não muda nada.

```
usa resina                                     um modelo da casa: a figura escreve só o que muda

medidas:
  parede_min = 0.8 mm, medida, confirmada      um nome para o número; vale nas regras e nas linhas

regras:
  furos = 0
  parede >= parede_min em "capa", >= 1.2 desejável
  folga entre "cabelo" e "óculos" >= 0.5
  "chapéu" encosta em "cabeça"
  "olho direito" igual a "olho esquerdo" com cor
  "base" alinhado com "corpo" em x
  altura >= 20 em "base": escalar fator=1.1    a ação que você quer para aquela regra
  não mexer em "rosto"
  tirar parede em "pé"                         deixa de valer uma regra do modelo da casa

limites:
  mover até 2 mm
  volume até 5%
  só em "capa", "base"
  tentativas 10
  tempo 5 min
  perguntar separar, encaixar

entrega:
  arquivos stl, 3mf
  bico 0.4 mm
  altura 180 mm
  peças 3
  conferir problemas, medidas, montagem
```

| Comando | No terminal | O que faz |
|---|---|---|
| `mixer figura NOME --novo` | | começa um arquivo, com exemplos |
| `mixer figura NOME` | `conferir figura` | só mede e diz o que falta |
| `mixer figura NOME --fazer` | `cumprir figura` | faz o que falta, grava uma versão e, se passou tudo, exporta uma vez |
| `mixer figura NOME --completo` | | o arquivo inteiro, com o que veio do modelo da casa |

- **Obrigatória e desejável:** sem escrever, é obrigatória. A desejável o motor tenta; se não der, diz onde e quanto faltou.
- **Conflito:** duas obrigatórias que não cabem juntas viram pergunta. O motor não escolhe por você.
- **Limite:** o passo que passa dele volta, e a resposta diz qual limite foi.
- **`exportar`** recusa enquanto uma obrigatória não passar. A versão guarda o arquivo que valia nela: mudar o modelo da casa não mexe na entrega antiga.
- **Modelo da casa:** fica em `mixer/figuras/NOME.txt`, na pasta de configuração.
- **O que não entra:** sequência em que a ordem importa. Isso continua na linha ou no plano.

## Dez exemplos

Os casos são reais; o nome das áreas é o que se escreveria hoje.

**Figuras**

```
1. simular em "cabeça > óculos": engrossar ate=1.6 senão ate=1.4 senão ate=1.2
2. simular em "acima de {9 | 12 | 16 | 20 | 26} mm": separar nome=Figura.cima encaixe=nenhum folga=0.3
3. em "lâmina do meio" (1 pedaço, até 180 mm²): passar para=Figura.base; conferir montagem
4. refazer passos de v02 até v05 sobre v01
5. aceitar problemas onde tipo = "apoio" porque "vai inclinada, com suporte"
```

O 1 é da eudes47: foram três pedidos. O 2 é da sololeving: cinco alturas de corte. O 3 e o 4 são da separação em peças da sololeving. O 5 é a entrega da eudes47.

**Peças técnicas**

```
6. conferir encaixe de "adaptador" com "lente" tipo=rosca eixo=0,0,1
7. cupom rosca folga={0.15 | 0.20 | 0.25}
8. zona livre "tampa" em caixa -20,-30,0 até 20,-25,40 distancia=0.5
9. mostrar peça, menor parede, folga de peças onde parede < 0.8
```

```
10. arquivo da peça
medidas:
  furos = 31.9 ± 0.1, paquímetro, confirmada
  tubo = 4.0, da internet, não confirmada
regras:
  parede >= 0.8 obrigatória, >= 1.2 desejável
  folga entre "suporte" e "conector" entre 0.08 e 0.3
  distância entre "furo de cima" e "furo de baixo" = furos
  zona livre "tampa" >= 0.5
entrega:
  stl, 3mf; perfil petg; camada 0.12
```

O 10 é o bloqueio que apareceu mais nas peças: parede (13 das 16 conferências com bloqueio), encaixe (7) e zona livre (3). A medida não confirmada vira aviso antes de exportar.

O número 2, com uma altura só, em JSON é o pedido que já existe:

```json
{"pedido": "separar", "em": "acima de 12 mm", "nome": "Figura.cima", "encaixe": "nenhum", "folga": 0.3}
```

Vários passos pedem um campo novo, `passos`, só acrescentado. Os planos de hoje continuam iguais.
