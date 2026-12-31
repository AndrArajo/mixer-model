# Mixer Model

Motor 3D em Rust para medir, corrigir e preparar figuras para impressão 3D. Funciona
por linha de comando, sem Blender e sem placa de vídeo.

O motor não tem IA dentro: ele faz conta, confere e guarda versões. Foi pensado para ser
fácil de usar por uma pessoa, um script ou uma IA. O pedido é curto, a resposta tem até
10 linhas de números e, na dúvida, ele pergunta ou recusa em vez de adivinhar.

**Em construção.** Já dá para medir, desenhar, achar áreas, editar a malha, juntar e furar sólidos,
consertar, separar em peças com encaixe, versionar e preparar para o fatiador. Esculpir e pintar
chegam nas próximas etapas.

## O que já funciona

| Etapa | Situação |
|---|---|
| 0. Contêiner e casos de teste | pronta |
| 1. Malha e arquivos | pronta |
| 2. Medir e enxergar | pronta |
| 3. Versões, conferência e plug-ins | pronta |
| 4. Achar a área certa por nome e descrição | pronta |
| 5. Edição básica: tamanho, seleção, volume, corte, arrumação e modificadores | pronta |
| 6. Sólidos e conserto: booleana, furos, espessura e vãos | pronta |
| 7. Peças, encaixe e impressão, com a configuração de fora | pronta |
| 8, parte 1. Pedidos simples, lista de problemas e plug-in no plano | pronta |
| 8, parte 2, até a 15. Escrita curta, escultura, textura e uso no dia a dia | no [plano](PLANO.md) |

- **Arquivos:** lê `.mixer`, `.stl`, `.obj`, `.glb` e `.ply`; grava esses e `.3mf`. O
  `.mixer` é o formato próprio, que guarda tudo.
- **Medidas da malha:** furos, arestas ruins, cascas soltas e faces que se cruzam.
- **Medidas de impressão:** espessura da parede, balanço, apoio na mesa e equilíbrio, com
  perfis para bico de 0,2 e 0,4 mm.
- **Medidas de superfície:** aspereza, degrau em emenda, frestas e seção de um corte.
- **Imagens:** seis vistas ou close, em cinza ou com textura, corte para ver por dentro e
  mapas de espessura, problemas e diferença. Um ponto da imagem vira posição na figura.
- **Pedidos simples:** `pedir` com um verbo, a área e a medida: consertar, separar, unir, engrossar,
  alisar, mover, encaixar e preparar. O que faltar vem do perfil e aparece na resposta. Dá para simular
  antes, e o que não dá para fazer volta com as opções.
- **Lista de problemas:** cada defeito ganha um código (P1, P2...), com lugar, medida, causa provável e
  conserto. `consertar` arruma um, vários ou todos os seguros, e desfaz o que criar defeito novo.
- **Áreas em palavras:** a figura é dividida em partes, que ganham nome uma vez e valem em
  todas as versões. Depois é só pedir, como `camisa + costas - gola`. O motor responde o que
  pegou, o lado e o tamanho, e devolve opções quando o pedido serve para mais de um lugar.
- **Mudar o tamanho de uma área pelo nome:** `escalar` com `--area "mão direita"` muda só a mão, por
  fator ou pela medida final em mm. A borda fica presa no resto, sem degrau, e a resposta diz de
  quanto para quanto a área foi.
- **Editar a malha:** mais de 70 operações para mover, girar, inflar, espelhar, extrudar, chanfrar,
  dar espessura, cortar, subdividir, limpar, fechar buraco, suavizar e achatar.
  `decidir "o que você quer"` diz qual usar.
- **Sólidos:** unir, descontar e cortar a figura em duas, com pino de encaixe, mantendo textura e
  material. Só o lugar do corte muda; malha defeituosa é recusada.
- **Conserto:** fechar furo difícil com tampa que segue a curva, desfazer dobras, encher vão
  estreito, abrir ou fechar fresta e alisar vinco.
- **Espessura:** engrossar só onde a parede é fina, ou deixar a peça oca com parede certa.
- **Refazer a malha:** por volume, em quadradinhos de 0,25 mm, ou com menos triângulos.
- **Peças:** criar formas prontas, texto e tubo; duplicar, juntar, separar, alinhar, agrupar, travar e
  esconder; trazer peça de outro arquivo ou da `biblioteca`.
- **Modificadores:** repetir, espelhar, torcer, dobrar e outros ficam numa pilha que liga, desliga e
  muda de ordem, sem mexer na malha original.
- **Seleção à mão:** vértice, aresta ou face por clique, caixa, círculo, laço ou critério, guardada
  como grupo com peso.
