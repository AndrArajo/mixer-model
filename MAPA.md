# Mapa do código

Gerado por `./dev mapa`; não edite à mão. Ache aqui o arquivo, procure o nome nele com
`grep -n` e leia só o trecho. Os nomes públicos do motor estão em `motor/src/lib.rs`.

## Comandos (`cli/src`)

- `apoio/config.rs`: Comando `config` e a configuração que vale para todos os outros: a do motor, a da pasta de quem usa, a do trabalho e o que veio na linha de comando. Comandos: `config`.
- `apoio/figura.rs`: Abre a figura e guarda a análise dela ao lado do arquivo.
- `apoio/mod.rs`: O que os comandos dividem: a figura aberta, as opções, a configuração e a saída.
- `apoio/opcoes.rs`: Separa o que veio na linha de comando.
- `apoio/saida.rs`: Como um comando termina: o que ele diz e o código de saída.
- `areas/area.rs`: Comandos de área: as partes da figura, os nomes delas e o pedido por descrição. Comandos: `partes`, `etiquetas`, `nomear`, `area`, `dividir`, `juntar`.
- `areas/mod.rs`: Comandos de área: achar, dar nome e escolher à mão.
- `areas/regiao.rs`: Comando `regiao`: criar, listar e apagar áreas com nome. Comandos: `regiao`.
- `areas/selecionar.rs`: Comando `selecionar`: escolher vértices, arestas ou faces à mão e guardar o grupo. Comandos: `selecionar`.
- `fora/insumos.rs`: Comando `insumos`: o pacote de uma área para um programa de fora. Comandos: `insumos`.
- `fora/mod.rs`: Comandos para os programas de fora.
- `fora/plugin.rs`: Comando `plugin`: listar, testar, rodar e cancelar programas de fora. Comandos: `plugin`.
- `impressao/entrega.rs`: Comando `exportar`: a versão conferida vira arquivo de impressão. Comandos: `exportar`.
- `impressao/imprimir.rs`: Comandos do que atrapalha a impressão: o diagnóstico, o logo e a primeira camada. Comandos: `imprimir`, `logo`, `primeira`.
- `impressao/mod.rs`: Comandos de peças e impressão: encaixes, o que atrapalha imprimir e a entrega.
- `impressao/pecas.rs`: Comandos das peças que se encaixam: a folga entre elas, a montagem, os cortadores, o cupom de teste e a zona livre. Comandos: `pecas-conferir`, `montagem`, `pecas-campo`, `cupom`, `livre`.
- `impressao/projeto.rs`: Comando `conferir-projeto`: todas as peças, encaixes e zonas livres num veredito só. Comandos: `conferir-projeto`.
- `main.rs`: Comando `mixer`. Comandos: `info`, `importar`, `casos`.
- `olhar/itens.rs`: Várias peças de vários arquivos numa imagem, cada uma com nome e cor.
- `olhar/lado.rs`: A imagem de antes e depois: as mesmas vistas de cada figura, uma linha para cada uma.
- `olhar/medir.rs`: Comandos que respondem com números. Comandos: `analisar`, `pre-analisar`, `rugosidade`, `frestas`, `secao`, `degrau`.
- `olhar/mod.rs`: Comandos que medem e mostram a figura, sem mudar nada.
- `olhar/ver.rs`: Comandos de imagem: `render`, `montar`, `ponto` e `regua`. Comandos: `ponto`, `regua`, `render`, `montar`.
- `olhar/vitrine.rs`: Comando `vitrine`: a peça de cima, de baixo e o corte montado com a contraparte, numa imagem só, para mostrar a quem vai aprovar. Comandos: `vitrine`.
- `pedidos/arquivo.rs`: Comando `figura`: compara a figura com o arquivo dela, `figura.txt`, e, quando se pede, faz o que falta dentro dos limites dele. Comandos: `figura`.
- `pedidos/fechar.rs`: Comando `fechar-local`: enche o vão ou o furo em volta de um ponto e grava a versão. Comandos: `fechar-local`.
- `pedidos/linha.rs`: Comando `linha`: o pedido escrito curto, com a área, a condição e uma ação ou várias.
- `pedidos/mod.rs`: Comandos do nível de cima: pedir, escrever uma linha, seguir o arquivo da figura, consertar e fechar um vão.
- `pedidos/ordens.rs`: O que as ordens da linha fazem, como `comparar v01 com v03` e `aceitar P3 porque "..."`.
- `pedidos/pedir.rs`: Comando `pedir`: o nível de cima, com um verbo, a área e os números. Comandos: `pedir`.
- `pedidos/problemas.rs`: Comandos `problemas` e `consertar`: a lista do que está errado, com um código para cada coisa, e o conserto que mede de novo e repete. Comandos: `problemas`, `consertar`.
- `pedidos/teclado.rs`: De onde vêm as linhas do terminal: do teclado, com setas e Tab, ou de um arquivo.
- `pedidos/terminal.rs`: O terminal da linha: `linha NOME` sem pedido. Comandos: `linha`.
- `pedidos/treino.rs`: O treino da linha: uma cópia que some no fim, e um arquivo com o que se digitou, o que o motor respondeu e o que ele não entendeu.
- `pedidos/variar.rs`: Vários valores numa linha só: ensaia cada um sem mudar nada, e guarda as linhas para o `escolher` de depois.
- `saber/diario.rs`: Comandos do que ficou anotado: `diario`, `historico` e `ver`, que mostra um pedaço de um JSON. Comandos: `ver`, `diario`, `historico`.
- `saber/manual.rs`: Comandos que contam o que o motor sabe fazer: `ref`, `decidir` e `mapa`. Comandos: `ref`, `decidir`, `mapa`.
- `saber/mod.rs`: Comandos que só respondem ou anotam.
- `versoes/biblioteca.rs`: Comando `biblioteca`: guardar uma peça para usar em outros trabalhos. Comandos: `biblioteca`.
- `versoes/combinado.rs`: O que fica combinado num trabalho: área travada, área liberada e medida com origem. Comandos: `travar`, `aceitar-zona`, `medida`.
- `versoes/julgar.rs`: Comandos que julgam uma versão: `comparar`, `validar`, `revisar` e `criterio`. Comandos: `comparar`, `validar`, `revisar`, `criterio`.
- `versoes/mod.rs`: Comandos do trabalho: criar, mudar, julgar e combinar o que não muda.
- `versoes/sessao.rs`: Comandos que mantêm a figura na memória: `sessao`, com vários pedidos seguidos, e `ensaiar`, que compara opções sem criar versão. Comandos: `ensaiar`, `sessao`.
- `versoes/trabalho.rs`: Comandos que criam, mudam e entregam versões. Comandos: `novo`, `corrigir`, `desfazer`, `refazer`, `versoes`, `estado`, `descartar`.

