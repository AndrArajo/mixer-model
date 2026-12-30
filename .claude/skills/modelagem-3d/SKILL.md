---
name: modelagem-3d
description: Especialista em modelagem 3D, geometria e fórmula do Mixer Model. Use ao criar ou mudar forma, contorno, rosca, canto, chanfro, texto, booleana, corte, parede, encaixe ou marca na pele; ao escrever conta geométrica em Rust; ao montar um pedido `construir` ou `trocar`; e ao investigar malha aberta, face virada, lasca, medida errada ou folga que não bate.
---

# Modelagem 3D, geometria e fórmula

O `CLAUDE.md` já traz as regras do projeto; aqui fica o que é próprio da geometria. As contas prontas estão em [contas.md](contas.md): leia quando for escrever ou conferir uma fórmula.

## 1. Antes de escrever código, feche a geometria

Para decidir o desenho de uma etapa ou operação inteira, use a skill `arquiteto-modelagem`. Aqui, responda por escrito, em poucas linhas:

1. **Qual medida importa, e onde ela é medida?** Diâmetro, vão entre faces, parede, folga por lado ou no diâmetro. "Folga 0,2" sem dizer por lado ou total é ambíguo: pergunte.
2. **Põe ou tira material?** Isso decide para que lado cai o erro.
3. **Qual é a forma exata?** Escreva a equação antes dos triângulos. É dela que sai o teste.
4. **Quando ela deixa de existir?** Canto maior que meio lado, parede inclinada que se fecha antes do topo, passo grande demais para o diâmetro, contorno que se cruza. Cada caso vira uma recusa com o nome do campo, o valor e o limite.

Se a medida não foi dita e não vem da configuração, pergunte. Não invente número.

## 2. Malha, fórmula ou plug-in

| O que é | Caminho |
|---|---|
| Rosto, cabelo, roupa, o que veio de IA ou foi esculpido | malha, com uma operação de `motor/src/operacoes` |
| Base, pino, furo, encaixe, texto, rosca, contorno esticado, girado ou ligado | fórmula, em `motor/src/formula` |
| Casca esculpida com encaixe exato | peça mista: `exatos`, em `formula/mista.rs` |
| Linha de medida certa em cima da pele curva | `na_pele`, em `formula/na_pele.rs` |
| Canto em aresta qualquer depois de unir, contorno por um caminho, STEP, NURBS | fora do motor: plug-in de CAD (etapa 17) |

Primeiro veja se já existe: `./dev mixer decidir "o que se quer"` e `./dev mixer ref NOME`. Só crie forma ou operação nova quando a combinação das atuais não resolve.

## 3. Regras da fórmula

- **O erro cai para o lado da folga.** O que se põe nunca passa da medida; o que se tira nunca fica menor. Arco de material usa pontos em cima do círculo; arco de furo usa lados tangentes, por fora dele. No código, é o `cheio` do `Jeito`. Dentro de um `Conjunto` tirado, ele se inverte.
- **O número de lados sai do raio e do erro** (`lados`, em `formula/contorno.rs`). Nunca fixe em 32 ou 64.
- **Medida ligada a outra é conta, não número copiado:** `"furo": "pino + 2 * folga(pino)"`. `folga(TIPO)` vem do perfil e é por lado; no diâmetro, entra duas vezes.
- **Medida de encaixe leva a origem** (`fonte`, `encaixe`, `confirmada`). Estimativa se declara como estimativa.
- **Furo que atravessa passa dos dois lados da peça.** Faces no mesmo plano deixam película ou lasca. O que se une também entra um pouco no corpo, em vez de só encostar.
- **O primeiro passo põe material.** Passo que não tira nada ou que não deixa nada é erro, não aviso.
- **Ordem do giro:** X, depois Y, depois Z, e só então a posição. Quarto de volta usa seno e cosseno exatos.

Exemplo, já testado (`./dev mixer linha NOME 'LINHA'`):

```
construir peca=suporte forma=cilindro diametro=60 altura=4
construir peca=suporte parte=furo forma=furo diametro="tubo + 2 * folga(deslizante)" altura=8 z=-2 medidas={"tubo": 4}
simular trocar medida=tubo valor=5
```