- **Malha feita fora:** recebe de volta posições calculadas em `.npz` e a escultura feita no Blender.
- **Versões:** cada mudança vira `v01`, `v02`... Nenhuma é sobrescrita, e dá para desfazer,
  refazer e comparar.
- **Conferência automática:** se a mudança quebra a malha, afina a parede ou sai da área
  permitida, ela é desfeita e o motor diz por quê.
- **Separar em peças:** por altura, por área ou por plano, com pino solto ou fixo e a folga certa para
  cada tipo de encaixe.
- **Conferir o encaixe:** `pecas-conferir` mede a folga entre as peças e recusa apertado e frouxo;
  `montagem` simula cada peça entrando e saindo e diz onde ela bate.
- **Cupom de teste:** uma fatia do encaixe com três folgas numeradas, que imprime em minutos. A que
  servir vai para a sua configuração.
- **Antes de imprimir:** aviso de degrau em face quase deitada, de pino fino em pé e de altura que não
  fecha com a camada; imagem da primeira camada; e os cuidados do fatiador junto do 3MF. Superfície que
  se toca na mesma aresta, e que abriria no fatiador, se conserta com `desencostar`.
- **Logo:** `gravar_logo` refaz o traço da imagem na largura que o bico consegue.
- **Zona livre:** um espaço que nenhuma operação pode invadir, como "0,5 mm em volta dos óculos".
- **Dados para engenharia:** massa, centro de massa, inércia, apoio e contato entre as peças, para um
  plug-in fazer conta de queda ou de esforço.
- **Travas:** área aprovada ou editada à mão não muda sem ordem.
- **Plug-ins:** programas à parte, em qualquer linguagem. Eles só propõem; o motor confere
  e aplica. Podem acrescentar operação, pedido, detector de problema e validação de impressão. Veja o
  [guia](plugins/LEIA.md).

## Começar

Só precisa do Docker, em Linux ou WSL. O primeiro uso baixa e monta tudo, então demora e
pede internet; depois o motor roda sem rede.

```bash
git clone https://github.com/AndrArajo/mixer-model.git
cd mixer-model
./dev mixer
```

O último comando mostra a ajuda. Os arquivos que você usar precisam estar dentro da pasta
do projeto.

## Exemplo

Começar um trabalho com 120 mm de altura:

```bash
./dev mixer novo figura.stl --nome teste --altura 120
```

Ver os problemas, consertar os seguros e engrossar uma parte, simulando antes:

```bash
./dev mixer problemas teste
```

Para ler por programa, `problemas teste --json ARQ.json` traz em cada item `id` (P1, P2...), `codigo`
(não muda de uma versão para a outra do `mixer`), `valor`, `limite`, `onde` e `texto`. Todo
comando sai com 0 quando passa, 1 quando não passa e 2 em erro de uso ou de configuração.

```bash
./dev mixer consertar teste seguros
```

```bash
./dev mixer pedir teste engrossar "braço direito" ate=1.6 --simular
```

O que o pedido simples não cobre se faz com as operações. O plano é um JSON, aqui salvo como `plano.json`, e sempre diz a `zona`,
que é onde pode mexer:

```json
{
  "descricao": "aumentar 5%",
  "zona": "tudo",
  "operacoes": [{ "op": "escalar", "fator": 1.05 }]
}
```

```bash
./dev mixer corrigir teste plano.json
```

A resposta diz o que mudou, quanto, onde e o veredito:

```
escalar: 1105 vértices, até 6.00 mm em 0.0,0.0,126.0 (100% da altura); tamanho 126.0 × 126.0 × 126.0 mm
veredito: aceita (0.0 s)
v01 → v02, em trabalhos/teste/v02.mixer
```

Mudar só uma parte, pelo nome dela ou por uma descrição, com o tamanho final em mm:

```bash
./dev mixer corrigir teste --op '{"op":"escalar","fator":{"medida_mm":12}}' --area "mão direita"
```

Conferir a versão inteira e gravar os arquivos de impressão:

```bash
./dev mixer validar teste
```

```bash
./dev mixer exportar teste --formatos stl,3mf
```

## Configurar de fora

Impressora, material, folgas, regras e plug-ins ficam numa pasta sua, sem mexer neste repositório nem
recompilar. O motor procura a pasta em `--config PASTA`, na variável `MIXER_CONFIG` ou em `mixer/` na
pasta atual. Sem ela, valem os padrões.