## `motor/src/area`

Onde mexer: áreas com nome e o que um pedido pode mudar.

- `amostras.rs`: Uma área guardada por amostras da superfície: ponto, para onde ele olha e de quem ele é.
- `busca.rs`: Acha na figura a área que o pedido descreve.
- `cor.rs`: Cor como o olho vê, e o nome dela em português.
- `esquecida.rs`: O pedaço que ficou ao lado da área e parece dela: sem nome, da mesma cor ou quase todo cercado por ela.
- `frase.rs`: O pedido escrito por gente, como `camisa + costas - gola`, vira uma conta de áreas.
- `grupo.rs`: O grupo guardado de uma seleção: o lugar e o peso de cada canto, compactos no arquivo, e como achá-los de novo na malha.
- `guia.rs`: Troca a área que uma pessoa descreveu pela superfície dela na figura de agora, e confere o que se esperava.
- `lado.rs`: Lado é sempre o da figura, que olha para -Y e tem a direita em -X.
- `leitor.rs`: Lê o pedido escrito, como `camisa + costas - gola`: separa as palavras, conhece os nomes e monta a conta de `frase.rs`.
- `mapa.rs`: O mapa da figura: as partes em que ela se divide e o nome que alguém deu a elas.
- `onde.rs`: Onde uma operação age: as faces da área pedida e quanto cada vértice dela acompanha a mudança.
- `partes.rs`: Divide a superfície em partes, só com conta: casca solta, vinco, afinamento, cor e material.
- `passo.rs`: A seleção em texto: `caixa:10,10,80,60`, `-borda` ou `crescer:2` viram um passo dela.
- `pele.rs`: A pele de uma peça: quem encosta em quem e quanto se anda por cima dela.
- `recibo.rs`: O recibo de uma área: o que ela pegou, em palavras e em números, e se é isso que se esperava.
- `regiao.rs`: Área com nome.
- `selecao.rs`: Selecionar à mão: vértices, arestas ou faces, por gesto na imagem ou por critério.
- `terreno.rs`: A figura pronta para se achar área nela.
- `travadas.rs`: As áreas travadas que uma operação precisa respeitar: a quantos mm de cada uma estão os vértices de uma peça.
- `zona.rs`: A área permitida: onde um plano pode mexer, e o que nele está travado.

## `motor/src/arquivos`

Leitura e gravação.

- `caso.rs`: Leitura dos casos reais gravados pelo conversor (formato em `conversor/converter.py`).
- `glb.rs`: GLB guarda metros com Y para cima; aqui é milímetro com Z para cima.
- `mixer.rs`: Formato próprio.
- `npz.rs`: Tabelas do NumPy: um `.npy` sozinho ou várias num `.npz`.
- `obj.rs`: Lê e grava `.obj`, com o `.mtl` e as imagens.
- `ply.rs`: Lê e grava `.ply`, em texto ou binário.
- `stl.rs`: Lê e grava `.stl`.
- `tmf.rs`: 3MF: um zip com um XML dentro.

