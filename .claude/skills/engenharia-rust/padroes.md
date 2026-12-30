# Padrões de projeto em Rust

Cada um com o lugar onde o projeto já usa. Padrão resolve um problema que existe: sem o problema, a função simples ganha.

## Qual abstração

| A situação | Use | Exemplo daqui |
|---|---|---|
| Casos conhecidos, todos nossos | `enum` com `match` completo | `Dado`, `Exigencia`, `Quais` |
| Comportamento que muitos tipos têm, escolhido ao compilar | `trait` com genérico | `Operacao`, `Simples` |
| Lista de tipos diferentes, escolhidos ao rodar | `Box<dyn Trait>` | `Pronta`, por dentro do registro |
| Um passo só que varia | função ou `impl Fn` | `&dyn Fn` em `Mesa` |
| Uma única implementação | nenhuma: tipo concreto | |

No `match` de um `enum` nosso, evite `_ =>`: caso novo deve parar a compilação em cada lugar que precisa decidir.

## Os que o projeto usa

**Registro com contrato** (`pedido/contrato.rs`, `operacoes/registro.rs`). Cada operação declara nome, limites, o que altera e o que exige; manual, Tab, JSON e conferência saem daí. Operação nova é um tipo e uma linha no registro, sem `match` gigante para atualizar. Não crie outra lista à parte: ela envelhece.

**Trait tipado por fora, objeto por dentro.** `Operacao` tem constantes e exige `DeserializeOwned`, então não pode ser `dyn`. Um trait privado menor, `Pronta`, é implementado para todo `O: Operacao`, e o registro guarda esse. Quem escreve operação só vê o lado simples.

**Comando.** O pedido é um dado: desserializa, confere e só depois aplica. Por isso dá para simular, gravar, refazer e escrever em linha ou em JSON. O que muda a figura precisa caber nesse dado; nada de estado escondido.

**Adaptador na borda.** Arquivo, biblioteca C++ e plug-in viram os nossos tipos logo na entrada (`arquivos/`, `externo/`, `geometria/solidos.rs`). Tipo de biblioteca de fora não aparece em função pública do motor. As exceções são combinadas: os vetores do `glam`, e o `Value` do JSON onde o pedido ou o plano ainda é dado.

**Conta preguiçosa** (`area/terreno.rs`). `OnceLock` guarda árvore, cores e cascas na primeira vez que alguém pede. Serve quando o dado de baixo está emprestado e não muda. Para o processo inteiro, `LazyLock` ou `static OnceLock`, só com dado fixo, como a tabela de roscas.

**Obra** (`geometria/obra.rs`). A malha vira uma forma própria para editar, em `f64`, com o que precisa andar junto; no fim volta a ser `Malha`. Separe assim quando o formato de guardar é ruim de mudar.

**Troca no fim.** Grava num arquivo ao lado e usa `rename` (`arquivos/mod.rs`, `versoes/trabalho.rs`). Se faltar luz no meio, o antigo continua inteiro.

**Limpeza no `Drop`** (`cli/src/pedidos/treino.rs`). Quem cria a pasta temporária a apaga ao sair, com sucesso ou erro. Falha dentro do `Drop` não tem como avisar: o que precisa dar certo é um método que devolve `Result`.

**Capacidade por parâmetro.** `Medidor` e `versao: &dyn Fn(...)` entram por argumento: a regra não sabe de onde vem o arquivo nem quem mede, e o teste passa um falso pequeno. Prefira isso a variável global ou de ambiente lida no meio da conta.

**Macro pequena** (`operacao!`, `moldes!`). Só para repetição que função e genérico não tiram. Ela monta declaração, e a lógica fica em função comum, onde o erro do compilador é legível.

## Os que servem e entram quando o caso pedir

**Tipo com nome (newtype).** `struct Mm(f64)`, quando duas medidas iguais por fora se trocam por engano. Aqui a unidade é sempre mm e o nome do campo diz isso, então só compensa onde já houve confusão: folga por lado ou no diâmetro, graus ou radianos.

**Conferir uma vez, no tipo.** Em vez de `validar(&x)` espalhado, uma função devolve um tipo que só existe se passou: `MalhaFechada::de(&malha) -> Result<...>`. Vale quando três ou mais lugares repetem a mesma conferência.

**Estado no tipo (typestate).** `Pedido<SemArea>` e `Pedido<Pronto>`, para a chamada fora de ordem não compilar. Bom para API pública com ordem obrigatória. Se o estado vem de arquivo ou de quem digita, `enum` serve melhor.

**Construtor em passos (builder).** Para muitos campos opcionais numa API que outro projeto usa. Por dentro, `struct` com `..Default::default()` basta.

**Trait de extensão.** Método nosso num tipo de fora, privado ao módulo. Uma função livre costuma ser mais fácil de achar.

**Iterador próprio.** `impl Iterator<Item = T> + '_` para percorrer sem alocar. Se quem chama sempre junta tudo num `Vec`, devolva o `Vec`.

## O que evitar

| Sinal | Por quê | No lugar |
|---|---|---|
| Trait com uma implementação só, "para o futuro" | esconde o código e não compra nada | tipo concreto |
| `Deref` para imitar herança | método surge do nada | campo e método que repassa |
| `Arc<Mutex<...>>` em tudo | serializa o trabalho e esconde o dono | dono único, mensagens ou junção no fim |
| `Box<dyn Any>`, ou `Value` no meio de uma conta | o erro só aparece ao rodar | tipo na borda, logo na entrada |
| Módulo `util`, `helpers`, `comum` | vira gaveta | pasta do assunto |
| Genérico em cascata, com `where` de várias linhas | ninguém lê, e compila devagar | tipo concreto ou `dyn` na borda |
| `struct` com `Option` em quase tudo | permite combinação impossível | `enum` com os campos de cada caso |
| Estado global que muda | teste e núcleo interferem | passar por parâmetro |
| Refatorar junto com o conserto | ninguém acha o que mudou | duas mudanças separadas |

Cache global é a única exceção ao estado global: só para conta pura, com chave tirada do conteúdo, tamanho máximo e a mesma resposta com ele cheio ou vazio.
