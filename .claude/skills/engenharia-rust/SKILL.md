---
name: engenharia-rust
description: Engenharia de Rust no Mixer Model. Use ao escrever, revisar ou refatorar código Rust; escolher entre enum, trait, genérico e `dyn`; decidir posse, empréstimo, `Arc`, `Cow` e cache; desenhar erro, API pública e módulo; paralelizar com `rayon`; acelerar uma conta ou a compilação; e resolver briga com o borrow checker ou aviso do clippy.
---

# Engenharia de Rust

Como se escreve Rust aqui. A conta de geometria está na skill `modelagem-3d`, o desenho da etapa na `arquiteto-modelagem` e a prova na `qa-modelagem`. O catálogo de padrões, com exemplo e quando não usar, está em [padroes.md](padroes.md): leia ao desenhar tipo, trait ou módulo novo.

## 1. Antes de escrever

1. Ache no `MAPA.md` quem já faz isso. Função parecida se reaproveita ou se generaliza; não se copia.
2. Escreva primeiro os **tipos e as assinaturas**. Se a assinatura ficou estranha, o desenho está errado, e o corpo só vai esconder.
3. Pergunte de cada dado: quem é o dono, quem só olha, quem muda, e até quando vale.
4. Escolha a forma mais simples que resolve: função, depois `struct`, depois `enum`, e só então `trait`.

## 2. Regras da casa

- `unsafe` é proibido no projeto inteiro (`forbid`). Ler bytes como números é com o `bytemuck`.
- `unwrap`, `panic!`, `todo!` e `unreachable!` não entram em `motor/src` nem em `cli/src`. `expect` só para o que o próprio código garante, com o motivo no texto: `expect("acabou de entrar")`. Entrada de quem usa nunca chega a um `expect`. Nos testes, `unwrap` pode.
- Índice que vem de arquivo ou de pedido se confere antes, ou usa `get`. Índice que a própria malha garante pode ser direto.
- O clippy reprova com qualquer aviso. `#[allow]` só na função, nunca no arquivo, e quando o aviso está errado para o caso.
- O `motor` não escreve na tela nem encerra o programa: devolve `Result`. Quem imprime e escolhe o código de saída é o `cli`.
- Nada de `async`: o trabalho é de processador, e quem divide é o `rayon`.
- Comentário diz o **porquê**: a unidade, o limite, a causa. O que a linha faz, o nome já diz. Item público tem `///`; arquivo começa com `//!`.
- Nomes em português, curtos e do assunto, como os que já existem.

## 3. Posse e empréstimo

- Receba `&[T]`, `&str`, `&Path` e `&Malha`; devolva o tipo com dono. Receba por valor só quando a função fica com ele.
- `clone` de `Malha`, `Cena` ou lista de vértices custa dezenas de MB numa figura real. Antes de clonar, tente emprestar, mover ou `std::mem::take`. `clone` de `Arc`, texto curto ou número não é problema.
- Quase sempre igual, às vezes mudado: `Cow`, como em `operacoes/pilha.rs`.
- Tempo de vida numa `struct` serve para visão curta sobre um dado, como `Terreno<'a>` e `Mesa<'a>`. Se ele começa a se espalhar por tipos que duram, guarde índice ou o dono.
- Vizinhança e grafo de malha são **índices `u32`** em vetores, nunca `Rc` com ponteiros.
- `RefCell` só para memória de contas dentro de um pedido, sem atravessar thread. `Arc` para dividir o que não muda mais.

**Brigou com o borrow checker?** Nesta ordem: diminua o alcance do empréstimo; copie o número antes; separe a leitura da escrita em duas passadas; divida a `struct` em campos independentes; use `split_at_mut` ou `iter_mut`. `clone` e `RefCell` para calar o compilador são o último recurso, e pedem um motivo escrito.

## 4. Erro

