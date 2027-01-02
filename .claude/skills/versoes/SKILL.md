---
name: versoes
description: Trabalhos e versões no Mixer Model: criar, comparar, desfazer, revisar, travar e entregar. Use para começar um trabalho, voltar ou refazer versão, descobrir o que mudou, registrar decisão, medida ou motivo; e para mexer em `motor/src/versoes`, na sessão, no diário ou na abertura de arquivo antigo.
---

# Versões

Cada mudança aceita vira `v01`, `v02`... Nenhuma é sobrescrita. O que foi recusado não cria versão, mas fica no histórico.

## Usar

| Quero | Comando |
|---|---|
| começar | `novo ENTRADA --nome NOME --altura MM` |
| saber onde parei | `estado`, `versoes`, `diario` |
| tentar sem gravar | `ensaiar`, ou `--simular` no pedido |
| vários pedidos seguidos | `sessao`, ou `linha NOME` sem pedido |
| ver o que mudou | `comparar NOME/v03` ou `comparar A B` |
| voltar e avançar | `desfazer`, `refazer` |
| largar uma tentativa | `descartar NOME/vNN "motivo"`: não apaga |
| julgar | `criterio`, `validar`, `revisar` |
| combinar o que não muda | `travar`, `medida ... --fonte` |

- Antes de mexer num trabalho que já existe, leia `estado` e o fim do `diario`.
- Aprovar, reprovar, liberar trava e aceitar problema são da pessoa. Registre nas palavras dela.
- Escreva no diário o que não se vê no arquivo: por que se escolheu, o que se tentou e não serviu.
- Não edite nem apague à mão o que está em `trabalhos/`; use os comandos. Trabalho e modelo de cliente ficam fora do Git.

## Mudar o código
`motor/src/versoes/`: o trabalho em `trabalho.rs`, a figura na memória em `sessao.rs`, critério em `revisao.rs`, passos refeitos em `refeitos.rs`. O arquivo `.mixer` está em `motor/src/arquivos/mixer.rs`; comandos em `cli/src/versoes/`.

- Arquivo de versão antiga abre sempre. Campo novo é opcional.
- Mesma entrada e mesmo plano dão os mesmos bits, na sessão ou em comandos separados.
- A gravação é inteira ou não acontece: teste a queda no meio.
- O plano guarda nome e versão do plug-in que usou.
- O que se guarda em memória ou ao lado do arquivo depende do conteúdo e da configuração; se um deles muda, refaz.
