---
name: esculpir
description: Esculpir com pincel no Mixer Model: a operação `traco`, os pincéis de `pinceis.json` e o código de `motor/src/escultura`. Use para fazer relevo ou vinco por traço; criar ou ajustar pincel; mexer em queda, batida, simetria, trava, lasca ou traço ao vivo; e investigar marca, recusa ou lentidão de um traço. Não é o pedido `esculpir` da peça por fórmula.
---

# Esculpir

**Dois sentidos, não confunda.** O pedido `esculpir peca=X exato=...` só libera a casca de uma peça por fórmula e está na skill `peca-por-formula`. O pincel é a operação `traco`. A troca de nomes está no item 9.17 do `PLANO.md`; veja lá se já foi feita.

## Fazer um traço
```json
{ "op": "traco", "tracos": [ { "pincel": "relevo", "pontos": [[0, -10, 60], [8, -10, 62]] } ] }
```
- Vai em `mixer corrigir NOME PLANO.json`, com `zona`. Os campos estão em `mixer ref traco`.
- `pincel` é um nome de `pinceis.json`, o pincel escrito, ou `{"base": "relevo", "raio_mm": 4}`.
- Ache os pontos na superfície com `mixer ponto IMAGEM.png X,Y`; não chute coordenada.
- **Um traço é uma passada:** nunca passa da altura pedida, mesmo cruzando com ele próprio. Para somar, mande outro traço.
- Perto de área travada ele perde força até parar na borda, e avisa quantos pontos prendeu.
- Peça ainda por fórmula precisa liberar a casca ou virar malha antes. Malha grossa mostra os triângulos: avise, não disfarce.

## Mudar o código

| Assunto | Arquivo em `motor/src/escultura/` |
|---|---|
| dos pontos às batidas | `caminho.rs` |
| pincel, efeito e queda | `pincel.rs`, `queda.rs`, `pinceis.rs` |
| malha aberta, desfazer | `barro.rs`; busca viva em `blocos.rs` |
| trava, lasca, simetria | `borda.rs`, `lascas.rs`, `simetria.rs` |
| do pedido ao barro | `tracar.rs` e `motor/src/operacoes/forma/traco.rs` |

Antes de criar pincel, veja se ele é só ajuste de um efeito que existe: aí vai para `pinceis.json`. A conta vem de manual ou artigo aberto, nunca do código do Blender; confira patente.

Tem de continuar valendo, com teste:
- mesmos bits com 1 ou mais núcleos, e o desfazer devolve os bits de antes;
- área travada idêntica, nenhuma face virada e ninguém acima da altura pedida;
- diferença entre pontos vizinhos dentro do limite de `barro.rs`; se não couber, recusa e diz o lugar;
- só o pedaço tocado é refeito. Metas: 50 ms por traço comum e 16 ms por pedaço no traço ao vivo.

Meça e mostre a imagem na eudes47 **e** na sololeving, em lugar liso, em dobra e perto de trava (`motor/tests/pincel_real.rs`). Refazer triângulos embaixo do pincel é outra operação, item 9.16.