## `motor/src/configuracao`

O que se muda de fora sem mexer no motor: impressora, material, encaixes e regras.

- `camadas.rs`: A configuração em camadas: motor, projeto, trabalho e pedido.
- `encaixe.rs`: Os encaixes: a folga de cada tipo, o pino, o cupom de teste e o rigor da conferência entre peças.
- `perfil.rs`: O perfil: a impressora, o bico, a camada e o material, em números.
- `regra.rs`: As regras de impressão: uma medida, um limite, uma força e, se for o caso, uma área.

## `motor/src/escultura`

Esculpir com pincel: do traço até a malha, mexendo só no pedaço tocado.

- `barro.rs`: O barro: uma peça aberta para esculpir.
- `blocos.rs`: Busca que se atualiza aos poucos: as faces em blocos de vizinhas, cada um com a sua caixa.
- `borda.rs`: A borda das áreas travadas perto do pincel: quem não anda, quem anda menos e por causa de qual trava.
- `caminho.rs`: O traço: de alguns pontos até a lista de batidas do pincel.
- `lascas.rs`: A lasca: a face tão fina que vira do avesso com quase qualquer diferença de caminho entre os cantos.
- `pinceis.rs`: Os pincéis salvos em `pinceis.json`, e como um traço diz qual usa.
- `pincel.rs`: O pincel, como se escreve e se salva, e o carimbo, que é uma batida dele na superfície.
- `queda.rs`: A queda do pincel: quanto cada ponto acompanha, do centro até a borda do carimbo.
- `simetria.rs`: A simetria do traço: espelhos em X, Y e Z e giros em volta de um eixo.
- `tracar.rs`: Do traço escrito até a malha: encosta cada batida na superfície, repete pela simetria e entrega ao barro.

## `motor/src/externo`

A porta para programas de fora, que recebem insumos e só propõem.

- `esforco.rs`: O pacote `fisica` dos insumos, o que o pedido prende, empurra ou derruba, e a resposta com um valor por vértice.
- `examinador.rs`: Detector e validador: programas de fora que olham a figura inteira e dizem o que está errado.
- `ficha.rs`: A ficha de um plug-in: quem ele é, o que oferece, o que recebe e o que pode mudar.
- `insumos.rs`: Insumos: a área escolhida num pacote que qualquer programa consegue usar, e o encaixe para trazer o resultado de volta ao lugar.
- `plugin.rs`: Plug-ins: programas à parte, em qualquer linguagem.

## `motor/src/formula`

A peça por fórmula: formas, medidas com nome e contas, que só viram triângulos na hora de juntar, conferir ou exportar.

- `apelidos.rs`: Os nomes da linha dentro de `passos`: `topo` é o `diametro_topo` do cone, e `x` é o primeiro número de `posicao`.
- `contas.rs`: As medidas da fórmula: cada nome vira um número, e o que não dá certo é recusado aqui, com o nome e o motivo.
- `contorno.rs`: Contorno plano feito de linhas e arcos, com furos, e a troca dos arcos por lados retos com o erro sempre para o lado da folga.
- `fora_da_caixa.rs`: O que uma parte por fórmula mudou longe dela: refazer a peça pode trocar os triângulos em volta, mas fora da caixa da parte a superfície tem de ser a mesma.
- `formas.rs`: Cada forma da fórmula vira um sólido fechado de triângulos, com conta em `f64`.
- `gerar.rs`: Da fórmula aos triângulos: cada passo vai para o lugar dele e entra na conta, em `f64`.
- `guarda.rs`: O que acontece com a peça por fórmula quando uma operação de malha passa por ela: levada de lugar, a fórmula vai junto; esculpida, só na casca da peça mista.
- `letras.rs`: As letras de um arquivo de fonte viram contornos, guardados na própria fórmula: a peça se refaz igual em outra máquina, sem o arquivo.
- `levadas.rs`: As partes que uma troca de medida só levou de um lugar para outro: a mesma forma, sem mudar nada nela.
- `lisa.rs`: A peça com cada rosca trocada por um cilindro liso, só para medir a parede: a ponta do fio acaba em nada, e não é a parede da peça.
- `lista.rs`: As medidas das peças por fórmula de uma figura, uma a uma: quanto valem, de que conta saem, de onde vieram e se alguém confirmou.
- `mista.rs`: A peça mista: a casca é malha, e se esculpe; os passos exatos entram por último, por cima dela.
- `modelo.rs`: O texto com medidas dentro: `{aro:.1f}` vira 25.5, e trocar a medida refaz as letras.
- `mudar.rs`: Trocar medida, levar a peça de um lugar para outro e dizer em mm o que mudou.
- `na_pele.rs`: O contorno deitado na pele curva da figura: sulco, relevo ou só pintura.
- `qual_peca.rs`: Trocar uma medida sem dizer a peça: vale para todas as que a têm, se nelas o valor é o mesmo.
- `real.rs`: O objeto real em que uma peça encaixa, a contraparte dela, guardado no mesmo trabalho: usa as medidas da peça pelo nome, muda e anda junto com ela, e nunca vai para a impressora.
- `rosca.rs`: A rosca: uma barra com o perfil básico de 60 graus.

