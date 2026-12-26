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
