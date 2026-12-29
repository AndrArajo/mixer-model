# Mixer Model

Motor 3D em Rust para criar e corrigir figuras de impressão. Sem IA dentro.
Plano: `PLANO.md`. Dele, leia só "Decisões que valem para tudo" e a etapa da vez. Faça uma etapa por conversa, na ordem, e marque `[x]` só no que foi testado.
Código: ache o arquivo no `MAPA.md` e leia só o trecho, sem abrir pasta inteira.

## Regras
- **Tudo roda pelo `./dev`** (Docker). Não instale nada na máquina.
- Durante o trabalho: `./dev rapido` (só o que mudou) ou `./dev rapido NOME`. Antes de dizer que terminou: `./dev teste` inteiro, uma vez.
- Todo código novo ganha teste unitário em `testes/`. O `./dev teste` reprova arquivo com menos de 90% das linhas testadas; `./dev cobertura` mostra o que falta.
- Arquivo em Rust começa com `//!` dizendo para que serve. Criou arquivo, comando ou operação: `./dev mapa`. Mapa velho reprova no `./dev teste`.
- Biblioteca nova: licença livre aceita em `deny.toml`, depois `./dev baixar`. É o único passo com internet.
- `/home/andrs/Projetos/imaginu-3d` é outro projeto: só leitura até a etapa 14. Ele vai usar o motor por versão publicada em `github.com/AndrArajo/mixer-model`, nunca por esta pasta nem por cópia de código.
- `casos/` tem modelos de cliente: não vai para o Git nem para serviço nenhum.
- Não copie nem traduza código do Blender (GPL). O Blender só existe no contêiner `conversor`.
- Commit e push só quando o André pedir. Responda em português simples e curto.

## Decisões
- Só triângulos; peça por fórmula só a partir da etapa 8B. 1 unidade = 1 mm, Z para cima, chão em Z = 0, figura olhando para -Y.
- Posição em `f32`, conta em `f64`. Mesma entrada, mesma saída, com qualquer número de núcleos.
- Mesmos nomes de operação do `imaginu-3d` (`engrossar`, `reparar_furos`...).
- Toda operação nasce com limites em mm, área permitida, conferência e caso de teste.
- Resposta padrão: números, até 10 linhas. Imagem só quando pedida ou fora do limite.
- Na dúvida, o motor pergunta ou recusa; nunca adivinha a área.
- Número de impressão (parede, folga, camada, material) não fica no código: vem da configuração, que quem usa muda de fora (etapa 7).

## Pastas
`motor` biblioteca (`src` em pastas por assunto: `geometria`, `medir`, `imagem`, `area`, `pedido`, `operacoes`, `montagem`, `versoes`, `externo`, `configuracao`, `arquivos`; arquivo novo entra numa delas, nunca solto na raiz, e o nome público sai do `lib.rs`) · `cli` comando `mixer`, também em pastas por assunto · `servidor` (etapa 13) · `plugins` programas à parte, que só propõem (`plugins/LEIA.md`) · `trabalhos` versões dos modelos, fora do Git · `conversor` `.blend` para `casos/` · `fatiador` abre e fatia o que o motor exporta, só para conferir · `testes` testes unitários de tudo, nas mesmas pastas do código, e `testes/scripts`, o que o `./dev` roda (os com modelo real ficam em `motor/tests`)