## `motor/src/geometria`

A figura em triângulos e as contas de espaço que o resto usa.

- `alisamento.rs`: Alisar com conta: a média dos vizinhos, passo a passo, e o sistema de equações que acha de uma vez a superfície mais lisa entre pontos presos.
- `arvore.rs`: Árvore de busca da malha: raio, ponto mais perto e "está dentro?".
- `boneco.rs`: O boneco de cubinhos dos testes e do treino: conhecido até o último milímetro, e de ninguém.
- `campo.rs`: Volume em grade: a distância até a superfície, negativa dentro, guardada em blocos só perto dela.
- `cena.rs`: A cena: as peças, com lugar, pai, materiais e imagens.
- `cruzar.rs`: Faces que se atravessam só onde a malha mudou, e o recuo de quem atravessou.
- `espelho.rs`: O plano do espelho entre duas áreas parecidas, como o olho direito e o esquerdo.
- `formas.rs`: Formas simples de medida conhecida, usadas nos testes.
- `grade.rs`: Pontos guardados em cubinhos, para achar vizinhos e juntar pontos próximos.
- `lascas.rs`: Lascas: triângulos finos demais que uma conta deixa na emenda.
- `malha.rs`: A malha de triângulos de uma peça, e a conferência e as medidas básicas dela.
- `obra.rs`: A malha enquanto é mudada: em coordenadas da cena, com conta em `f64`, e levando junto cor, UV, material e aresta viva.
- `pintura.rs`: A pintura de faces e vértices novos: cor, UV e material vêm do ponto mais perto da malha de antes.
- `poligono.rs`: Corta em triângulos um polígono quase plano, com furos ou não.
- `prontas.rs`: As formas prontas para começar uma peça: em mm, paradas no chão e com o meio em X = 0 e Y = 0.
- `recorte.rs`: O pedaço de uma peça perto de uma caixa.
- `solda.rs`: Junta os vértices que estão exatamente no mesmo lugar.
- `solidos.rs`: Conta de sólidos: unir, subtrair, intersectar e cortar por plano, com o Manifold.
- `sombra.rs`: Para onde cada canto olha no desenho: liso, facetado ou com quina nas arestas vivas.
- `vizinhanca.rs`: Quem é vizinho de quem na malha: arestas e as faces de cada uma.

## `motor/src/imagem`

Da figura para a imagem, e da imagem de volta para a figura.

- `camera.rs`: De onde se olha a figura, e a conta entre ponto da figura e ponto da imagem.
- `desenho.rs`: Imagem da figura sem placa de vídeo: cinza, textura, arame, mapa de cor e corte.
- `etiquetas.rs`: A figura com cada parte de uma cor e com etiqueta, e o caminho de volta: o clique, a caixa ou o traço na imagem vira o mesmo pedido que se escreveria.
- `mapas.rs`: Mapas de cor sobre a figura (espessura, diferença, problemas) e mapas da vista para uso fora do motor (profundidade, normal, máscara, área, curvatura).
- `olhar.rs`: Do ponto da imagem para o ponto da figura, e medidas entre pontos.
- `pincel.rs`: Pinta pedaços de uma imagem de cor.
- `raster.rs`: Pinta os triângulos na tela e guarda, em cada ponto, qual ficou na frente.
- `tela.rs`: Imagem pronta: texto, colagem e arquivo PNG com os dados da câmera dentro.
- `textura.rs`: Leitura das imagens de cor.

## `motor/src/medir`

O que se mede numa figura: defeitos, impressão e superfície.

- `analise.rs`: A análise completa de uma figura, peça por peça.
- `camada.rs`: O que muda quando a peça vira camadas: o lado que vai para a mesa, a escada numa face grande quase deitada e o pino em pé que quebra entre uma camada e outra.
- `defeitos.rs`: Defeitos da malha: furos, arestas ruins, cascas, faces sem área e faces que se atravessam.
- `fisica.rs`: O corpo de cada peça para quem faz conta de queda e de esforço: massa, centro, inércia, apoio e onde as peças se encostam.
- `impressao.rs`: Medidas de impressão: parede, saliência fina, balanço, apoio e equilíbrio.
- `primeira.rs`: A primeira camada antes de imprimir: onde ela encosta na mesa e quanto dos furos e rebaixos dela continua aberto depois do brim.
- `regras.rs`: As medidas que uma regra de impressão pode usar, a conta de cada uma e o que se diz quando ela passa do limite.
- `superficie.rs`: Medidas de superfície: rugosidade, degrau, frestas e seção.

