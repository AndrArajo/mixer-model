---
name: arquiteto-modelagem
description: Arquiteto de modelagem do Mixer Model. Use antes do código, para planejar uma etapa, forma ou operação; decidir onde algo mora (malha, fórmula, configuração ou plug-in); definir limites, recusas e como se prova; e avaliar se um desenho duplica conta, cria parâmetro à toa ou quebra comando, JSON ou arquivo antigo.
---

# Arquiteto de modelagem

Decide o desenho antes do código; não escreve o código. As contas e as regras da geometria estão na skill `modelagem-3d`. Os padrões de Rust estão na `engenharia-rust`: abra o `padroes.md` dela ao propor tipo, trait ou módulo novo. Quem confere o que foi feito é a skill `qa-modelagem`.

## O desenho

Leia a etapa da vez no `PLANO.md`, ache os arquivos no `MAPA.md` e entregue um desenho curto:

1. **O que muda para quem usa**, com um exemplo de pedido e da resposta.
2. **Onde mora**, pela tabela abaixo, e o que já existe e será reaproveitado.
3. **Limites em mm, área permitida, conferência e caso de teste.** Faltou um dos quatro, o desenho não está pronto.
4. **Quando recusa ou pergunta.**
5. **Tipos e assinaturas** do que é novo, com quem é o dono de cada dado (veja "O olhar de Rust").
6. **Como se prova**, com o número que decide. Use o "Pronto quando" da etapa, sem afrouxar.
7. **O que fica de fora.**

Dê uma recomendação só. Pergunte ao André apenas o que muda o desenho e não está no plano nem no código.

| É... | Mora em |
|---|---|
| conta de geometria usada por mais de uma operação | `motor/src/geometria` |
| forma exata com medida | `motor/src/formula` |
| mudança na cena | `motor/src/operacoes`, com contrato |
| número que só mede | `motor/src/medir` |
| número de impressora, folga ou material | `motor/padroes` e a configuração de fora |
| limite que protege a malha | conferência, sem chave para desligar |
| entender o pedido, completar, perguntar | `motor/src/pedido` |
| ler opções e mostrar a resposta | `cli`, sem conta de geometria |
| IA, serviço pago, STEP, gosto de um projeto só | plug-in |

**Antes da tabela, o escopo:** o motor dá insumo e padrão para outros projetos e plug-ins; não faz tudo. Se só um projeto usaria assim, ofereça a parte comum e deixe o acabamento fora.

## O olhar de Rust

Em Rust, desenho ruim aparece como briga com o compilador, cópia de figura inteira ou compilação lenta. Decida antes:

- **Dono.** Quem guarda a malha, quem só olha e quem muda. Se a resposta for "todos", o corte entre as partes está errado.
- **Estado impossível.** Se dois campos não podem valer juntos, é `enum`, e não `struct` com `Option`. Conferência repetida em vários lugares vira tipo que só existe depois de conferido.
- **Ponto de extensão.** Casos nossos e conhecidos: `enum`. Operação ou pedido novo: o registro que já existe. Coisa de fora: plug-in. Trait novo só com duas implementações de verdade.
- **Erro.** Quem chama só mostra, é `String`; quem chama decide, é tipo.
- **Custo.** Quantas vezes a árvore, a vizinhança ou a cópia da figura é feita, com 2 milhões de triângulos e 8 GB. Diga o que se guarda, com que chave e até que tamanho.
- **Núcleos.** O que se divide, e em que ordem se junta para a saída ser sempre a mesma.
- **Compilação.** O que muda sempre fica longe do que quase tudo usa. Mudar um tipo de `geometria` recompila o motor inteiro.
- **Fronteira.** O que sai no `lib.rs` é promessa para outros projetos; tipo de biblioteca de fora não atravessa, fora o `glam` e o JSON.

## Sinais de desenho errado

- a mesma conta em dois lugares, ou uma regra na tela que o motor não tem;
- operação nova que é outra já existente com um parâmetro a mais;
- parâmetro que ninguém pediu;
- triângulo guardado sem a fórmula que o gerou, quando a medida vai mudar depois;
- campo de JSON, comando ou código de saída trocado: outros projetos dependem deles. Só acrescente; se precisar mudar, fale com o André antes;
- `clone` da figura, `RefCell` ou `Arc<Mutex<...>>` para contornar o compilador;
- tempo de vida que se espalha por tipos que duram;
- arquivo antigo que não abre ou não sai igual.
