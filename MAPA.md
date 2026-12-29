# Mapa do código

Gerado por `./dev mapa`; não edite à mão. Ache aqui o arquivo, procure o nome nele com
`grep -n` e leia só o trecho. Os nomes públicos do motor estão em `motor/src/lib.rs`.

## Comandos (`cli/src`)

- `area.rs`: Comandos de área: as partes da figura, os nomes delas e o pedido por descrição. Comandos: `partes`, `etiquetas`, `nomear`, `area`, `dividir`, `juntar`.
- `biblioteca.rs`: Comando `biblioteca`: guardar uma peça para usar em outros trabalhos. Comandos: `biblioteca`.
- `config.rs`: Comando `config` e a configuração que vale para todos os outros: a do motor, a da pasta de quem usa, a do trabalho e o que veio na linha de comando. Comandos: `config`.
- `entrega.rs`: Comando `exportar`: a versão conferida vira arquivo de impressão. Comandos: `exportar`.
- `fechar.rs`: Comando `fechar-local`: enche o vão ou o furo em volta de um ponto e grava a versão. Comandos: `fechar-local`.
- `figura.rs`: Abre a figura e guarda a análise dela ao lado do arquivo.
- `julgar.rs`: Comandos que julgam uma versão: `comparar`, `validar`, `revisar` e `criterio`. Comandos: `comparar`, `validar`, `revisar`, `criterio`.
- `main.rs`: Comando `mixer`. Comandos: `info`, `importar`, `casos`.
- `medir.rs`: Comandos que respondem com números. Comandos: `analisar`, `pre-analisar`, `regiao`, `rugosidade`, `frestas`, `secao`, `degrau`.
- `opcoes.rs`: Separa o que veio na linha de comando.
- `pecas.rs`: Comandos das peças que se encaixam: a folga entre elas, a montagem, os cortadores, o cupom de teste, a zona livre, o logo, a primeira camada e o diagnóstico de impressão. Comandos: `pecas-conferir`, `montagem`, `pecas-campo`, `cupom`, `livre`, `imprimir`, `logo`, `primeira`.
- `pedir.rs`: Comando `pedir`: o nível de cima, com um verbo, a área e os números. Comandos: `pedir`.
- `plugin.rs`: Comandos `insumos` e `plugin`. Comandos: `insumos`, `plugin`.
- `problemas.rs`: Comandos `problemas` e `consertar`: a lista do que está errado, com um código para cada coisa, e o conserto que mede de novo e repete. Comandos: `problemas`, `consertar`.
- `saber.rs`: Comandos que só respondem ou anotam: `ver`, `diario`, `historico`, `decidir`, `ref` e `mapa`. Comandos: `ref`, `decidir`, `mapa`, `ver`, `diario`, `historico`.
- `saida.rs`: Como um comando termina: o que ele diz e o código de saída.
- `selecionar.rs`: Comando `selecionar`: escolher vértices, arestas ou faces à mão e guardar o grupo. Comandos: `selecionar`.
- `trabalho.rs`: Comandos que criam, mudam e entregam versões. Comandos: `novo`, `corrigir`, `ensaiar`, `sessao`, `desfazer`, `refazer`, `versoes`, `estado`, `descartar`, `travar`, `aceitar-zona`, `medida`.
- `ver.rs`: Comandos de imagem: `render`, `montar`, `ponto` e `regua`. Comandos: `ponto`, `regua`, `render`, `montar`.

## `motor/src/area`

Onde mexer: áreas com nome e o que um pedido pode mudar.

- `amostras.rs`: Uma área guardada por amostras da superfície: ponto, para onde ele olha e de quem ele é.
- `busca.rs`: Acha na figura a área que o pedido descreve.
- `cor.rs`: Cor como o olho vê, e o nome dela em português.
- `frase.rs`: O pedido escrito por gente, como `camisa + costas - gola`, vira uma conta de áreas.
- `guia.rs`: Troca a área que uma pessoa descreveu pela superfície dela na figura de agora, e confere o que se esperava.
- `lado.rs`: Lado é sempre o da figura, que olha para -Y e tem a direita em -X.
- `mapa.rs`: O mapa da figura: as partes em que ela se divide e o nome que alguém deu a elas.
- `onde.rs`: Onde uma operação age: as faces da área pedida e quanto cada vértice dela acompanha a mudança.
- `partes.rs`: Divide a superfície em partes, só com conta: casca solta, vinco, afinamento, cor e material.
- `pele.rs`: A pele de uma peça: quem encosta em quem e quanto se anda por cima dela.
- `recibo.rs`: O recibo de uma área: o que ela pegou, em palavras e em números, e se é isso que se esperava.
- `regiao.rs`: Área com nome.
- `selecao.rs`: Selecionar à mão: vértices, arestas ou faces, por gesto na imagem ou por critério, e guardar a escolha com nome.
- `terreno.rs`: A figura pronta para se achar área nela.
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