## `motor/src/montagem`

Peças que se encaixam: a folga entre elas, o caminho da montagem, o que nada pode invadir, os cortadores, o cupom de teste e o logo.

- `caminho.rs`: A montagem em movimento: a peça sai pelo caminho do encaixe, em linha reta ou girando, e a conta diz onde ela bate.
- `conjunto.rs`: A conferência de duas peças que acabaram de ser separadas ou encaixadas: fechadas, com o mesmo volume somado, com a folga pedida e com caminho para montar.
- `cortador.rs`: Os cortadores que dividem a figura em peças: cada ponto do espaço fica com a área que está mais perto dele, e a fronteira vira um sólido fechado.
- `corte.rs`: O corte que separa uma área do resto da figura: por que plano ele passa, se a emenda aparece de frente, que espessura há ali e onde cabem os pinos.
- `cupom.rs`: O cupom de teste: só a fatia do encaixe, com uma folga em cada furo e o número dela em relevo, para imprimir em minutos e descobrir qual serve.
- `entre.rs`: A folga entre duas peças: a menor e a típica, por lado, onde elas se encostam, o vão no contato, o volume que dividem e o que ficou solto no meio.
- `fase.rs`: A fase da rosca: em que ponto do passo as duas peças cabem uma na outra.
- `livre.rs`: Zona livre: um espaço em que nada entra, ou uma distância que nada passa, como "o cabelo fica a 0,5 mm do óculos".
- `logo.rs`: Logo a partir de uma imagem: acha o eixo do traço e refaz tudo com a largura que o bico consegue, o que salva imagem pequena.
- `projeto.rs`: A conferência de um projeto inteiro num pedido só: cada peça como vai para a mesa, cada encaixe com a contraparte dele e o que não pode ser invadido.
- `propor.rs`: Onde vale a pena cortar a figura para imprimir: cada parte do mapa que tem motivo para ser outra peça, com o contato, a espessura e se a emenda aparece.

## `motor/src/operacoes`

As operações do motor, cada uma com o seu contrato.

