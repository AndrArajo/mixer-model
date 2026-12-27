# Mapa do código

Gerado por `./dev mapa`; não edite à mão. Ache aqui o arquivo, procure o nome nele com
`grep -n` e leia só o trecho. Os nomes públicos do motor estão em `motor/src/lib.rs`.

## Comandos (`cli/src`)

- `area.rs`: Comandos de área: as partes da figura, os nomes delas e o pedido por descrição. Comandos: `partes`, `etiquetas`, `nomear`, `area`, `dividir`, `juntar`.
- `biblioteca.rs`: Comando `biblioteca`: guardar uma peça para usar em outros trabalhos. Comandos: `biblioteca`.
- `fechar.rs`: Comando `fechar-local`: enche o vão ou o furo em volta de um ponto e grava a versão. Comandos: `fechar-local`.
- `figura.rs`: Abre a figura e guarda a análise dela ao lado do arquivo.
- `julgar.rs`: Comandos que julgam uma versão: `comparar`, `validar`, `revisar` e `criterio`. Comandos: `comparar`, `validar`, `revisar`, `criterio`.
- `main.rs`: Comando `mixer`. Comandos: `info`, `importar`, `casos`.
- `medir.rs`: Comandos que respondem com números. Comandos: `analisar`, `pre-analisar`, `regiao`, `rugosidade`, `frestas`, `secao`, `degrau`.
- `opcoes.rs`: Separa o que veio na linha de comando.
- `plugin.rs`: Comandos `insumos` e `plugin`. Comandos: `insumos`, `plugin`.
- `saber.rs`: Comandos que só respondem ou anotam: `ver`, `diario`, `historico`, `decidir`, `ref` e `mapa`. Comandos: `ref`, `decidir`, `mapa`, `ver`, `diario`, `historico`.
- `selecionar.rs`: Comando `selecionar`: escolher vértices, arestas ou faces à mão e guardar o grupo. Comandos: `selecionar`.
- `trabalho.rs`: Comandos que criam, mudam e entregam versões. Comandos: `novo`, `corrigir`, `ensaiar`, `sessao`, `desfazer`, `refazer`, `versoes`, `estado`, `descartar`, `exportar`, `travar`, `aceitar-zona`, `medida`.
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

## `motor/src/externo`

A porta para programas de fora, que recebem insumos e só propõem.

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
- `defeitos.rs`: Defeitos da malha: furos, arestas ruins, cascas, faces sem área e faces que se atravessam.
- `impressao.rs`: Medidas de impressão: parede, saliência fina, balanço, apoio e equilíbrio.
- `superficie.rs`: Medidas de superfície: rugosidade, degrau, frestas e seção.

## `motor/src/operacoes`

As operações do motor, cada uma com o seu contrato.

