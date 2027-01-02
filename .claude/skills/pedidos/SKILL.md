---
name: pedidos
description: O nível de cima do Mixer Model: transformar o que a pessoa quer num pedido que o motor entende. Use para escolher entre pedido, linha, operação e arquivo da figura; escrever ou explicar uma `linha`, condição ou `figura.txt`; tratar recusa e pergunta do motor; e criar ou mudar verbo, campo, ordem ou mensagem de erro.
---

# Pedidos

O pedido diz o resultado: o quê, onde e quanto. Não há modo, objeto ativo nem seleção esquecida.

## Escolha o caminho

Comece pelo de cima e só desça se ele não servir.

| Caminho | Quando |
|---|---|
| `mixer pedir NOME VERBO "ÁREA" campo=valor` | uma tarefa comum numa área |
| `mixer linha NOME 'em "ÁREA" onde parede < 0.8: engrossar ate=1.2'` | condição, vários passos, pergunta (`mostrar ...`) ou ordem (`comparar v01 com v03`) |
| `mixer problemas NOME` e `mixer consertar NOME P1 P3` | não se sabe o que está errado |
| `mixer figura NOME` | a figura tem um `figura.txt` que diz como ela precisa ficar |
| `mixer corrigir NOME PLANO.json` | nenhum pedido cobre: skill `editar-malha` |

`mixer decidir "o que você quer"` indica qual serve, e `mixer ref VERBO` traz os campos e um exemplo. Consulte antes de escrever: não decore campo nem invente nome.

## Do que a pessoa disse até o pedido
1. **Onde:** confira a área com a skill `achar-area` antes de mudar.
2. **Quanto:** número dito pela pessoa, ou o do perfil. Não invente medida: sem uma nem outra, pergunte.
3. **Simule** com `--simular`, que não cria versão, e leia o que mudaria.
4. **Faça** e leia o veredito. Saída 0 passa, 1 não passa, 2 é erro de uso.
5. **Recusou?** Leia o motivo e as opções que vieram junto. Não repita o mesmo pedido nem afrouxe limite para passar. Aceitar um problema é decisão da pessoa, com o motivo escrito.

## Mudar o código

| Assunto | Lugar |
|---|---|
| verbos e campos | `motor/src/pedido/verbos.rs`; o que cada um faz em `simples.rs`, `parecidos.rs`, `de_pecas.rs` e `por_formula.rs` |
| a linha | `motor/src/pedido/linha/` |
| `figura.txt` | `motor/src/pedido/figura/`; comparar e cumprir em `motor/src/versoes/falta.rs` e `cumprir.rs` |
| ensaiar, conferir e recusar | `motor/src/versoes/pedir.rs` |
| comando | `cli/src/pedidos/`, só a casca |

- O mesmo pedido por `pedir`, `linha`, plano JSON e `figura.txt` dá a mesma malha e o mesmo veredito. Teste isso.
- A linha e o JSON vão e voltam sem perda: campo novo entra no leitor e no escritor.
- Nome desconhecido é recusado com a sugestão do certo. Todo erro diz o campo, o valor, o limite e o que fazer; nunca texto cru de biblioteca.
- A linha não vira linguagem de programação: sem laço, sem função e sem estado escondido.
- Acrescente; não mude nem tire comando, campo de JSON ou código de saída sem avisar o André.
