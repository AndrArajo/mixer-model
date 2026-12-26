# Plug-ins

Um plug-in é um programa à parte, em qualquer linguagem. Ele só propõe: quem confere
e aplica é o motor, com a mesma zona, trava e conferência das operações dele. Sem
esta pasta, o motor funciona igual.

Cada plug-in é uma pasta com `plugin.json` e o programa. Exemplo pronto: `inflar/`.

## Ficha (`plugin.json`)

| Campo | O que é |
|---|---|
| `nome`, `versao`, `licenca`, `descricao` | o nome é o da pasta |
| `tipo` | `operacao` (muda forma ou cor), `alvo` (diz para onde chegar), `medida` (dá nota) ou `arquivo` (lê ou grava um formato) |
| `comando` | programa e argumentos; a pasta do pedido vai no fim |
| `recebe` | `recorte`, `textura`, `vistas`, `mapas` |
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

Os vértices de `borda`, em `encaixe.json`, não podem se mexer: são a costura com o
resto da figura.

## Comandos

```
./dev mixer plugin listar
./dev mixer plugin testar inflar
./dev mixer plugin rodar inflar NOME --regiao cabeca --parametros '{"mm": 0.4}'
./dev mixer plugin cancelar NOME
```

Os testes de cada plug-in em Python ficam em `testes/plugins/teste_NOME.py` e o
`./dev teste` exige 90% das linhas.