## `motor/src/externo`

A porta para programas de fora, que recebem insumos e só propõem.

- `esforco.rs`: O pacote `fisica` dos insumos, o que o pedido prende, empurra ou derruba, e a resposta com um valor por vértice.
- `examinador.rs`: Detector e validador: programas de fora que olham a figura inteira e dizem o que está errado.
- `ficha.rs`: A ficha de um plug-in: quem ele é, o que oferece, o que recebe e o que pode mudar.
- `insumos.rs`: Insumos: a área escolhida num pacote que qualquer programa consegue usar, e o encaixe para trazer o resultado de volta ao lugar.
- `plugin.rs`: Plug-ins: programas à parte, em qualquer linguagem.

## `motor/src/geometria`

A figura em triângulos e as contas de espaço que o resto usa.

- `alisamento.rs`: Alisar com conta: a média dos vizinhos, passo a passo, e o sistema de equações que acha de uma vez a superfície mais lisa entre pontos presos.
- `arvore.rs`: Árvore de busca da malha: raio, ponto mais perto e "está dentro?".
- `campo.rs`: Volume em grade: a distância até a superfície, negativa dentro, guardada em blocos só perto dela.
- `cena.rs`: A cena: as peças, com lugar, pai, materiais e imagens.
- `cruzar.rs`: Faces que se atravessam só onde a malha mudou, e o recuo de quem atravessou.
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

- `caminho.rs`: A montagem em movimento: a peça sai pelo caminho do encaixe, em linha reta, e a conta diz onde ela bate.
- `conjunto.rs`: A conferência de duas peças que acabaram de ser separadas ou encaixadas: fechadas, com o mesmo volume somado, com a folga pedida e com caminho para montar.
- `cortador.rs`: Os cortadores que dividem a figura em peças: cada ponto do espaço fica com a área que está mais perto dele, e a fronteira vira um sólido fechado.
- `corte.rs`: O corte que separa uma área do resto da figura: por que plano ele passa, se a emenda aparece de frente, que espessura há ali e onde cabem os pinos.
- `cupom.rs`: O cupom de teste: só a fatia do encaixe, com uma folga em cada furo e o número dela em relevo, para imprimir em minutos e descobrir qual serve.
- `entre.rs`: A folga entre duas peças: a menor e a típica, por lado, onde elas se encostam, o vão no contato, o volume que dividem e o que ficou solto no meio.
- `livre.rs`: Zona livre: um espaço em que nada entra, ou uma distância que nada passa, como "o cabelo fica a 0,5 mm do óculos".
- `logo.rs`: Logo a partir de uma imagem: acha o eixo do traço e refaz tudo com a largura que o bico consegue, o que salva imagem pequena.
- `propor.rs`: Onde vale a pena cortar a figura para imprimir: cada parte do mapa que tem motivo para ser outra peça, com o contato, a espessura e se a emenda aparece.

## `motor/src/operacoes`

As operações do motor, cada uma com o seu contrato.