- `apoio.rs`: Os apoios de quem edita: ponto de referência, direção, eixo da peça, da vista ou da normal, ímã e o desenho da queda.
- `de_fora/entrada.rs`: O que vem calculado de fora: posições novas, malha nova, casca nova, a escultura feita no Blender e peça de outro arquivo. Operações: `aplicar_posicoes`, `mover_vertices_npz`, `transferir_posicoes_escala`, `substituir_malha_npz`, `inserir_casca_npz`, `apagar_faces_pontos`, `aplicar_escultura`, `trazer`.
- `de_fora/logo.rs`: A imagem do logo gravada direto na peça, com o traço que o bico consegue. Operações: `gravar_logo`.
- `de_fora/mod.rs`: O que vem calculado de fora: malha, escultura, peça de outro arquivo, sólido e imagem de logo.
- `de_fora/trocas.rs`: A base da figura: fundo plano, logo gravado, e tampa, disco ou peça inteira trocados por um sólido calculado fora. Operações: `achatar_base`, `gravar_npz`, `trocar_base_npz`, `trocar_tampa_npz`, `trocar_peca_npz`.
- `entre_pecas/destacar.rs`: Tirar uma área da figura e fazer dela outra peça, com tampa dos dois lados. Operações: `destacar`.
- `entre_pecas/encaixar.rs`: O encaixe entre peças: pinos soltos ou fixos com o furo deles, face de contato refeita e superfície assentada depois do corte. Operações: `pinos`, `refazer_face_npz`, `assentar_superficie_npz`.
- `entre_pecas/mod.rs`: As peças como objetos: criar outra a partir de uma área, dividir, encaixar e arrumar na cena.
- `entre_pecas/pecas.rs`: As peças como objetos: duplicar, juntar, separar, arrumar na cena e esconder. Operações: `duplicar`, `juntar`, `separar`, `apagar_peca`, `renomear`, `parentear`, `agrupar`, `mudar_origem`, `aplicar_transformacao`, `alinhar`, `apoiar_no_chao`, `esconder`, `travar_peca`.
- `entre_pecas/repartir.rs`: Dividir a figura em peças que se encostam: por cortadores, por altura ou passando um pedaço de uma para a outra. Operações: `separar_pecas`, `separar_acima_de_z`, `transferir_volume`, `mesa`.
- `forma/copiar.rs`: Copiar para uma área a forma ou a cor de outro lugar: do outro lado de um espelho, ou da mesma área em outro arquivo, que pode ser uma versão antiga. Operações: `copiar_superficie`, `copiar_cor`.
- `forma/deformar.rs`: Os modificadores de forma: imagem em relevo, projeção, gaiola, dobrar, torcer, afunilar e seguir curva. Operações: `deslocar_por_imagem`, `projetar`, `gaiola`, `torcer`, `afunilar`, `dobrar`, `seguir_curva`.
- `forma/escalar.rs`: Aumenta ou diminui a figura, uma peça ou uma área. Operações: `escalar`.
- `forma/espelhar.rs`: Espelhar uma peça inteira ou copiar o outro lado da figura para uma área. Operações: `espelhar`, `espelhar_regiao`.
- `forma/mod.rs`: Muda o lugar dos vértices ou repete a peça, sem refazer a malha.
- `forma/mover.rs`: Mover, girar, puxar e inflar, na figura, numa peça ou numa área. Operações: `girar`, `puxar`, `inflar`, `transformar`.
- `forma/repetir.rs`: Copiar a peça inteira nela mesma: espelho com costura no meio, fila e roda. Operações: `espelho`, `repetir`.
- `forma/traco.rs`: Esculpir com traços de pincel: a operação que leva o traço até a peça. Operações: `traco`.
- `malha/alisar.rs`: Alisar com o sistema de equações: vinco, faixa áspera e a emenda de um tubo no corpo. Operações: `fairing_local`, `emenda_tubo_smin`.
- `malha/arrumar.rs`: Arrumar a malha: juntar vértices, tirar o que não presta, colapsar, dissolver, apagar e fechar um furo comum. Operações: `unir_por_distancia`, `limpar`, `colapsar`, `dissolver`, `apagar`, `preencher_buracos`.
- `malha/corte.rs`: Cortar e dividir: plano, faca por linha, subdividir, virar aresta, ligar vértices, rasgar e simetrizar. Operações: `cortar_plano`, `cortar_linha`, `ligar_vertices`, `subdividir`, `virar_aresta`, `rasgar`, `simetrizar`.
- `malha/desencostar.rs`: Superfícies que se tocam na mesma aresta. Operações: `desencostar`.
- `malha/furos.rs`: Consertar onde a malha está quebrada: arestas ruins, furos difíceis, tampas ásperas e faces que se atravessam. Operações: `reparar_furos`, `refinar_tampa`, `costurar_npz`, `remendar_local`, `limpar_intersecoes`.
- `malha/mod.rs`: Mexe nos triângulos: arrumar, consertar, cortar, alisar e refazer.
- `malha/normais.rs`: Para onde as faces olham: consertar o lado de cada casca ou inverter a área. Operações: `normais`.
- `malha/refazer.rs`: Trocar os triângulos sem trocar a forma: refazer a malha por volume e reduzir a conta. Operações: `remesh_voxel`, `decimar`.
- `malha/sobras.rs`: O que ficou solto na figura: cascas pequenas e fragmentos. Operações: `apagar_cascas_pequenas`, `remover_fragmentos`.
- `malha/subdividir_liso.rs`: Subdivisão lisa, de Catmull e Clark: mais triângulos e a forma arredondada. Operações: `subdividir_liso`.
- `malha/superficie.rs`: A pele da peça: suavizar, achatar, sombreado e aresta viva. Operações: `suavizar`, `achatar`, `sombrear`, `aresta_viva`.
- `pilha.rs`: A pilha de modificadores: operações que valem enquanto estão ligadas, sem mexer na malha guardada. Operações: `modificar`.
- `registro.rs`: A lista das operações do motor, na ordem em que o manual as mostra.
- `selecao.rs`: O que as operações de malha escolhem dentro da área: faces planas juntas, arestas com quina e a prova de que nenhuma face virou.
- `solido/criar.rs`: Peça nova a partir de uma forma pronta. Operações: `criar`.
- `solido/mod.rs`: Cria, soma e tira volume: formas prontas, sólidos, parede e vão.
- `solido/parede.rs`: A espessura da peça: engrossar só onde ela é fina e deixar oco com parede certa. Operações: `engrossar`, `casca`.
- `solido/por_formula.rs`: Peça por fórmula: criar, juntar com a figura, trocar medida, esculpir só a casca e virar malha. Operações: `peca_formula`, `juntar_formula`, `trocar_medida`, `esculpir_casca`, `virar_malha`.
- `solido/solidos.rs`: As operações de sólido: somar e tirar formas, juntar e descontar peças inteiras, cortar a figura em duas com pino de encaixe e fundir um sólido calculado fora. Operações: `adicionar_forma`, `remover_forma`, `booleana`, `dividir`, `fechar_npz`.
- `solido/vao.rs`: Fechar vão estreito e tirar o que é fino demais, pelo volume, e abrir uma fresta. Operações: `fechar_sdf`, `fresta`.
- `solido/volume.rs`: Criar volume a partir da superfície: extrudar, inserir, chanfrar, dar espessura, ligar bordas, preencher e envoltória. Operações: `extrudar`, `inserir_face`, `chanfrar`, `dar_espessura`, `ligar_bordas`, `preencher`, `envoltoria`.