| Arquivo | O que tem |
|---|---|
| `perfis.json` | impressora, bico, camada, material, brim, logo e configuração do fatiador |
| `encaixes.json` | folga por tipo de encaixe, pino e cupom |
| `regras.json` | cada regra, com limite e força: `impede`, `avisa` ou `desligada` |
| `pinceis.json` | os seus pincéis de esculpir, pelo nome, para a operação `traco` |
| `plugins/` | os seus plug-ins, inclusive para exportar do seu jeito |

Escreva só o que muda. Este `perfis.json` cria um material a partir do padrão:

```json
{
  "formato": 1,
  "padrao": "minha",
  "perfis": {
    "minha": { "herda": "fdm", "parede_min_mm": 1.0, "folgas": { "pino": 0.25 }, "material": { "nome": "PETG" } }
  }
}
```

```bash
./dev mixer --config ~/minha-pasta config
```

No perfil também cabem `mesa_mm`, o tamanho da mesa da impressora (`[220, 220, 250]`), que o `separar`
usa para propor cortes, e `jeitos`, que troca o modo de fazer um pedido pelo de um plug-in
(`{"consertar": "pasta.coisa"}`).

O comando mostra o que mudou e de onde veio cada valor; `config conferir` acha erro antes de usar. O
que o motor não conhece vai em `extra`: ele guarda e entrega ao plug-in e ao 3MF.

Para levar o motor a um projeto de peças sob medida, há um pedido pronto em
[PROMPT_GEOMETRIA.md](PROMPT_GEOMETRIA.md).

## Comandos mais usados

Todos começam com `./dev mixer`. Com `--help`, o comando mostra como se usa.

| Para | Comandos |
|---|---|
| Pedir | `pedir`, `problemas`, `consertar` |
| Versões | `novo`, `corrigir`, `fechar-local`, `ensaiar`, `sessao`, `desfazer`, `refazer`, `versoes`, `estado`, `descartar`, `exportar` |
| Julgar | `comparar`, `validar`, `revisar`, `criterio`, `travar`, `aceitar-zona`, `medida` |
| Configurar | `config` |
| Consultar | `ref`, `decidir`, `mapa`, `ver`, `diario`, `historico` |
| Medir | `info`, `analisar`, `pre-analisar`, `regiao`, `rugosidade`, `frestas`, `secao`, `degrau`, `ponto`, `regua` |
| Peças e impressão | `pecas-conferir`, `montagem`, `cupom`, `livre`, `imprimir`, `primeira`, `logo`, `pecas-campo` |
| Áreas em palavras | `area`, `etiquetas`, `partes`, `nomear`, `juntar`, `dividir` |
| Seleção à mão e peças prontas | `selecionar`, `biblioteca` |
| Imagem | `render`, `montar` |
| Arquivos | `importar`, `casos` |
| IA e plug-ins | `insumos`, `plugin` |

## Desenvolver

```bash
./dev rapido            # durante o trabalho: só o que mudou no Git, sem medir cobertura
./dev rapido decimar    # só os testes com esse nome; vale também arquivo ou pasta, como refazer ou area
./dev teste             # tudo, uma vez, antes de dizer que terminou
```

O `rapido` roda formatação, avisos do compilador e os testes unitários, e no fim diz o que não
rodou: ele não substitui o `teste`.

O `teste` roda formatação, avisos do compilador, testes, licenças das bibliotecas e os casos
reais, e diz quanto levou cada parte e quais foram os cinco testes mais lentos. Reprova se
algum arquivo tiver menos de 90% das linhas testadas; `./dev cobertura` mostra o que falta.
Os casos reais usam modelos de clientes, que não estão neste repositório: sem eles, essa
parte é pulada.

| Pasta | O que tem |
|---|---|
| `motor` | a biblioteca, com o código em pastas por assunto |
| `cli` | o comando `mixer`, também em pastas por assunto |
| `plugins` | guia e dois exemplos em Python: `inflar`, que muda a forma, e `tombar`, que dá nota |
| `testes` | testes unitários de tudo, nas mesmas pastas do código; em `scripts`, o que o `./dev` roda por dentro |
| `motor/tests` | testes com modelos reais |
| `fatiador` | o PrusaSlicer num contêiner próprio, só para conferir o que o motor exporta |
| `conversor` | lê `.blend` para criar casos de teste e gera a referência das formas; é o único lugar com Blender |

As operações de edição são comparadas com o Blender em 100 formas simples. `./dev referencia` refaz
essa referência.

As regras do projeto estão no [CLAUDE.md](CLAUDE.md), e as etapas e decisões no
[PLANO.md](PLANO.md). O desenho [ARQUITETURA.png](ARQUITETURA.png) mostra o plano completo
e foi feito antes do código.

## Licença

Ainda não definida. As bibliotecas usadas têm licença livre, conferida pelo `./dev teste`.