## 4. Regras da conta em Rust

- Conta em `f64`; `f32` só no fim, ao virar `Malha`. Edição de malha passa por `Obra` (`geometria/obra.rs`), que é `f64`.
- **Tolerância tem nome, unidade e motivo.** Nada de `1e-6` solto. Antes de criar uma, veja as constantes do arquivo e as de `geometria/solidos.rs`. Ela precisa ser maior que o arredondamento do `f32` naquele tamanho (veja `contas.md`) e bem menor que o detalhe.
- **Sinal e lado:** faces em sentido anti-horário vistas de fora, volume positivo. Contorno de fora anti-horário, furo horário. Espelhar troca o sentido: inverta os triângulos.
- **Mesma saída com qualquer número de núcleos:** com `rayon`, junte em ordem e não some `f64` em ordem que varia. Use `BTreeMap` quando a ordem de percorrer chega ao resultado.
- Raiz, `acos` e divisão: confira o domínio antes. Triângulo sem área não tem normal: use `try_normalize`.
- Booleana é com o `manifold3d`, por `solidos::combinar`, `solidos::cortar` ou pela fila da fórmula. Não escreva outra.
- Malha aberta não é sólido: recuse ou mande `reparar_furos`; não conserte calado.
- Biblioteca ou artigo de licença livre pode ser usado, com a fonte anotada. Código do Blender, nem lido como modelo nem traduzido.

## 5. Impressão muda a forma

- Meça na posição da mesa, com o bico e a camada do perfil. Parede, folga e ângulo vêm de `perfis.json`, `encaixes.json` e `regras.json`; não ponha no código.
- Detalhe mais estreito que o bico some, e degrau aparece em face quase deitada. Pino fino em pé quebra entre as camadas: engrosse, deite ou use pino solto.
- Furo impresso costuma sair menor que o desenho. Isso se corrige na folga, com cupom, e não aumentando a medida da peça.

## 6. Operação nova

1. Arquivo na pasta do assunto, com `//!` no começo.
2. Parâmetros com limites em mm no `schemars(range(...))` e contrato pela macro `operacao!`: o que altera, o que exige e quanto um ponto pode andar. Declare só o que muda mesmo; a conferência recusa o resto.
3. `Operacao::folga` diz quanto a superfície pode sair do lugar. Não aumente para passar na conferência: descubra por que ela recusou.
4. Registro em `operacoes/registro.rs`; nome público, se houver, em `lib.rs`; e `./dev mapa`.
5. Mensagem de recusa em português: o que não deu, quanto, onde e o que fazer.

## 7. Prova

O teste compara com a **equação**, não com a saída que o próprio código deu:

- medida pelos `extremos` da superfície, incluindo o meio das arestas e das faces, porque o vértice sozinho esconde o erro da corda;
- os dois lados do erro: peça posta e peça tirada;
- sólido fechado, volume positivo e perto do valor exato;
- o limite que ainda passa e o primeiro que é recusado, com a mensagem;
- a peça longe da origem e girada.

As ajudas estão em `testes/motor/formula/mod.rs` e `testes/motor/apoio/oficina.rs`. Rode `./dev rapido NOME`. Para fechar, use a skill `qa-modelagem`.

## Achou um defeito

Siga a ordem: reproduza com a menor forma, ache o primeiro passo em que a malha estraga, explique a causa com número e só então mexa. Alisar, soldar com tolerância maior ou aumentar o erro máximo costuma esconder a causa.

| Sinal | Olhe primeiro |
|---|---|
| Película ou lasca depois da booleana | faces no mesmo plano, ou vértice quase em cima da outra peça |
| Volume negativo | sentido das faces, espelho sem inverter |
| Aresta com quatro faces só no STL | superfícies que se tocam na mesma aresta: `desencostar` |
| Furo um pouco menor | arco com `cheio` trocado, ou folga contada uma vez só no diâmetro |
| Muda de uma rodada para outra | `HashMap` ou soma paralela na saída |
| Certo na origem, errado longe | tolerância menor que o arredondamento do `f32` |