## `motor/src/pedido`

O pedido, do JSON à conferência do que mudou.

- `conferencia.rs`: A conferência que roda depois de cada operação.
- `contrato.rs`: O contrato: cada operação declara nome, parâmetros, limites, o que altera e o que exige.
- `de_pecas.rs`: Pedidos sobre as peças: passar um pedaço de uma para outra, ligar um pedaço solto ao corpo e dizer que face vai para a mesa da impressora.
- `diferenca.rs`: O que mudou de uma malha para outra: que pontos saíram do lugar, quanto, e que face de antes é igual a cada uma de depois.
- `esquema.rs`: Confere um JSON contra o esquema publicado pelo contrato e explica o esquema em português.
- `figura/escritor.rs`: Escreve o arquivo da figura de volta.
- `figura/leitor.rs`: Lê o arquivo da figura, uma linha de cada vez.
- `figura/mod.rs`: O arquivo da figura: como ela precisa ficar, até onde o motor pode ir sozinho e o que se entrega.
- `linha/ajuste.rs`: Troca o que foi escrito numa linha pelo que o campo espera: a conta vira número, `P1` vira lista de um.
- `linha/completar.rs`: O que pode vir depois de meia linha, para a tecla Tab, e a palavra que se quis escrever, para o erro.
- `linha/condicao.rs`: A condição de uma linha, como `parede < 0.8 e não em "rosto"`: lê, escreve de volta e diz se uma parte passa.
- `linha/conta.rs`: Conta simples num valor, como `parede_min + 0.4`: números, nomes de medidas, `+ - * /` e parênteses.
- `linha/direta.rs`: A área que não vai em palavras: o código curto de uma já conferida (`A3`), um ponto exato da malha ou o clique numa imagem que o motor gravou.
- `linha/escritor.rs`: Escreve a linha a partir do pedido.
- `linha/leitor.rs`: Lê a linha escrita.
- `linha/letras.rs`: Corta a linha em palavras, números, textos entre aspas, JSON e sinais, e anda por eles.
- `linha/mod.rs`: A linha: o pedido escrito curto, como `em "capa" onde parede < 0.8: engrossar ate=1.2`.
- `linha/opcao.rs`: A linha pronta de uma opção: o que o motor sugere quando recusa vira o próximo pedido, sem ninguém escrever tudo de novo.
- `linha/ordem.rs`: As ordens da linha: o que não mexe numa área, como `comparar v01 com v03` e `ir para v03`.
- `linha/pergunta.rs`: A pergunta de uma linha: `mostrar nome, parede de partes onde parede < 1.2 até 5`.
- `linha/variar.rs`: Vários valores numa linha só: `simular em "capa": engrossar ate={1.2 | 1.6}` vira uma linha para cada valor.
- `parecidos.rs`: Pedidos que olham para outra área ou outra versão: igualar ao outro lado, trazer como estava numa versão, levar para um ponto exato e aumentar só um pouco.
- `plano.rs`: O plano: um pedido em JSON, no mesmo formato do projeto antigo.
- `por_formula.rs`: Os pedidos da peça por fórmula: construir, trocar uma medida, esculpir só a casca e contornar uma área da figura.
- `simples.rs`: Os oito pedidos simples do motor: consertar, separar, unir, engrossar, alisar, mover, encaixar e preparar.
- `verbos.rs`: Os pedidos simples, o nível de cima: "engrossar o indicador até 1,6 mm".

## `motor/src/versoes`

O trabalho de uma figura: sessão, versões, critério, medidas e entrega.

