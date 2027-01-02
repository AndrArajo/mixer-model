---
name: editar-malha
description: Editar triângulos, sólidos e forma no Mixer Model pelas operações de `corrigir`. Use para mover, escalar, cortar, unir, furar, engrossar, alisar, fechar furo, refazer ou reduzir malha; escrever um plano em JSON; ou criar e mudar uma operação em `motor/src/operacoes`, com contrato, limite, área e conferência.
---

# Editar a malha

Primeiro veja se um pedido simples resolve (skill `pedidos`). As operações são o nível de baixo.

## Usar
1. `mixer decidir "o que você quer"` diz qual serve; `mixer ref OPERAÇÃO` traz campos, limites e o que ela altera.
2. Escreva o plano com `descricao`, `zona` e `operacoes`. A zona é onde pode mexer: a menor que resolve, e `"tudo"` só quando é tudo mesmo.
3. `mixer ensaiar NOME PLANO.json --variar op.campo=1,2,3` compara valores sem criar versão.
4. `mixer corrigir NOME PLANO.json`. Ou passa tudo, ou nada muda.
5. Leia o que mudou, quanto e onde, e o veredito.

- Defeito antes da edição se conserta antes: sólido com malha aberta ou cruzada é recusado.
- Reduzir ou refazer a malha apaga detalhe: meça a distância até a forma de antes.
- O que precisa poder ligar, desligar e reordenar vai em `modificar`, a pilha.

## Criar ou mudar uma operação

| Tipo | Pasta em `motor/src/operacoes/` |
|---|---|
| muda lugar dos vértices | `forma/` |
| mexe nos triângulos | `malha/` |
| cria, soma e tira volume | `solido/` |
| peças como objetos | `entre_pecas/` |
| resultado calculado fora | `de_fora/` |

1. Procure antes no `MAPA.md`: já são mais de cem, e a conta que falta costuma existir em `motor/src/geometria/`.
2. Declare o contrato (`pedido/contrato.rs`): parâmetros com limite em mm e texto, o que altera e o que exige. É dele que saem o `ref` e o esquema.
3. Respeite a área por `area/onde.rs` e a trava por `area/travadas.rs`; não escreva outra conta de área.
4. Preserve cor, UV, material, grupos e nomes.
5. Registre em `registro.rs` e rode `./dev mapa`.
6. Teste em `testes/motor/operacoes/`, na mesma pasta: resultado certo, recusa, fora da área intacto e um defeito plantado que reprova.

Conta em `f64`, posição guardada em `f32`, mesmos bits com qualquer número de núcleos. A conferência (`pedido/conferencia.rs`) não se afrouxa para uma operação passar.