- Quem lê a mensagem é uma pessoa: `Result<T, String>` em português, com o campo, o valor, o limite e o lugar. É o padrão do motor, e está certo assim.
- Quando **quem chama precisa decidir** pelo erro, ele vira tipo: `Recusa` tem motivo e saídas, `Parada` separa dúvida de erro, `Falha` leva ao código de saída. Nunca decida procurando palavra na mensagem.
- `?` para passar adiante; `map_err` para dizer qual arquivo ou qual campo. `From` entre erros só quando a troca não perde nada.
- `Option` é ausência normal; `Result` é falha com motivo. Não use `None` nem número mágico para esconder um erro, e não engula um com `let _ =` ou `.ok()` sem dizer por quê.
- Falhou no meio, a figura fica como estava: monte ao lado e troque no fim.

## 5. Paralelo sem mudar a resposta

- `rayon` no laço que pesa. Laço curto fica mais lento dividido.
- **Mesma saída com qualquer número de núcleos.** `map(...).collect()` guarda a ordem. Soma e `reduce` de `f64` em paralelo não: some por pedaços de tamanho fixo e junte na ordem.
- `HashMap` serve para procurar. Se a ordem de percorrer chega ao resultado, ao arquivo ou à mensagem, use `BTreeMap` ou ordene antes. Empate se resolve por índice; `f64` se ordena com `total_cmp`.
- Nada de `Mutex` dentro do laço: cada pedaço devolve o seu, e a junção é depois.

## 6. Velocidade

Meça primeiro, com a figura real e em `--release`; mude uma coisa por vez; prove que a saída é a mesma, byte a byte. Procure nesta ordem:

1. a mesma conta feita de novo, como árvore, vizinhança ou esquema;
2. algoritmo que cresce com o quadrado: falta uma árvore ou uma grade;
3. cópia e alocação no laço: reserve com `with_capacity`, reaproveite o vetor;
4. dado espalhado: listas lado a lado, como em `Malha` e `Obra`;
5. só então, dividir entre núcleos.

Memória é limite de verdade: a máquina tem 8 GB, e uma figura passa de 2 milhões de triângulos. Cache tem tamanho máximo, e a chave muda quando o dado muda.

**Compilação também é tempo.** Genérico grande gera uma cópia por tipo: deixe uma casca genérica fina e o miolo comum. Biblioteca nova pesa em compilação, licença e manutenção; vinte linhas claras costumam valer mais.

## 7. Número

- Conta em `f64`, `f32` só ao gravar. `as` entre inteiros corta calado: use `try_from`, ou `from` quando cabe sempre. Estouro em conta de índice se pega com `checked_`.
- `f64` não se compara com `==` depois de conta. Exceção: o valor que foi copiado sem mudar.
- `NaN` passa por quase toda comparação como falso. Confira `is_finite` na entrada, e escreva o limite do lado que recusa.

## 8. API e módulo

- O nome público sai do `lib.rs`. O resto é privado, ou `pub(super)` e `pub(crate)`. Tudo que é público vira promessa.
- Parâmetro `bool` solto na chamada não diz nada: use `enum`. Muitos parâmetros que andam juntos são uma `struct`.
- Campo novo em JSON entra com `#[serde(default)]`, para o arquivo antigo abrir. Pedido de fora usa `deny_unknown_fields`, para erro de digitação não passar calado.
- Arquivo com mais de um assunto se divide. A maior parte tem perto de 240 linhas; perto de 900, pare e veja o que separar.

## 9. Antes de entregar

- [ ] Assinatura empresta o que só olha, e nenhum `clone` grande sobrou.
- [ ] Nenhum `unwrap` ou índice confiando em entrada de fora.
- [ ] Mesma saída com 1 e com vários núcleos.
- [ ] Teste do limite, da recusa e da mensagem, em `testes/`, na mesma pasta do código.
- [ ] `./dev rapido NOME` limpo, sem `#[allow]` novo sem motivo.
- [ ] O `git diff` só tem o que foi pedido.