- `aceitos.rs`: O problema que a pessoa olhou e aceitou, com o motivo.
- `biblioteca.rs`: Peças prontas para usar em qualquer trabalho: bases, pinos e acessórios.
- `buscas.rs`: Busca com nome: `chamar "pontas finas" = partes onde parede < 0.8`.
- `consertar.rs`: Consertar problemas da lista, medir de novo e repetir.
- `cuidados.rs`: O que não pode ser ligado nem mudado no fatiador, em até cinco linhas: vai ao lado do arquivo entregue, para quem imprime não desfazer sem querer o que a peça precisa.
- `cumprir.rs`: Faz o que falta para a figura ficar como o arquivo dela manda, e só isso.
- `curtas.rs`: O código curto de uma área conferida (`A3`), e a troca do que só a figura de agora sabe dizer (código, ponto, número ou clique) por uma zona comum.
- `data.rs`: Data e hora em texto, sem biblioteca.
- `escolher.rs`: Escolhe as partes da figura que passam na condição de uma linha, como `parede < 0.8`, e devolve a área delas em palavras, que qualquer pedido entende.
- `exame.rs`: O exame de uma figura: a análise com as regras de quem configurou, o que os plug-ins escolhidos por ele acham, e a lista de problemas que sai disso.
- `exportar.rs`: Entrega: grava os arquivos de impressão, com cada peça deitada na mesa dela, e confere o que foi gravado.
- `falta.rs`: Compara a figura com o arquivo dela: regra por regra, o que passa, o que falta, quanto, onde e as linhas que consertam.
- `imprimir.rs`: O diagnóstico de impressão por área: o que está errado, onde e o conserto de cada coisa, num plano que só mexe onde precisa.
- `medida.rs`: Medida com origem: de onde veio o número e se alguém confirmou.
- `mostrar.rs`: Responde às perguntas de uma linha: só as colunas e as linhas pedidas.
- `pedir.rs`: Atender um pedido simples do começo ao fim: montar o plano, ensaiar, conferir o encaixe, consertar e, quando não dá, dizer por quê e o que dá.
- `problemas.rs`: A lista de problemas de um trabalho.
- `refeitos.rs`: Os passos de umas versões, feitos de novo em cima de outra.
- `revisao.rs`: O critério de um trabalho: o que uma versão precisa cumprir além de não quebrar.
- `seguir.rs`: Faz o que uma linha pede: um passo depois do outro, na figura da sessão.
- `sessao.rs`: A sessão: o modelo fica na memória e recebe um pedido atrás do outro.
- `trabalho.rs`: Um trabalho: uma figura, as versões dela e tudo que já se tentou.
- `uma.rs`: O que se mede de um pedaço da figura, seja uma parte, uma peça ou uma área: é o que as condições, as perguntas e as contas de uma linha usam.

## Testes

- `testes`: comum
- `testes/cli`: comando, principal
- `testes/cli/apoio`: config, figura, opcoes, saida
- `testes/cli/areas`: area, regiao, selecionar
- `testes/cli/fora`: insumos, plugin
- `testes/cli/impressao`: entrega, imprimir, parede_aceita, pecas, projeto
- `testes/cli/olhar`: lado, medir, ver, vitrine
- `testes/cli/pedidos`: arquivo, fechar, linha, ordens, pedir, problemas, terminal, treino, variar
- `testes/cli/saber`: diario, manual
- `testes/cli/versoes`: combinado, do_zero, julgar, sessao, trabalho
- `testes/conversor`: teste_converter, teste_referencia
- `testes/fatiador`: teste_fatiar
- `testes/motor`: main
- `testes/motor/apoio`: boneco, oficina
- `testes/motor/area`: amostras, busca, cor, frase, guia, lado, mapa, partes, peca_inteira, pele, recibo, selecao, terreno, travadas
- `testes/motor/arquivos`: caso, formatos
- `testes/motor/configuracao`: camadas, presos
- `testes/motor/escultura`: barro, blocos, borda, caminho, queda, simetria, tracar
- `testes/motor/externo`: esforco, examinador, ficha, insumos, plugin
- `testes/motor/formula`: apelidos, contas, contorno, dois_caminhos, fina_que_anda, fora, formas, furo_que_atravessa, gerar, letras, lista, modelo, na_pele, parede_sem_fio, pedidos, qual_peca, real, recusas, rosca, usar
- `testes/motor/geometria`: biblioteca_externa, cruzar, espelho, formas, malha, obra, pintura, poligono, recorte
- `testes/motor/imagem`: etiquetas, vistas
- `testes/motor/medir`: camada, defeitos, fisica, impressao, medidas, primeira, regras
- `testes/motor/montagem`: caminho, cortador, cupom, entre, fase, livre, logo, projeto
- `testes/motor/operacoes`: blender, na_sessao, pilha
- `testes/motor/operacoes/de_fora`: entrada
- `testes/motor/operacoes/entre_pecas`: destacar, pecas, repartir
- `testes/motor/operacoes/forma`: copiar, deformar, mover, tamanho, traco, traco_na_trava
- `testes/motor/operacoes/malha`: alisar, arrumar, corte, desencostar, furos, refazer, superficie
- `testes/motor/operacoes/solido`: criar, parede, solidos, vao, volume
- `testes/motor/pedido`: completar, conferencia, contrato, de_pecas, figura, linha, opcao, ordem, parecidos, pergunta, plano, verbos
- `testes/motor/versoes`: consertar, cuidados, do_zero, entrega, escolher, figura, imprimir, lembrados, mostrar, pedir, problemas, seguir, sessao, trabalho
- `testes/plugins`: teste_chanfrar, teste_inflar, teste_tombar
- `testes/scripts`: cobertura, empacotar, entregas, fases, mapa, partes, rapido, teste_mapa, teste_partes, tudo, um_por_processo
- `motor/tests`: casos_reais, edicao_real, fio_real, formula_real, linha_real, lista_de_areas, medidas_reais, pecas_reais, pedidos_reais, pincel_real, solidos_reais