- `alisar.rs`: Alisar com o sistema de equações: vinco, faixa áspera e a emenda de um tubo no corpo. Operações: `fairing_local`, `emenda_tubo_smin`.
- `apoio.rs`: Os apoios de quem edita: ponto de referência, direção, eixo da peça, da vista ou da normal, ímã e o desenho da queda.
- `arrumar.rs`: Arrumar a malha: juntar vértices, colapsar, dissolver, apagar, normais, sobras e furos. Operações: `unir_por_distancia`, `limpar`, `colapsar`, `dissolver`, `apagar`, `normais`, `apagar_cascas_pequenas`, `remover_fragmentos`, `preencher_buracos`.
- `corte.rs`: Cortar e dividir: plano, faca por linha, subdividir, virar aresta, ligar vértices, rasgar e simetrizar. Operações: `cortar_plano`, `cortar_linha`, `ligar_vertices`, `subdividir`, `virar_aresta`, `rasgar`, `simetrizar`.
- `criar.rs`: Peça nova a partir de uma forma pronta. Operações: `criar`.
- `deformar.rs`: Os modificadores de forma: espelho, repetição, subdivisão lisa, imagem em relevo, projeção, gaiola, dobrar, torcer, afunilar e seguir curva. Operações: `espelho`, `repetir`, `subdividir_liso`, `deslocar_por_imagem`, `projetar`, `gaiola`, `torcer`, `afunilar`, `dobrar`, `seguir_curva`.
- `desencostar.rs`: Superfícies que se tocam na mesma aresta. Operações: `desencostar`.
- `destacar.rs`: Tirar uma área da figura e fazer dela outra peça, com tampa dos dois lados. Operações: `destacar`.
- `encaixar.rs`: O encaixe entre peças: pinos soltos ou fixos com o furo deles, face de contato refeita e superfície assentada depois do corte. Operações: `pinos`, `refazer_face_npz`, `assentar_superficie_npz`.
- `entrada.rs`: O que vem calculado de fora: posições novas, malha nova, casca nova, a escultura feita no Blender e peça de outro arquivo. Operações: `aplicar_posicoes`, `mover_vertices_npz`, `transferir_posicoes_escala`, `substituir_malha_npz`, `inserir_casca_npz`, `apagar_faces_pontos`, `aplicar_escultura`, `trazer`.
- `escalar.rs`: Aumenta ou diminui a figura, uma peça ou uma área. Operações: `escalar`.
- `espelhar.rs`: Espelhar uma peça inteira ou copiar o outro lado da figura para uma área. Operações: `espelhar`, `espelhar_regiao`.
- `furos.rs`: Consertar onde a malha está quebrada: arestas ruins, furos difíceis, tampas ásperas e faces que se atravessam. Operações: `reparar_furos`, `refinar_tampa`, `costurar_npz`, `remendar_local`, `limpar_intersecoes`.
- `logo.rs`: A imagem do logo gravada direto na peça, com o traço que o bico consegue. Operações: `gravar_logo`.
- `mover.rs`: Mover, girar, puxar e inflar, na figura, numa peça ou numa área. Operações: `girar`, `puxar`, `inflar`, `transformar`.
- `parede.rs`: A espessura da peça: engrossar só onde ela é fina e deixar oco com parede certa. Operações: `engrossar`, `casca`.
- `pecas.rs`: As peças como objetos: duplicar, juntar, separar, arrumar na cena e esconder. Operações: `duplicar`, `juntar`, `separar`, `apagar_peca`, `renomear`, `parentear`, `agrupar`, `mudar_origem`, `aplicar_transformacao`, `alinhar`, `apoiar_no_chao`, `esconder`, `travar_peca`.
- `pilha.rs`: A pilha de modificadores: operações que valem enquanto estão ligadas, sem mexer na malha guardada. Operações: `modificar`.
- `refazer.rs`: Trocar os triângulos sem trocar a forma: refazer a malha por volume e reduzir a conta. Operações: `remesh_voxel`, `decimar`.
- `registro.rs`: A lista das operações do motor, na ordem em que o manual as mostra.
- `repartir.rs`: Dividir a figura em peças que se encostam: por cortadores, por altura ou passando um pedaço de uma para a outra. Operações: `separar_pecas`, `separar_acima_de_z`, `transferir_volume`, `mesa`.
- `selecao.rs`: O que as operações de malha escolhem dentro da área: faces planas juntas, arestas com quina e a prova de que nenhuma face virou.
- `solidos.rs`: As operações de sólido: somar e tirar formas, juntar e descontar peças inteiras, cortar a figura em duas com pino de encaixe e fundir um sólido calculado fora. Operações: `adicionar_forma`, `remover_forma`, `booleana`, `dividir`, `fechar_npz`.
- `superficie.rs`: A pele da peça: suavizar, achatar, sombreado e aresta viva. Operações: `suavizar`, `achatar`, `sombrear`, `aresta_viva`.
- `trocas.rs`: A base da figura: fundo plano, logo gravado, e tampa, disco ou peça inteira trocados por um sólido calculado fora. Operações: `achatar_base`, `gravar_npz`, `trocar_base_npz`, `trocar_tampa_npz`, `trocar_peca_npz`.
- `vao.rs`: Fechar vão estreito e tirar o que é fino demais, pelo volume, e abrir uma fresta. Operações: `fechar_sdf`, `fresta`.
- `volume.rs`: Criar volume a partir da superfície: extrudar, inserir, chanfrar, dar espessura, ligar bordas, preencher e envoltória. Operações: `extrudar`, `inserir_face`, `chanfrar`, `dar_espessura`, `ligar_bordas`, `preencher`, `envoltoria`.

