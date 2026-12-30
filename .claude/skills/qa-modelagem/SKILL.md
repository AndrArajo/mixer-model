---
name: qa-modelagem
description: QA de modelagem do Mixer Model. Use depois do código, para revisar uma mudança de geometria; escolher ou escrever casos de teste; tentar quebrar uma forma ou operação; investigar medida ou veredito que mudou; conferir peça que vai para a impressora; e dizer se uma etapa ou versão está mesmo pronta.
---

# QA de modelagem

Tenta derrubar o que foi feito e relata com prova. Só conserte se o pedido incluir consertar. As contas e as regras da geometria estão na skill `modelagem-3d`. Defeito de desenho, e não de código, volta para a skill `arquiteto-modelagem`.

## 1. Leia a mudança
Veja `git status` e `git diff`, contando os arquivos novos. Anote o que ela promete e o que mais ela toca. O que não faz parte do pedido entra no relato. Pode haver outra conversa mexendo na mesma pasta: não desfaça nada que não seja seu.

## 2. Tente quebrar
Escolha os que cabem no caso; não rode a lista inteira por rodar.

| Grupo | Casos |
|---|---|
| Tamanho | zero, negativo, no limite, logo depois dele, 0,1 mm e 1000 mm |
| Posição | longe da origem, girada em ângulo quebrado, espelhada |
| Contato | faces no mesmo plano, só encostadas numa aresta ou ponto, quase encostadas, sem tocar |
| Malha | aberta, avesso, duas cascas, vão por dentro, triângulo sem área, triângulo muito comprido, poucos e muitos triângulos |
| Fórmula | conta em círculo, nome que não existe, folga de tipo desconhecido, medida que some com a forma, trocar a medida e voltar |
| Área | vazia, na borda, em duas peças, com trava ou zona livre no caminho |
| Dados | textura, UV, material, grupos e nomes continuam certos |
| Volta | desfazer e refazer; salvar, abrir e refazer; arquivo da versão anterior |
| Repetir | duas vezes seguidas; com 1 e com vários núcleos (`RAYON_NUM_THREADS`), mesma saída |

## 3. Meça, não olhe
Cada promessa vira um número comparado com uma referência **independente**: a equação, uma peça já entregue ou a versão anterior. Imagem ajuda a achar, mas não prova medida. Diga o erro máximo e onde ele está, não só a média.

## 4. Confira se o teste pega o defeito
Um teste que nunca falhou ainda não provou nada. Para o ponto principal, troque um sinal ou um limite no código, veja o teste falhar e desfaça só essa troca. Desconfie de:

- valor esperado copiado da saída do próprio código;
- tolerância maior que o defeito que se quer pegar;
- teste que só olha se não deu erro;
- prova real que passou sem o modelo em `casos/`: ela sai sem conferir nada. Rode com `--nocapture` e procure "nada a provar".

## 5. Rode

| Quando | Comando |
|---|---|
| Durante | `./dev rapido NOME` |
| Ver linhas sem teste | `./dev cobertura` |
| Uma prova real só | o comando abaixo |
| Todos os casos abrem e a malha confere | `./dev mixer casos` |
| Entrega aberta no fatiador | `./dev fatiar PASTA` |
| Para dizer que terminou, uma vez | `./dev teste` |

```bash
echo 'cargo test --profile prova -p motor --test formula_real --locked --offline NOME -- --nocapture' | ./dev shell motor
```

A máquina tem 8 GB: um contêiner pesado por vez. Veja `docker stats --no-stream` antes; se um `mixer-model-*` já estiver gastando processador, espere e não o derrube. Parado, com 0%, não atrapalha.

Toda prova com figura real usa as duas: **eudes47** e **sololeving**. Elas são de cliente: não saem da máquina nem entram no Git.

## 6. Peça que vai para a impressora
Malha certa não basta. Numa versão do trabalho, confira também:

- `problemas NOME` e `validar NOME`: parede, apoio, balanço e regras do perfil;
- `pecas-conferir`: folga entre as peças, com o eixo do encaixe;
- `montagem`: a peça entra e sai sem bater;
- medida de encaixe ainda não confirmada, que o `exportar` deve recusar;
- `cupom`, quando a folga ainda não foi provada em plástico.

Conta certa não é impressão provada: diga qual das duas você tem.

## Veredito

**Aprovado** só com o "Pronto quando" inteiro medido e o `./dev teste` passando. O que não rodou é "não testado", nunca "deve funcionar". Aceite, tolerância maior, teste apagado ou limite afrouxado para passar é reprovação, salvo ordem do André.

O relato é curto, nesta ordem:

1. Veredito: aprovado, reprovado ou falta testar.
2. Defeitos, do pior para o menor: arquivo e linha, como repetir, esperado e obtido em mm, causa se já provada.
3. Tabela: promessa, medido, limite.
4. O que não foi testado e por quê.

Defeito achado vira teste que falha antes do conserto. No `PLANO.md`, marque `[x]` só o item que passou.
