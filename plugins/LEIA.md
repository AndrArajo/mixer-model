# Plug-ins

Um plug-in é um programa à parte, em qualquer linguagem. Ele só propõe: quem confere
e aplica é o motor, com a mesma zona, trava e conferência das operações dele. Sem
esta pasta, o motor funciona igual.

Cada plug-in é uma pasta com `plugin.json` e o programa. Exemplos prontos: `inflar/` (muda a forma) e
`tombar/` (dá nota).

## Ficha (`plugin.json`)

| Campo | O que é |
|---|---|
| `nome`, `versao`, `licenca`, `descricao` | o nome é o da pasta |
| `tipo` | `operacao` (muda forma ou cor), `alvo` (diz para onde chegar), `medida` (dá nota) ou `arquivo` (lê ou grava um formato) |
| `comando` | programa e argumentos; a pasta do pedido vai no fim |
| `recebe` | `recorte`, `textura`, `vistas`, `mapas`, `fisica` |
| `devolve` | `forma`, `triangulos`, `cor`; vazio nos tipos que não são `operacao` |
| `usa_gpu`, `custa_dinheiro`, `manda_para_fora` | `true` ou `false`, sem padrão |
| `tempo_limite_s`, `mudanca_max_mm` | passou, é encerrado ou recusado |
| `parametros`, `exemplo` | esquema JSON com os limites, e valores para o teste |
| `le`, `grava` | extensões, só no tipo `arquivo` |

O que manda o modelo para fora ou custa dinheiro só roda com `--autorizar fora` e
`--autorizar dinheiro`, e a autorização vale só para aquela vez.

## Conversa

1. O motor cria uma pasta com `pedido.json` (zona e parâmetros), `insumos.json`,
   `encaixe.json`, `recorte.ply` e o mais que a ficha pedir.
2. O programa roda dentro da pasta do plug-in, em processo separado, sem as variáveis
   da máquina, e recebe o caminho da pasta do pedido.
3. Ele deixa lá os arquivos e um `resposta.json` com o campo do tipo dele:
   `malha` ou `imagem`, `alvo`, `nota` (com `unidade` e `texto`) ou `arquivo`.
   Se não deu, `{"erro": "por quê"}`.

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