## `motor/src/pedido`

O pedido, do JSON à conferência do que mudou.

- `conferencia.rs`: A conferência que roda depois de cada operação.
- `contrato.rs`: O contrato: cada operação declara nome, parâmetros, limites, o que altera e o que exige.
- `esquema.rs`: Confere um JSON contra o esquema publicado pelo contrato e explica o esquema em português.
- `plano.rs`: O plano: um pedido em JSON, no mesmo formato do projeto antigo.
- `verbos.rs`: Os pedidos simples, o nível de cima: "engrossar o indicador até 1,6 mm".

## `motor/src/versoes`

O trabalho de uma figura: sessão, versões, critério, medidas e entrega.

- `biblioteca.rs`: Peças prontas para usar em qualquer trabalho: bases, pinos e acessórios.
- `consertar.rs`: Consertar problemas da lista, medir de novo e repetir.
- `cuidados.rs`: O que não pode ser ligado nem mudado no fatiador, em até cinco linhas: vai ao lado do arquivo entregue, para quem imprime não desfazer sem querer o que a peça precisa.
- `data.rs`: Data e hora em texto, sem biblioteca.
- `exame.rs`: O exame de uma figura: a análise com as regras de quem configurou, o que os plug-ins escolhidos por ele acham, e a lista de problemas que sai disso.
- `exportar.rs`: Entrega: grava os arquivos de impressão, com cada peça deitada na mesa dela, e confere o que foi gravado.
- `imprimir.rs`: O diagnóstico de impressão por área: o que está errado, onde e o conserto de cada coisa, num plano que só mexe onde precisa.
- `medida.rs`: Medida com origem: de onde veio o número e se alguém confirmou.
- `pedir.rs`: Atender um pedido simples do começo ao fim: montar o plano, ensaiar, conferir o encaixe, consertar e, quando não dá, dizer por quê e o que dá.
- `problemas.rs`: A lista de problemas de um trabalho.
- `revisao.rs`: O critério de um trabalho: o que uma versão precisa cumprir além de não quebrar.
- `sessao.rs`: A sessão: o modelo fica na memória e recebe um pedido atrás do outro.
- `trabalho.rs`: Um trabalho: uma figura, as versões dela e tudo que já se tentou.

## Testes

- `testes`: cobertura, comum, empacotar, entregas, fases, mapa, rapido, teste_mapa, tudo, um_por_processo
- `testes/motor`: alisar, amostras, arquivos, arrumar, biblioteca_externa, blender, boneco, busca, camada, camadas, caminho, caso, conferencia, consertar, contrato, cor, cortador, corte, criar, cruzar, cuidados, cupom, defeitos, deformar, desencostar, destacar, entrada, entre, entrega, esforco, etiquetas, examinador, ficha, fisica, formas, frase, furos, guia, imagem, impressao, imprimir, insumos, lado, livre, logo, main, malha, mapa, medidas, mover, na_sessao, obra, oficina, parede, partes, pecas, pedir, pele, pilha, pintura, plano, plugin, poligono, presos, primeira, problemas, recibo, recorte, refazer, regras, repartir, selecao, sessao, solidos, superficie, tamanho, terreno, vao, verbos, versoes, volume
- `testes/cli`: area, comando, config, entrega, fechar, figura, julgar, medir, mod, opcoes, pecas, pedir, plugin, principal, problemas, saber, saida, selecionar, trabalho, ver
- `testes/conversor`: teste_converter, teste_referencia
- `testes/plugins`: teste_inflar, teste_tombar
- `motor/tests`: casos_reais, edicao_real, fio_real, lista_de_areas, medidas_reais, pecas_reais, pedidos_reais, solidos_reais
