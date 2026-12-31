# Testes: o que rodar e o que fazer quando falha

| Quando | Comando |
|---|---|
| Mexi num arquivo e quero saber se passa | `./dev rapido NOME` (parte do nome do teste ou da pasta) |
| Mudei coisas em vários lugares | `./dev rapido` |
| Quero ver que linha ficou sem teste | `./dev cobertura` |
| Quero mais que o `rapido`, sem rodar tudo | `./dev teste mudou`: só as partes que a mudança alcança, e diz quais ficaram de fora |
| Vou dizer que terminou | `./dev teste`, uma vez (30 a 40 min); o `mudou` não vale para fechar etapa |

No fim, `./dev rapido` e `./dev teste` dizem quanto levou cada parte.

`./dev rapido` não mede as linhas testadas nem roda as figuras reais: ele serve durante o trabalho.

## Onde cada teste mora

- `testes/motor` e `testes/cli` repetem as pastas do código. O teste de `motor/src/area/busca.rs` está em `testes/motor/area/busca.rs`. A primeira linha do arquivo diz do que ele cuida.
- `motor/tests` são as provas com as figuras reais. Sem a pasta `casos/`, elas passam sem conferir nada.
- `testes/conversor`, `testes/plugins` e `testes/fatiador` cuidam da parte em Python.
- `testes/scripts` é o que o `./dev` roda por dentro.

## Quando falha

No fim da saída aparece `o que falhou e o que fazer`: o nome do teste, o arquivo com a linha e o comando que repete só ele.

| O que aparece | O que quer dizer | O que fazer |
|---|---|---|
| `falta "X" em: ...` | a resposta do motor não disse X | leia o texto que veio. Se a frase mudou de propósito, mude o teste; se não, o defeito é no motor |
| `esperava "X", veio "Y"` | o motor recusou por outro motivo | veja qual conferência respondeu antes da esperada |
| `devia recusar com: X` | o motor aceitou o que não devia | é o mais grave: uma trava deixou de valer |
| `assertion left == right failed` | um número ou uma lista saiu diferente | `left` é o que veio, e `right`, o esperado |
| `reprovado: ... arquivo abaixo de 90%` | código novo sem teste | `./dev cobertura` mostra as linhas |
| `formatação` | só o jeito de escrever | `./dev formatar` |
| `avisos` | o compilador achou algo estranho | a mensagem traz o arquivo, a linha e quase sempre o conserto |
| `mapa` | arquivo, comando ou operação sem entrada no `MAPA.md` | `./dev mapa` |

Não mude o número esperado só para o teste passar: ele é a promessa do motor. Se a promessa mudou, diga por quê no próprio teste.

## Escrever um teste novo

- O nome é uma frase que diz o que o motor promete: `o_limite_segura_e_diz_por_que`.
- Use forma pequena com resposta conhecida: `formas::cubo`, `blocos`, o boneco de cubinhos.
- Confira a resposta que a pessoa lê, e não só o número por dentro.
- Teste também a recusa: o que não pode passar, e o motivo que aparece.