- `alisar.rs`: Alisar com o sistema de equações: vinco, faixa áspera e a emenda de um tubo no corpo. Operações: `fairing_local`, `emenda_tubo_smin`.
- `apoio.rs`: Os apoios de quem edita: ponto de referência, direção, eixo da peça, da vista ou da normal, ímã e o desenho da queda.
- `arrumar.rs`: Arrumar a malha: juntar vértices, colapsar, dissolver, apagar, normais, sobras e furos. Operações: `unir_por_distancia`, `limpar`, `colapsar`, `dissolver`, `apagar`, `normais`, `apagar_cascas_pequenas`, `remover_fragmentos`, `preencher_buracos`.
- `corte.rs`: Cortar e dividir: plano, faca por linha, subdividir, virar aresta, ligar vértices, rasgar e simetrizar. Operações: `cortar_plano`, `cortar_linha`, `ligar_vertices`, `subdividir`, `virar_aresta`, `rasgar`, `simetrizar`.
- `criar.rs`: Peça nova a partir de uma forma pronta. Operações: `criar`.
- `deformar.rs`: Os modificadores de forma: espelho, repetição, subdivisão lisa, imagem em relevo, projeção, gaiola, dobrar, torcer, afunilar e seguir curva. Operações: `espelho`, `repetir`, `subdividir_liso`, `deslocar_por_imagem`, `projetar`, `gaiola`, `torcer`, `afunilar`, `dobrar`, `seguir_curva`.
- `entrada.rs`: O que vem calculado de fora: posições novas, malha nova, casca nova, a escultura feita no Blender e peça de outro arquivo. Operações: `aplicar_posicoes`, `mover_vertices_npz`, `transferir_posicoes_escala`, `substituir_malha_npz`, `inserir_casca_npz`, `apagar_faces_pontos`, `aplicar_escultura`, `trazer`.
- `escalar.rs`: Aumenta ou diminui a figura, uma peça ou uma área. Operações: `escalar`.
- `espelhar.rs`: Espelhar uma peça inteira ou copiar o outro lado da figura para uma área. Operações: `espelhar`, `espelhar_regiao`.
- `furos.rs`: Consertar onde a malha está quebrada: arestas ruins, furos difíceis, tampas ásperas e faces que se atravessam. Operações: `reparar_furos`, `refinar_tampa`, `costurar_npz`, `remendar_local`, `limpar_intersecoes`.
- `mover.rs`: Mover, girar, puxar e inflar, na figura, numa peça ou numa área. Operações: `girar`, `puxar`, `inflar`, `transformar`.
- `parede.rs`: A espessura da peça: engrossar só onde ela é fina e deixar oco com parede certa. Operações: `engrossar`, `casca`.
- `pecas.rs`: As peças como objetos: duplicar, juntar, separar, arrumar na cena e esconder. Operações: `duplicar`, `juntar`, `separar`, `apagar_peca`, `renomear`, `parentear`, `agrupar`, `mudar_origem`, `aplicar_transformacao`, `alinhar`, `apoiar_no_chao`, `esconder`, `travar_peca`.
- `pilha.rs`: A pilha de modificadores: operações que valem enquanto estão ligadas, sem mexer na malha guardada. Operações: `modificar`.
- `refazer.rs`: Trocar os triângulos sem trocar a forma: refazer a malha por volume e reduzir a conta. Operações: `remesh_voxel`, `decimar`.
- `registro.rs`: A lista das operações do motor, na ordem em que o manual as mostra.
- `selecao.rs`: O que as operações de malha escolhem dentro da área: faces planas juntas, arestas com quina e a prova de que nenhuma face virou.
- `solidos.rs`: As operações de sólido: somar e tirar formas, juntar e descontar peças inteiras, cortar a figura em duas com pino de encaixe e fundir um sólido calculado fora. Operações: `adicionar_forma`, `remover_forma`, `booleana`, `dividir`, `fechar_npz`.
- `superficie.rs`: A pele da peça: suavizar, achatar, sombreado e aresta viva. Operações: `suavizar`, `achatar`, `sombrear`, `aresta_viva`.
- `vao.rs`: Fechar vão estreito e tirar o que é fino demais, pelo volume, e abrir uma fresta. Operações: `fechar_sdf`, `fresta`.
- `volume.rs`: Criar volume a partir da superfície: extrudar, inserir, chanfrar, dar espessura, ligar bordas, preencher e envoltória. Operações: `extrudar`, `inserir_face`, `chanfrar`, `dar_espessura`, `ligar_bordas`, `preencher`, `envoltoria`.

## `motor/src/pedido`

O pedido, do JSON à conferência do que mudou.

- `conferencia.rs`: A conferência que roda depois de cada operação.
- `contrato.rs`: O contrato: cada operação declara nome, parâmetros, limites, o que altera e o que exige.
- `esquema.rs`: Confere um JSON contra o esquema publicado pelo contrato e explica o esquema em português.
- `plano.rs`: O plano: um pedido em JSON, no mesmo formato do projeto antigo.

## `motor/src/versoes`

O trabalho de uma figura: sessão, versões, critério, medidas e entrega.

- `biblioteca.rs`: Peças prontas para usar em qualquer trabalho: bases, pinos e acessórios.
- `data.rs`: Data e hora em texto, sem biblioteca.
- `exportar.rs`: Entrega: grava os arquivos de impressão e confere o que foi gravado.
- `medida.rs`: Medida com origem: de onde veio o número e se alguém confirmou.
- `revisao.rs`: O critério de um trabalho: o que uma versão precisa cumprir além de não quebrar.
- `sessao.rs`: A sessão: o modelo fica na memória e recebe um pedido atrás do outro.
- `trabalho.rs`: Um trabalho: uma figura, as versões dela e tudo que já se tentou.

## Testes

- `testes`: cobertura, comum, fases, mapa, rapido, teste_mapa, tudo, um_por_processo
- `testes/motor`: alisar, amostras, arquivos, arrumar, biblioteca_externa, blender, boneco, busca, caso, conferencia, contrato, cor, corte, criar, cruzar, deformar, entrada, entrega, etiquetas, formas, frase, furos, guia, imagem, insumos, lado, main, malha, mapa, medidas, mover, na_sessao, obra, oficina, parede, partes, pecas, pele, pilha, pintura, plano, plugin, recibo, recorte, refazer, selecao, sessao, solidos, superficie, tamanho, terreno, vao, versoes, volume
- `testes/cli`: area, comando, fechar, figura, julgar, medir, mod, opcoes, plugin, principal, saber, selecionar, trabalho, ver
- `testes/conversor`: teste_converter, teste_referencia
- `testes/plugins`: teste_inflar
- `motor/tests`: casos_reais, edicao_real, fio_real, lista_de_areas, medidas_reais, solidos_reais
