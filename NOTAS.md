# Notas de versão

## 0.8.2

**Pode recusar o que passava: leia antes de trocar**
- Peça por fórmula com parede fina é recusada também quando nasce num pedido só. Antes, só em passos separados.
  `aceitando parede "por quê"` continua valendo.
- Pedaço solto, e furo reto que deixa parede fina, são recusados também em passos separados e ao trocar medida.
- `trocar` sem `peca` pergunta em qual quando a mesma medida vale números diferentes. Com valores iguais, muda todas.
- Operação de peça inteira (`apagar_peca`, `renomear`, `duplicar`, `mesa` e as outras) com zona só em números e sem
  `objeto` é recusada: antes, agia em todas as peças.
- `livre --formula` recusa na hora a fórmula que não fecha. Peça ou parte com nome vazio é recusada.
- O `conferir-projeto` de projeto feito com `stl` não mudou.

**Libera o que travava**
- `aceitando parede "por quê"` passa a liberar o `exportar` NOME, só na parede das peças que o pedido mudou, como o
  `aceitar P3`. Se ela piorar, volta a travar. Trabalho antigo com a marca: `aceitar` os problemas libera.
- Peça por fórmula com rosca: a regra "fora da rosca" é medida na própria peça, sem o fio, também em `analisar`,
  `validar`, `problemas` e `exportar` NOME. Os números da peça inteira não mudam, e a análise guardada é refeita.

**Consertado**
- O mesmo desenho dá o mesmo resultado em passos separados e num pedido só: a junção de duas partes não é mais
  "fora do lugar da fórmula", e a ponta do fio da rosca não é mais "parede fina".
- `em "PEÇA": ...` vale para peça criada depois do `novo`, e `apagar_peca` e as outras agem só nela.
- Erro de medida, forma e passo diz o campo, o que vale e um exemplo; na forma, só o que falta naquela.
- `mixer medida NOME` lista também as medidas das peças por fórmula.

**Novo na peça por fórmula**
- `mixer novo --nome NOME`, sem arquivo, começa do zero.
- `altura_letra` é a altura do texto desenhado. `altura` continua sendo o corpo da fonte.
- Medida dentro do texto: `texto="{aro:.1f}"`.
- Furo sem `altura` atravessa, e continua atravessando quando a peça muda.
- Em `passos` valem os nomes da linha (`largura`, `fundo`, `topo`, `x`, `vezes`). Os de antes continuam.
- `contraparte_de=PECA`: o objeto real, que muda junto com a peça e não vai para a impressora. No `projeto.json`,
  `trabalho` + `peca` no lugar de `stl`; o JSON ganha `lidas`, com a versão usada.
- `soltas=sim` no `construir`, para peça de vários pedaços.

**Arquivos**
- Os de antes abrem e se regravam iguais. Peça com `altura_letra`, medida no texto, furo sem altura ou contraparte, e
  trabalho começado do zero, não abrem na 0.8.1: ela recusa e diz o campo.

## 0.8.1

**Novo: conferência de um projeto inteiro**
- `conferir-projeto ARQ.json --json SAIDA.json`: peças, contrapartes, zonas livres e encaixes num arquivo, um
  veredito só. Cada peça é medida deitada como diz `graus` ou `lado`, com o perfil dela. Um encaixe pode trazer a
  própria `faixa`, `alcance_mm`, `frouxo` e `sem_contato` (`impede` ou `avisa`), sem `--ajustar`.
- Rosca com `passo`: acha a fase sozinho, mede nela e conta os fios engajados. Diz também se ela sai girando.
- `montagem --passo MM` e `montagem --giro GRAUS`: rosca e baioneta. Sem `--centro`, vale o centro da peça redonda;
  se nenhuma for, pergunta.
- Todo motivo com código estável, valor, limite, unidade e lugar: lista `problemas` no relatório da análise e em
  cada encaixe. `motivos`, `impede` e `avisos` continuam como texto.
- `analisar` e `exportar` direto de um arquivo, com `--perfil`, `--lado X,Y,Z`, `--rosca` e `--saida`, sem criar
  trabalho. Lado que não assenta sai como resultado, com `mesa_errada` em `impede`.
