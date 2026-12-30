# Plug-ins

Um plug-in é um programa à parte, em qualquer linguagem. Ele só propõe: quem confere
e aplica é o motor, com a mesma zona, trava e conferência das operações dele. Sem
esta pasta, o motor funciona igual.

Cada plug-in é uma pasta com `plugin.json` e o programa. Exemplos prontos: `inflar/` (muda a forma),
`tombar/` (dá nota) e `chanfrar/` (devolve fórmula).

## Ficha (`plugin.json`)

| Campo | O que é |
|---|---|
| `nome`, `versao`, `licenca`, `descricao` | o nome é o da pasta |
| `tipo` | `operacao` (muda forma ou cor), `alvo` (diz para onde chegar), `medida` (dá nota), `arquivo` (lê ou grava um formato), `pedido`, `detector` ou `validador` (veja "Acrescentar ao motor") |
| `comando` | programa e argumentos; a pasta do pedido vai no fim |
| `recebe` | `recorte`, `textura`, `vistas`, `mapas`, `fisica`, `formula` |
| `devolve` | `forma`, `triangulos`, `cor`; vazio nos tipos que não são `operacao` |
| `usa_gpu`, `custa_dinheiro`, `manda_para_fora` | `true` ou `false`, sem padrão |
| `tempo_limite_s`, `mudanca_max_mm` | passou, é encerrado ou recusado |
| `parametros`, `exemplo` | esquema JSON com os limites, e valores para o teste |
| `le`, `grava` | extensões, só no tipo `arquivo` |
| `serve_para`, `exige` | palavras para o `decidir` achar, e o que precisa ser verdade antes (opcionais) |
| `oferece` | lista, quando a pasta faz mais de uma coisa (opcional) |

O que manda o modelo para fora ou custa dinheiro só roda com `--autorizar fora` e
`--autorizar dinheiro`, e a autorização vale só para aquela vez.

## Acrescentar ao motor

Com o plug-in na pasta, ele já aparece em `ref`, `decidir` e `mapa`. O nome é sempre composto,
`pasta.coisa`, e nome repetido é recusado. Uma pasta pode oferecer várias coisas; cada item de
`oferece` tem `nome` e `tipo`, e o que não disser vale o da ficha:

```json
"oferece": [
  { "nome": "trocar_cabeca", "tipo": "operacao", "descricao": "...", "parametros": {} },
  { "nome": "remendo", "tipo": "operacao", "jeito_de": "consertar", "resolve": ["furos"] },
  { "nome": "nova_pose", "tipo": "pedido", "descricao": "..." },
  { "nome": "pontas", "tipo": "detector", "descricao": "...", "recebe": [], "devolve": [] },
  { "nome": "fatiador", "tipo": "validador", "descricao": "...", "recebe": [], "devolve": [] }
]
```

- **`operacao`** entra no plano pelo nome composto, junto com as do motor: tudo ou nada, com os
  mesmos limites. O plano guarda a versão do plug-in que usou.
- **`operacao` com `jeito_de`** faz um pedido do motor de outro jeito (`consertar`, `engrossar`,
  `alisar`...). Só vale quando alguém pede com `com=pasta.coisa`, ou escolhe em `jeitos`, no
  perfil. `resolve` diz quais regras o conserto atende.
- **`pedido`** responde `{"plano": {"operacoes": [...]}}`. O motor confere e executa. O plano não
  traz aceite nem configuração, e não sai da área que a pessoa disse.
- **`detector`** olha a figura; **`validador`** olha as peças já deitadas como vão para a mesa. Os
  dois recebem `peca_00.ply`, `peca_01.ply`... e, em `pedido.json`, `pecas`, `perfil`, `regras` e
  `parametros`. Respondem `{"problemas": []}`, com itens assim:

```json
{ "codigo": "ponta", "peca": "Figura", "texto": "ponta que quebra", "valor": 0.4, "limite": 0.8,
  "unidade": "mm", "onde": [0, 0, 20], "raio_mm": 3, "impede": true, "causa": "fina no alto",
  "como": "engrossar", "conserto": { "op": "engrossar", "minimo_mm": 0.8 } }
```

O motor confere se a peça existe e põe a área no conserto. Detector e validador só rodam quando
escolhidos em `regras.json`, e valem em `analisar`, `imprimir`, `problemas` e na trava do `exportar`:

```json
{ "formato": 1, "detectores": ["figuras.pontas"],
  "validadores": [{ "nome": "figuras.fatiador", "parametros": { "camadas": 40 } }] }
```

Eles somam às regras do motor. As de impressão podem ser desligadas; as que protegem a malha, não. Se
o programa faltar, travar ou responder errado, o motor para e diz a saída: nunca conta como "passou".

## Conversa

1. O motor cria uma pasta com `pedido.json` (zona e parâmetros), `insumos.json`,
   `encaixe.json`, `recorte.ply` e o mais que a ficha pedir.
2. O programa roda dentro da pasta do plug-in, em processo separado, sem as variáveis
   da máquina, e recebe o caminho da pasta do pedido.
3. Ele deixa lá os arquivos e um `resposta.json` com o campo do tipo dele:
   `malha`, `formula` ou `imagem`, `alvo`, `nota` (com `unidade` e `texto`), `arquivo`, `plano` ou
   `problemas`.
   Se não deu, `{"erro": "por quê"}`.

Quem pede `formula` recebe `formula.json`, e a área precisa ser de uma peça por fórmula:

- `formula` é a fórmula inteira (`medidas`, `passos`, `erro_mm`); `valores`, quanto cada medida vale
  em mm; `folgas`, as do perfil; `casca_esculpida`, se só o encaixe ainda é fórmula.
- Para mudar a peça, grave a fórmula inteira num arquivo e responda `{"formula": "nova.json"}`. O
  motor gera a peça, confere e diz em mm o que mudou. O lugar da peça e o que nela é exato não
  mudam. Fórmula que mexe numa casca já esculpida é recusada.
- Peça nova por fórmula sai do tipo `pedido`, com a operação `peca_formula` no plano.

Quem pede `fisica` recebe também o corpo da figura, e não precisa de zona se só pedir isso:

- `fisica.json`: de cada peça, volume, massa, centro de massa, inércia, contorno do apoio e
  sentido das camadas; onde as peças se encostam; a figura inteira somada; o material, com
  a fonte de cada número (sem fonte, vai marcado como estimado). Em mm, g, N e MPa, com a
  unidade escrita. A malha de cada peça vai em `fisica_00.ply`, `fisica_01.ply`...
- `cargas.json`: os vértices das áreas de `--fixa`, `--forca` e `--queda`.

O motor não calcula esforço. Um plug-in de `medida` pode devolver, além da nota, `pior`
(`{"peca", "ponto", "valor"}`) e `valores`, o nome de um arquivo com um número por vértice
de cada peça (`{"Figura": [0.1, null, ...]}`): o motor confere e pinta o mapa de cor.

Os vértices de `borda`, em `encaixe.json`, não podem se mexer: são a costura com o
resto da figura.

## Comandos

```
./dev mixer plugin listar
./dev mixer plugin testar inflar
./dev mixer plugin rodar inflar NOME --regiao cabeca --parametros '{"mm": 0.4}'
./dev mixer plugin rodar tombar NOME
./dev mixer plugin rodar MEU NOME --fixa pes --forca "espada=0,0,-5" --queda "capa=800"
./dev mixer plugin cancelar NOME
```

Os testes de cada plug-in em Python ficam em `testes/plugins/teste_NOME.py` e o
`./dev teste` exige 90% das linhas.
