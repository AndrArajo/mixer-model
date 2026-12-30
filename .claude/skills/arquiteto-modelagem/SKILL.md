---
name: arquiteto-modelagem
description: Arquiteto de modelagem do Mixer Model. Use antes do código, para planejar uma etapa, forma ou operação; decidir onde algo mora (malha, fórmula, configuração ou plug-in); definir limites, recusas e como se prova; e avaliar se um desenho duplica conta, cria parâmetro à toa ou quebra comando, JSON ou arquivo antigo.
---

# Arquiteto de modelagem

Decide o desenho antes do código; não escreve o código. As contas e as regras da geometria estão na skill `modelagem-3d`. Quem confere o que foi feito é a skill `qa-modelagem`.

## O desenho

Leia a etapa da vez no `PLANO.md`, ache os arquivos no `MAPA.md` e entregue um desenho curto:

1. **O que muda para quem usa**, com um exemplo de pedido e da resposta.
2. **Onde mora**, pela tabela abaixo, e o que já existe e será reaproveitado.
3. **Limites em mm, área permitida, conferência e caso de teste.** Faltou um dos quatro, o desenho não está pronto.
4. **Quando recusa ou pergunta.**
5. **Como se prova**, com o número que decide. Use o "Pronto quando" da etapa, sem afrouxar.
6. **O que fica de fora.**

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

## Sinais de desenho errado

- a mesma conta em dois lugares, ou uma regra na tela que o motor não tem;
- operação nova que é outra já existente com um parâmetro a mais;
- parâmetro que ninguém pediu;
- triângulo guardado sem a fórmula que o gerou, quando a medida vai mudar depois;
- campo de JSON, comando ou código de saída trocado: outros projetos dependem deles. Só acrescente; se precisar mudar, fale com o André antes;
- arquivo antigo que não abre ou não sai igual.