- `vitrine`: a peça de cima, de baixo e em corte com a contraparte, cada uma na sua cor. No `render`, para
  qualquer projeto: `--pecas` (vários arquivos com nome e cor), `--miolo peca`, `--quadros`, `--sem-rotulo` e
  `--corte` por um plano qualquer.

**Novo: figura e peça descritas em texto**
- Linguagem declarativa e o arquivo da figura: `linha`, `figura` e o terminal de pedidos.
- Peça por fórmula: formas, medidas com nome, contas e folga pelo tipo de encaixe. Pedidos `construir`, `trocar`,
  `esculpir` e `contornar`, com contorno, rosca, canto, chanfro e texto.

**Configuração nova, toda opcional**
- No perfil, o bloco `rosca`: `camada_mm`, `passo_min_mm`, `fios_min` e `fios_recomendado`. **A 0.8.0 recusa um
  perfil com ele:** troque o motor primeiro e a configuração depois.
- Nas regras, `parede_abaixo_do_minimo_fora_da_rosca_pct` e `parede_abaixo_do_recomendado_fora_da_rosca_pct`: a
  parede fina sem contar o filete. Sabem onde ela fica o `conferir-projeto` e a peça por fórmula: em `analisar` e
  `exportar` de um arquivo solto com `--rosca`, saem com aviso; sem ela, a peça inteira conta.
- No tipo de encaixe, `frouxo`, `sem_contato` e `gira` (`rosca` pede o passo; `baioneta` sem ângulo avisa). Só o
  `conferir-projeto` os obedece; `pecas-conferir` continua recusando.

**Medidas que mudaram**
- Apoio com contato pequeno: vale sempre o plano mais baixo do lado guardado, com a área dele e o aviso de brim.
  Antes, um pé de 2 mm² era medido na face de cima e impedia.
- `massa_g` não mudou, e o texto agora diz que ela já desconta o preenchimento. Ao lado, `massa_impressa_g` (o mesmo
  número) e `massa_macica_g`.
- Mensagem no limite mostra casas suficientes: "0.075 mm, mínimo 0.08". O veredito é o mesmo.

**Mais rápido:** árvore de busca reaproveitada entre contas, desenho e busca de vizinhos com menos trabalho. Mesma
saída.

**Atenção para quem usa em programa**
- Toda análise guardada é refeita uma vez, porque o formato dela mudou.
- O 3MF leva a configuração do fatiador como está no perfil: a camada de rosca sai no arquivo de cuidados, e não
  dentro dele.
- Nenhum comando, campo de JSON nem código de saída saiu ou mudou.

## 0.8.0

**Medidas que mudaram**
- Parede: também é medida dentro das faces, com erro de até 0,02 mm em qualquer triangulação. Peça fina de
  poucos triângulos, que passava, agora é acusada.
- Rosca (tipo com `mede: faces`) com `--eixo`: as faces perpendiculares ao eixo não contam na folga. A folga
  menor continua olhando os filetes até a ponta. Sem `--eixo`, nada muda.
- Alcance da folga: a maior folga aceita pelo tipo e mais 0,5 mm (`encaixes.conferir.alem_mm`). Antes era 1,5 mm
  para todos. Quem escreve `encaixes.conferir.alcance_mm` continua obedecido, e cada tipo pode ter o seu
  `alcance_mm`.
- Aperto: se a faixa aceita folga negativa e a menor está nela, o volume do próprio aperto não recusa.
- Peça pequena que assenta inteira na mesa não é mais recusada: vira aviso, com brim como saída.

**Novo**
- `analisar`: parte da área abaixo da parede mínima e da recomendada. Nas regras, são as medidas
  `parede_abaixo_do_minimo_pct` e `parede_abaixo_do_recomendado_pct`.
- `engrossar` funciona em chapa de poucos triângulos.
- `pecas-conferir --json` grava o arquivo também quando não há peças perto, com esse motivo.
- `--opcao=valor` em todas as opções e `--help` em cada comando.

**Atenção para quem usa em programa**
- Código de saída, em todos os comandos: 0 passa, 1 não passa, 2 erro de uso ou de configuração. Antes, muitos
  erros de uso saíam com 1.
- Na biblioteca, `Espera::eixo` virou `Option`: `None` é "ninguém disse". Valem Z e a conta de antes.
- Nenhum comando nem campo de JSON saiu.
