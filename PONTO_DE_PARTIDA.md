# Ponto de partida (passo 0.11)

Três correções comuns no `imaginu-3d`, com o Blender do Windows. Fonte: `modelos/trabalho/_logs/eventos.jsonl`, lido em 26/12/2026. Cada linha é uma medida só, não média.

| Correção | Versão | `corrigir` | só a operação | `comparar` | Total | Texto gravado no registro |
|---|---|---|---|---|---|---|
| Tirar pedaços soltos (`apagar_cascas_pequenas`) | eudes47 v06 | 49,3 s | 17,9 s | 22,9 s | **72 s** | 3.332 caracteres |
| Limpar e fechar furos (`limpar`, `reparar_furos` ×4, `gravar_npz`) | eudes47 v04 | 107,9 s | 62,0 s | 22,4 s | **130 s** | 4.144 caracteres |
| Pôr um reforço (`adicionar_forma`) | sololeving v212 | 123,0 s | 2,1 s | 359,0 s | **494 s** | 11.293 caracteres |

- O total soma os comandos. Não conta o tempo de pensar, olhar imagem e refazer. Na v212 entram também 12,0 s de `pecas-trava`.
- O tempo de cada comando (`dur_s`) só passou a ser gravado em 22/12/2026.

**Faltam os tokens.** Nenhum dos 5.654 registros guarda esse número. O que dá para comparar é o tamanho do texto de resposta, na última coluna, sem contar imagens. A etapa 3 pede "menos tokens que o medido em 0.11": até alguém medir os tokens, a comparação possível é essa.

## Medido de novo no fim da etapa 8 (8.13 e 8.25)

Em 30/12/2026, com as figuras inteiras, num servidor de 16 núcleos com 3 por tarefa. O ponto de partida foi medido no PC do André, então o tempo serve de ordem de grandeza, e não de comparação exata.

| Correção | Antes: tempo | Agora: tempo | Antes: texto | Agora: texto |
|---|---|---|---|---|
| Tirar pedaços soltos, na eudes47 v05 | 72 s | 7 s | 3.332 letras | 92 letras |
| Limpar e fechar furos, na eudes47 v01 | 130 s | 60 s | 4.144 letras | 514 letras |
| Pôr um cilindro de reforço, na sololeving v211 | 494 s | 4 s | 11.293 letras | 203 letras |

- O reforço é do mesmo tipo do antigo, e não o mesmo. O tempo antigo dele inclui a imagem do `comparar`. O de agora é só do pedido, que já confere a malha.
- Dois não passaram na primeira escrita: os pedaços soltos só saíram com o tamanho escrito, e o reforço, de 0,8 mm, só com `aceitando parede`.

**JSON contra linha curta, nas dez tarefas reais da parte 1:** versões da eudes47 e da sololeving, cada pedido rodado dos dois jeitos.

| | Pedidos | Erros | Letras escritas | Letras da resposta |
|---|---|---|---|---|
| JSON sem espaços | 11 | 0 | 807 | 4.847 |
| Linha | 11 | 0 | 414 | 4.862 |

- As duas dão a mesma figura, byte por byte, em todas as tarefas.
- A linha usa 49% menos letras para pedir. A resposta é igual. Contando os dois lados, são 7% menos.
- Ela não ganha em número de pedidos nem em erros, porque os dois acertaram tudo de primeira.
- **Decisão:** a linha vira o padrão para escrever pedido. O JSON continua valendo para programa e plug-in.
- **O que falta saber:** letras não são tokens, e nada aqui tem contador de tokens. E quem escreveu os pedidos conhecia a linguagem: erro de quem está aprendendo só aparece no treino do André.
