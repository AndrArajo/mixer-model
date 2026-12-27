# Mixer Model: plano do motor

Motor 3D em Rust, feito do zero, para criar e corrigir figuras de impressão. A meta é ser fácil para uma IA usar: pedido simples, área certa e resposta que diz se deu certo. **O motor não tem IA dentro.** Ele faz conta, confere e guarda versões. Para trabalhar com IA, oferece duas coisas:

- **Insumos:** números, mapas, vistas, áreas com nome e respostas curtas, que qualquer IA ou script consegue usar.
- **Plug-ins:** programas à parte que podem usar IA ou GPU, como o render diferencial. O plug-in propõe; o motor confere e aplica.

Desenho geral: `ARQUITETURA.png`, nesta pasta. Sem nenhum plug-in, o motor funciona inteiro. A interface gráfica vem depois e usa o motor pronto.

**Como usar:** faça uma etapa por conversa e na ordem. Marque `[x]` no passo que passou no teste. Só siga para a próxima etapa quando o "Pronto quando" for verdade.

Tamanho de cada etapa: P (pequena), M (média), G (grande). É comparação entre etapas, não prazo.

## Visão geral

| Etapa | O que entrega | Tamanho | Correções antigas cobertas* |
|---|---|---|---|
| 0 | Contêiner Docker, pasta e casos de teste | M | – |
| 1 | Malha na memória e arquivos | M | – |
| 2 | Medir e enxergar | M | – |
| 3 | Contrato, versões, conferência, insumos e plug-ins | G | – |
| 4 | Áreas sem erro: achar, conferir e só então mexer | G | – |
| 5 | Edição básica, como no Blender | G | 25% |
| 6 | Sólidos e conserto de malha | G | 56% |
| 7 | Peças, encaixes, montagem e impressão | G | 62% |
| 8 | Comandos simples: consertar, separar e unir com um pedido | G | – |
| 9 | Escultura | G | 65% |
| 10 | Escultura guiada por números, e plug-in de render diferencial | G | – |
| 11 | Textura | G | 86% |
| 12 | Rosto, cabeça, corpo e cabelo | G | 100% |
| 13 | Porta para a tela, scripts e Claude | M | – |
| 14 | Usar no trabalho real: o `imaginu-3d` baixa o motor pronto do GitHub | M | – |
| 15 | Segunda leva da base do Blender | G | – |

\* Acumulado sobre os 1.331 usos de operação gravados nos planos do `imaginu-3d`. Mostra a ordem de importância, não a qualidade.

**Marcos**
- **Fim da 3:** uma correção simples anda do começo ao fim, e um plug-in de exemplo já se conecta.
- **Fim da 4:** dá para apontar qualquer área da figura por nome ou número, com conferência.
- **Fim da 7:** já dá para preparar uma figura para impressão sem Blender.
- **Fim da 8:** consertar e separar em peças sai com poucos pedidos.
- **Fim da 10:** dá para esculpir até um alvo, com o motor medindo se está chegando perto.
- **Fim da 13:** a interface gráfica pode começar. Para adiantar, uma tela que só mostra o modelo já cabe depois da 3.

## Decisões que valem para tudo

1. **Só triângulos.** É o que chega da IA e o que vai para a impressora. Sem quads, não haverá corte em anel (loop cut).
2. **1 unidade = 1 mm**, Z para cima, chão em Z = 0, figura olhando para -Y.
3. **Mesmos nomes do projeto atual** (`engrossar`, `reparar_furos`...), para os planos antigos rodarem e servirem de teste.
4. **Mesma entrada, mesma saída**, com qualquer número de núcleos do processador.
5. **Não copiar nem traduzir código do Blender**, que é GPL. Usar manual, artigos e bibliotecas de licença livre. Isso mantém aberta a opção de vender.
6. **Toda operação nasce com quatro coisas:** limites em mm, área permitida, conferência e caso de teste.
7. **Poucos tokens:** a resposta padrão são números em até 10 linhas. Imagem só quando pedida ou quando algo sai do limite.
8. **Nenhuma IA dentro do motor.** Hi3D, Tripo, Modal, render diferencial e Claude ficam do lado de fora, por plug-in ou pela porta da etapa 13.
9. **Projetos separados.** O motor mora em [github.com/AndrArajo/mixer-model](https://github.com/AndrArajo/mixer-model), que é público, e o `imaginu-3d` usa uma versão publicada lá, como usaria qualquer programa. Um não copia código do outro nem aponta para a pasta do outro. O `imaginu-3d` não muda até a etapa 14; daqui, dele só se lê.
10. **Na dúvida, perguntar.** O motor nunca adivinha a área nem segue calado: devolve opções ou recusa e diz o porquê.
11. **Uma porta só.** O que a tela mostra (área, recibo, problema, pedido) é o mesmo que o Claude recebe. Por isso a interface gráfica não precisa de regra própria.
12. **Tudo roda no Docker.** Compilar, testar e converter passa pelo `./dev`. Na máquina, só o Docker.

## Etapa 0: preparar, tudo dentro do Docker (M)

Nada é instalado na máquina além do Docker, que já existe (29.9, com 4 núcleos e 8 GB de memória). O código fica na pasta do projeto; compilar, testar e converter acontece no contêiner.

**Contêineres**
- [x] 0.1 `Dockerfile` do motor: Rust estável 1.90 ou mais novo com versão fixa, C++ e CMake (o `manifold3d` precisa), `cargo-deny` e Python 3 para o plug-in de exemplo.
- [x] 0.2 `compose.yaml` com dois serviços, `motor` e `conversor`. Pasta do projeto montada, cache do Rust em volume do Docker, mesmo usuário da máquina para não criar arquivo de root, e limite de memória para não travar o computador.
- [x] 0.3 Pasta `imaginu-3d` montada só para leitura. Os testes rodam sem internet.
- [x] 0.4 Comando `./dev` como porta única: `./dev teste`, `./dev mixer ...`, `./dev converter ...` e `./dev shell`.

**Projeto**
- [x] 0.5 Iniciar o Git em `~/Projetos/mixer-model` e criar quatro partes: `motor` (biblioteca), `cli` (comando `mixer`), `servidor` (vazia até a etapa 13) e `plugins` (vazia até a etapa 3).
- [x] 0.6 Escrever um `CLAUDE.md` curto com as decisões acima, o endereço deste plano e a regra "tudo roda pelo `./dev`".
- [x] 0.7 `./dev teste` faz tudo: formatação, avisos do compilador, testes e licenças das bibliotecas.
- [x] 0.8 Criar as formas de teste: cubo, esfera, tubo, duas esferas que se cruzam, chapa fina, malha furada, casca solta e malha irregular.

**Casos reais**
- [x] 0.9 `conversor`: contêiner separado com o Blender como biblioteca (`bpy` para Linux, que pede Python 3.13). Exporta uma versão `.blend` para malha, UV e imagens. Fica fora do motor e é o único ponto que ainda usa Blender. Ainda não foi testado com os nossos arquivos; se não abrir, parar e perguntar antes de usar o Blender do Windows.
- [x] 0.10 Montar cerca de 30 casos com "malha antes, plano e malha depois", tirados da eudes47 e da sololeving. Priorizar as operações mais usadas. São modelos de cliente: ficam só nesta máquina e fora do Git.
- [x] 0.11 Anotar o ponto de partida: tempo e tokens de três correções comuns, tirados dos registros que o projeto atual já tem. Se faltar o número de tokens, dizer que falta.

**Pronto quando:** numa cópia limpa da pasta, um comando monta tudo e o teste passa; nada foi instalado na máquina; nenhum arquivo ficou com dono root; e os casos abrem no contêiner do motor, sem Blender.

## Etapa 1: malha e arquivos (M)

- [x] 1.1 Malha: vértices, triângulos, UV por canto, material por face, cor, máscara e nome de região. Posição guardada em `f32` e conta feita em `f64`.
- [x] 1.2 Vizinhança: vértice, aresta e face vizinha, borda e aresta com três ou mais faces. Montada só quando a operação pedir.
- [x] 1.3 Normais por face e por vértice, área, volume e caixa.
- [x] 1.4 Cena: vários objetos com nome, posição, rotação, escala, pai, grupo, visível e travado.
- [x] 1.5 Ler e gravar STL, com solda de vértices iguais.
- [x] 1.6 Ler e gravar GLB com textura, e OBJ com material. A biblioteca `gltf` se apresenta só como leitor; a gravação deve ser nossa.
- [x] 1.7 Ler e gravar PLY e gravar 3MF com várias peças e cores.
- [x] 1.8 Formato próprio `.mixer`: cena, malha, imagens e regiões, compactado com `zstd`.
- [x] 1.9 Comandos `importar` e `info`.

**Pronto quando:** a eudes47 v06 (uma peça, 1,98 milhão de triângulos, sem textura) e a sololeving v215 (última versão, várias peças, com textura) entram e saem iguais, e a leitura com solda de cada uma leva menos que os 2,6 s medidos em Python.

## Etapa 2: medir e enxergar (M)

- [x] 2.1 Árvore de busca (BVH) para raio, ponto mais próximo e "está dentro?". Comparados `obvhs`, `bvh` e `parry3d`; ficou `parry3d`.
- [x] 2.2 Medidas da malha: furos, arestas ruins, faces que se cruzam, cascas soltas e faces degeneradas.
- [x] 2.3 Medidas de impressão: parede, saliência fina, balanço acima de 45°, contato com a mesa e equilíbrio.
- [x] 2.4 Medidas de superfície: `rugosidade`, `degrau`, `frestas` e `secao`.
- [x] 2.5 Imagem em cinza com sombra e contorno, sem placa de vídeo: frente, costas, lados, 3/4 e close.
- [x] 2.6 Imagem com textura e luz neutra, arame e corte para ver por dentro. Mapas de cor para espessura e diferença. Imagem de referência ao fundo.
- [x] 2.7 Mapas da vista, para uso externo: profundidade, normal, máscara, área, curvatura e os dados da câmera.
- [x] 2.8 Do pixel ao modelo: `ponto` devolve a posição 3D a partir da imagem. Régua e ângulo entre pontos.
- [x] 2.9 `regiao`: área com nome por esfera, caixa, cor, casca ou pontos, que sobrevive a troca de malha.
- [x] 2.10 Comandos `pre-analisar`, `analisar`, `render` e `montar`.

**Pronto quando:** `analisar` dá os mesmos furos e cascas que hoje, e espessura com diferença de até 0,05 mm nos casos.

**Resultado:** nas 47 versões com relatório antigo, furos e cascas iguais em todas. Espessura até 0,05 mm em pelo menos 99,4% dos pontos, com os mesmos triângulos. Exceções: a base das v205 a v212 do sololeving (cerca de 96%, com mais de 580 arestas de 3 faces, onde não há dentro e fora) e as v04 a v18, conferidas só no resumo porque o método antigo não coube na memória. Para repetir: `./dev shell` e `cargo test --test medidas_reais -- --ignored --nocapture` (4 min).

## Etapa 3: contrato, versões, conferência e plug-ins (G)

- [x] 3.1 Contrato: cada operação declara nome, parâmetros, limites, o que altera e o que exige. O manual sai do próprio código (`schemars`).
- [x] 3.2 Plano em JSON no formato atual, com `zona` e perfil lido de `perfis.json`.
- [x] 3.3 Sessão: o modelo fica na memória e aceita vários comandos seguidos.
- [x] 3.4 Versões `vNN` que nunca se sobrescrevem. Cada uma guarda só o que mudou, com desfazer, refazer, salvamento automático e recuperação.
- [x] 3.5 Conferência automática depois de cada operação: quebrou a malha, afinou parede ou mudou fora da zona, volta sozinha e diz por quê.
- [x] 3.6 Trava: área editada à mão ou aprovada não muda sem ordem explícita. `aceitar-zona` libera.
- [x] 3.7 Resposta curta: o que mudou, quantos mm, onde e o veredito. Detalhe só sob pedido.
- [x] 3.8 `ensaiar`: várias opções da mesma base ao mesmo tempo, sem criar versão.
- [x] 3.9 Comandos `novo`, `corrigir`, `comparar`, `validar`, `revisar`, `criterio`, `versoes`, `descartar`, `estado`, `ver`, `diario`, `decidir`, `ref` e `mapa`.
- [x] 3.10 Fio completo: importar, `escalar`, conferir, gravar versão e exportar STL.
- [x] 3.11 Medida com origem: cada medida diz de onde veio (você mediu, foto, pesquisa, estimada ou calculada pelo motor) e se foi confirmada. Medida de encaixe sem confirmação bloqueia a exportação.

**Insumos para IA**
- [x] 3.12 Comando `insumos`: juntar num pacote a área escolhida, com recorte da malha, vistas, mapas, câmeras, medidas e o encaixe para trazer o resultado de volta ao lugar.
- [x] 3.13 Histórico aproveitável: cada tentativa guarda pedido, medidas, resultado e se foi aprovada. Serve para calibrar e treinar por fora.

**Plug-ins**
- [x] 3.14 Ficha do plug-in: nome, versão, licença, o que recebe, o que devolve, se usa GPU, se custa dinheiro e se manda dados para fora.
- [x] 3.15 Rodar em processo separado, em qualquer linguagem, com limite de tempo e botão de cancelar. Se travar, o motor continua.
- [x] 3.16 Quatro tipos: operação (devolve forma ou cor), alvo (devolve para onde chegar), medida (devolve uma nota) e arquivo (lê ou grava um formato).
- [x] 3.17 O plug-in só propõe. A proposta passa pela mesma conferência, trava e zona das operações do motor.
- [x] 3.18 O resultado fica gravado na versão, para ela abrir depois mesmo sem o plug-in.
- [x] 3.19 Permissão: mandar modelo para fora ou gastar dinheiro pede sua autorização.
- [x] 3.20 Comandos `plugin listar`, `plugin testar` e `plugin rodar`, com um exemplo pequeno em Python.

**Pronto quando:** o fio completo roda, uma operação feita para quebrar a malha é recusada sozinha, a resposta gasta menos tokens que o medido em 0.11, e o plug-in de exemplo propõe uma mudança que é conferida. Sem a pasta de plug-ins, tudo continua passando.

## Etapa 4: áreas sem erro (G)

Mexer no lugar errado é um erro caro e difícil de ver. No `imaginu-3d`, 5 das 71 versões descartadas foram por isso: a boca foi pintada junto com o olho, e o corpo inteiro entrou no lugar de uma lasca. Aqui a área deixa de ser "centro e raio" e vira algo com nome, que o motor descreve e confere antes de mexer.

**Mapa da figura**
- [x] 4.1 Ao importar, dividir a superfície em partes por casca solta, vinco, afinamento, cor e material. É conta, sem IA. Cada parte ganha código, tamanho, posição, cor e vizinhas.
- [x] 4.2 Nomes em árvore, como cabeça > cabelo > mecha 3. Você, o Claude ou um plug-in dá o nome uma vez, e ele vale para todas as versões. Dá para juntar e dividir partes.
- [x] 4.3 Lado é sempre o da figura, e a resposta diz também onde ele aparece na imagem: "direita da figura, à esquerda na vista de frente".

**Pedir uma área**
- [x] 4.4 Pedir por descrição: parte, cor, lado, altura, direção, espessura, defeito e distância, com somar, tirar e cruzar. Exemplo: `camisa + costas - gola`.
- [x] 4.5 Crescer pela superfície, nunca pelo ar, para não pegar o dedo vizinho nem o outro lado da parede. Parar em borda natural: costura, vinco ou troca de cor.
- [x] 4.6 Vista com etiquetas: cada parte aparece com um número, e quem chama responde o número em vez de coordenada. Clique, caixa e traço na tela levam à mesma área.
- [x] 4.7 Se o pedido serve para mais de uma área, não adivinhar: devolver as opções numeradas e o que muda entre elas.

**Conferir antes de mexer**
- [x] 4.8 Recibo da área: parte, lado, tamanho em mm, quantos pedaços, vizinhas e alertas, como "pegou duas partes" ou "atravessou a parede".
- [x] 4.9 Expectativa: o pedido pode dizer o que espera, como "um pedaço, só a mão direita, até 15 mm". Se não bater, a operação nem começa.
- [x] 4.10 Ajuste por comando: crescer 1 mm, tirar o que passa da costura, só a metade de cima, alisar a borda.
- [x] 4.11 A área sobrevive a troca de malha e avisa quando a superfície mudou demais para confiar nela.
- [x] 4.12 Lista de prova com 50 pedidos de resposta conhecida, incluindo os 5 erros do histórico.

**Pronto quando:** 45 dos 50 pedidos acertam de primeira, os outros viram pergunta ou recusa, e nenhum erro passa calado.

## Etapa 5: edição básica, como no Blender (G)

A lista completa, com os nomes do Blender, está em "Base do Blender" no fim.

**Selecionar à mão** (para a tela e para o ajuste fino; o Claude usa a etapa 4)
- [ ] 5.1 Vértice, aresta e face por clique, caixa, círculo e laço. Somar, tirar, inverter, crescer e encolher.
- [ ] 5.2 Seleção por critério: ligados, parecidos, borda, aresta viva, lado espelhado, material, cor e defeito. Salvar grupo com nome e peso.

**Mover e organizar**
- [ ] 5.3 Mover, girar, escalar e espelhar: `transformar`, `escalar`, `girar`, `puxar`, `inflar`, `mover_vertices_npz`, `espelhar_regiao`.
- [ ] 5.4 Apoios: pivô, ponto de referência, eixo global, local, da vista ou da normal, ímã, queda suave e valor digitado.
- [ ] 5.5 Objetos: duplicar, juntar, separar, pai e filho, grupo, origem, alinhar, encostar no chão, esconder, travar e aplicar a transformação.

**Criar e editar**
- [ ] 5.6 Formas prontas: plano, grade, cubo, círculo, esfera, icosfera, cilindro, cone, anel, texto e tubo por linha.
- [ ] 5.7 Criar volume: extrudar (junto, pela normal ou cada face), inserir face, chanfrar, dar espessura, ligar bordas, preencher e envoltória.
- [ ] 5.8 Cortar e dividir: plano, faca por linha, subdividir, virar aresta, ligar vértices, rasgar, separar e simetrizar.
- [ ] 5.9 Arrumar: unir por distância, colapsar, dissolver, apagar e normais: `limpar`, `remover_fragmentos`, `apagar_cascas_pequenas`, `apagar_faces_pontos`, `preencher_buracos`.
- [ ] 5.10 Superfície: `suavizar` sem encolher, `achatar`, sombreado liso ou facetado e aresta viva.

**Modificadores e troca de malha**
- [ ] 5.11 Pilha de modificadores: ligar, desligar, mudar a ordem, duplicar e aplicar, sem mexer na malha original.
- [ ] 5.12 Modificadores de forma: espelho, repetição, subdivisão, chanfro, deslocamento por imagem, projeção sobre outra malha, gaiola, dobrar, torcer, afunilar e seguir curva.
- [ ] 5.13 Entrada de malha calculada fora: `aplicar_posicoes`, `transferir_posicoes_escala`, `substituir_malha_npz`, `inserir_casca_npz`.
- [ ] 5.14 Volta da escultura feita no Blender: `aplicar_escultura`.
- [ ] 5.15 Trazer objeto de outro arquivo e guardar peças prontas numa biblioteca (bases, pinos, acessórios).

**Pronto quando:** cada função bate com o Blender nas formas de teste (até 0,001 mm nas exatas) e os casos reais desta etapa passam.

## Etapa 6: sólidos e conserto (G)

- [ ] 6.1 Unir, subtrair e intersectar com `manifold3d`, mantendo UV e material: `adicionar_forma`, `remover_forma`, `dividir`.
- [ ] 6.2 Faces no mesmo plano: unir e subtrair peças que se encostam exatamente, sem abrir fenda nem deixar lasca. Vira forma de teste.
- [ ] 6.3 Volume em grade (SDF) que só ocupa memória perto da superfície, e volta para malha.
- [ ] 6.4 Refazer a malha por volume: `remesh_voxel`, com 0,25 mm de padrão.
- [ ] 6.5 Reduzir triângulos sem estragar a UV nem abrir furo: `decimar`, com `meshopt`.
- [ ] 6.6 Tapar furo difícil com tampa lisa: `reparar_furos`, `refinar_tampa`, `costurar_npz`, `remendar_local`, `limpar_intersecoes`.
- [ ] 6.7 Resolver sistemas grandes de equações (`faer`) e, com isso, alisar vinco sem perder forma: `fairing_local`.
- [ ] 6.8 Espessura: `engrossar` só onde falta, e casca com espessura fixa.
- [ ] 6.9 Fechar vão e emendar: `fechar_sdf`, `fresta`, `emenda_tubo_smin`, `fechar_npz` e o comando `fechar-local`.
- [ ] 6.10 Só se um plano antigo pedir: `engrossar_sdf`, já superada.

**Pronto quando:** nenhum caso sai com furo novo, a booleana na eudes47 leva até os 2,1 s medidos com Manifold e a v07 da eudes47, defeituosa, é recusada.

## Etapa 7: peças e impressão (G)

- [ ] 7.1 Base: `achatar_base`, `trocar_base_npz` e logo gravado com `gravar_npz`.
- [ ] 7.2 Dividir em peças por material ou altura: `separar_pecas`, `separar_acima_de_z`, `transferir_volume` e o comando `pecas-campo`.
- [ ] 7.3 Encaixe: `pinos`, `refazer_face_npz` e `assentar_superficie_npz`. Folga por tipo, sempre medida por lado: atrito 0,05, deslizante 0,20 e livre 0,40 mm. São valores de partida; os 0,3 mm de hoje seguem como padrão dos pinos até o cupom calibrar.
- [ ] 7.4 `pecas-conferir`: folga menor e típica, contato, vão, volume que se cruza e cascas entre as peças. Recusar apertado e frouxo.
- [ ] 7.5 Zona livre: espaço ou distância que nada pode invadir, como "o cabelo fica a 0,5 mm do óculos". Vale para toda operação, não só para o encaixe.
- [ ] 7.6 Montagem em movimento: simular a peça entrando e saindo pelo caminho do encaixe e dizer onde ela bate. Peça que cabe parada, mas não dá para instalar, é recusada.
- [ ] 7.7 Cupom de teste: exportar só a fatia do encaixe, com três folgas numeradas, para imprimir em minutos. A folga que servir vai para o perfil da impressora e do material.
- [ ] 7.8 `imprimir`: diagnóstico por área e plano de conserto só onde precisa.
- [ ] 7.9 `exportar` STL e 3MF até 2 milhões de triângulos. Recusar se houver bloqueador, salvo ordem explícita.

**Pronto quando:** as peças da sololeving v215 e a eudes47 v06 saem fechadas, com a mesma folga, e o fatiador abre sem aviso. Os pinos da v215 entram na simulação sem bater, uma peça de teste que não dá para instalar é recusada, e o cupom sai com as três folgas.

## Etapa 8: comandos simples (G)

No Blender, uma tarefa simples pede o modo certo, o objeto ativo, a seleção e várias ferramentas em ordem. Aqui um pedido diz o resultado: o quê, onde e quanto.

| Pedido | O que costuma exigir no Blender |
|---|---|
| `engrossar "indicador direito" ate=1.6` | Entrar em edição, selecionar, empurrar com queda e medir a parede à mão |
| `consertar P7` | Achar o furo, limpar a borda, preencher, alisar e conferir as normais |
| `separar "cabelo" encaixe=pinos folga=0.3` | Separar, tapar os dois lados, criar pinos, fazer duas booleanas e medir a folga |
| `unir "braço" "tronco" suave=2` | Booleana, apagar a emenda, refazer a malha, alisar e refazer a textura |

**Pedidos**
- [ ] 8.1 Três níveis: pedido, operação (as 99) e edição de vértice e face. Quem chama começa pelo pedido e só desce se precisar.
- [ ] 8.2 Primeiros verbos: consertar, separar, unir, engrossar, alisar, mover, encaixar e preparar para imprimir. As etapas seguintes acrescentam os seus, como esculpir e pintar.
- [ ] 8.3 Nada escondido: sem modo, objeto ativo ou seleção esquecida. Todo pedido leva a área e a unidade.
- [ ] 8.4 Valor que faltar vem do perfil de impressão. Parâmetro desconhecido é recusado, com sugestão do nome certo.
- [ ] 8.5 Simular: dizer o que mudaria, o risco e as alternativas, sem criar versão.
- [ ] 8.6 Erro com saída: "não fiz, a parede ficaria com 0,9 mm; opções: engrossar antes ou reduzir para 0,4 mm".

**Achar e consertar problemas**
- [ ] 8.7 Lista de problemas com código (P1, P2...). Cada um já vem com área, medida, gravidade, causa provável e conserto sugerido. Quem chama não precisa selecionar nada.
- [ ] 8.8 `consertar` um, vários ou todos os seguros, medir de novo e recusar o conserto que cria problema novo.
- [ ] 8.9 Repetir até zerar ou até sobrar só o que pede decisão sua.

**Separar em partes**
- [ ] 8.10 Propor as partes pelo mapa da figura: cor, material, tamanho da mesa, balanço e corte escondido. Cada corte vem com área de contato, espessura e se vai aparecer.
- [ ] 8.11 Separar com tampa dos dois lados, folga, pino e textura mantida.
- [ ] 8.12 Conferir a montagem: peças fechadas, volume somado, folga, zonas livres e caminho de encaixe, com as contas da etapa 7.

**Medir a facilidade**
- [ ] 8.13 Contar pedidos, tokens e erros por tarefa e comparar com o medido em 0.11.

**Pronto quando:** dez tarefas reais comuns saem com até 3 pedidos cada, os defeitos de teste somem sem criar outro, e a sololeving é separada em peças fechadas com a folga certa.

## Etapa 9: escultura (G)

**Motor**
- [ ] 9.1 Pincel: raio, força, pressão da caneta, espaçamento, somar ou tirar, acumular e só faces da frente. Atualizar só a parte tocada.
- [ ] 9.2 Queda: suave, esfera, raiz, aguda, linear, constante e curva própria, em esfera ou projetada na vista.
- [ ] 9.3 Traço: contínuo, ponto, aerógrafo, ancorado, linha e curva, com estabilizador, tremor e tracejado.
- [ ] 9.4 Imagem no pincel, para carimbar poro, tecido e costura.
- [ ] 9.5 Simetria em X, Y e Z e radial.
- [ ] 9.6 Guardar cada traço, para desfazer, repetir e aplicar em outra versão. Salvar pincéis próprios.

**Pincéis da primeira versão**
- [ ] 9.7 Volume: Draw, Draw Sharp, Clay, Clay Strips, Layer, Inflate, Blob e Crease.
- [ ] 9.8 Superfície: Smooth, Plane (achatar, encher, raspar e aparar) e Pinch.
- [ ] 9.9 Mover: Grab, Elastic Deform e Snake Hook.
- [ ] 9.10 Voltar à forma original com pincel.

**Proteger e agir em área**
- [ ] 9.11 Máscara: pintar, caixa, laço, crescer, borrar, contraste, inverter, por cavidade e por cor. Ligada à trava da etapa 3.
- [ ] 9.12 Conjuntos de faces: criar, pintar, crescer, esconder e isolar.
- [ ] 9.13 Expandir seleção pela superfície a partir de um ponto e proteção automática por borda, cavidade ou conjunto.
- [ ] 9.14 Gestos: esconder e aparar por caixa, laço ou linha. Extrair peça a partir da máscara.
- [ ] 9.15 Filtro na área toda: alisar, inflar, relaxar, afiar, realçar detalhe e arredondar.
- [ ] 9.16 Detalhe: aumentar ou reduzir a malha só onde o pincel passa, sem perder UV, e refazer por volume.

**Escultura por comando**
- [ ] 9.17 `pincel`, `esculpir`, `gravar`, `suavizar_cavidades`.
- [ ] 9.18 Roupa: `dobra_linhas`, `realcar_dobras`, `detalhes_roupa`.
- [ ] 9.19 Copiar forma: comando `copiar-forma` e `aplicar_delta_vista`.
- [ ] 9.20 Só se um plano antigo pedir: `aplainar_protuberancia`, já superada.

**Pronto quando:** um traço em malha de 2 milhões de triângulos responde em até 50 ms, cada pincel tem teste próprio, e você aprova o antes e depois da dobra da eudes47 v08.

## Etapa 10: escultura guiada por números (G)

Esculpir sem ficar olhando imagem. Quem chama (o Claude, um script ou você) escolhe o alvo e os limites. O motor mede quanto falta em mm, calcula os traços, repete sozinho e devolve um resumo. Tudo isso é conta, sem IA, e a repetição não gasta tokens. O render diferencial entra como plug-in, para os alvos que são imagem.

`alvo → medir a distância → sugerir traços → aplicar → conferir → repetir ou parar`

**O que os testes de dezembro no `imaginu-3d` mostraram**

| Alvo | Resultado | Uso aqui |
|---|---|---|
| Malha 3D alinhada | 5 de 5 áreas passaram, com 88 a 98% da forma, em mudanças de até uns 0,5 mm | Primeira escolha |
| Linhas com perfil | Dobra da eudes47 v08, que você gostou | Dobra, mecha e vinco |
| Vistas corretas, com render diferencial | 4 de 5 áreas; o topo do cabelo falhou | Contorno e relevo, por plug-in |
| Mapa de normais | 87% quando perfeito; 27% com erro de 10° | Só se a fonte for precisa |
| Imagem feita por IA | Reprovada: inventa relevo e as vistas não combinam | Ideia para desenhar a linha, não alvo |

**Alvo**
- [ ] 10.1 Um formato único para cinco alvos: malha 3D, linha com altura e largura, contorno visto de um lado, medida ("ponta com 3 mm") e lado espelhado ou versão anterior.
- [ ] 10.2 Porteiro: alinhar o alvo pelo entorno e recusar antes de esculpir se as vistas não combinam, se a área não aparece nas câmeras ou se a mudança passa do limite.
- [ ] 10.3 Pedido sem alvo, como "mais bravo": o motor não entende a frase. Quem chama monta três variações pequenas em mm, o motor gera as três e você escolhe, ou você desenha a linha. A escolha vira o alvo. Sem alvo não existe "mais perto".

**Medir sem imagem**
- [ ] 10.4 Distância ao alvo em mm: média, pior ponto e quanto do caminho já foi feito, de 0 a 100%.
- [ ] 10.5 Ficha da área: contorno, relevo, volume, simetria, aspereza por faixa, dobra nova, parede e mudança fora da área.
- [ ] 10.6 Mapa em texto: a área vira uma grade de 8 × 8 com quanto falta ou sobra em cada quadro. São 64 números, contra cerca de 2.000 tokens de uma imagem.
- [ ] 10.7 Prova escondida: medir também em vistas e pontos que o ajuste não usou, para o número não enganar.

**Esculpir**
- [ ] 10.8 Comandos simples: puxar, afundar, vincar por linha, alisar, afinar ponta. Lugar pelo nome da área ou quadro da grade, com mm e raio. Viram traços da etapa 9.
- [ ] 10.9 Traço sugerido: transformar a diferença em poucos traços que mais aproximam do alvo. Quem chama aceita, muda ou recusa.
- [ ] 10.10 Laço automático: parar quando chegar ao limite, quando três passadas quase não melhorarem ou quando quebrar uma regra. Ficar sempre com a melhor passada.
- [ ] 10.11 Tentar vários raios e forças ao mesmo tempo, da mesma base, e ficar com a melhor nota.
- [ ] 10.12 Acabamento: tirar a aspereza que o ajuste deixou, sem perder a forma.

**Plug-in de render diferencial**
- [ ] 10.13 O motor entrega malha, área, vistas e câmeras em volta da direção da área. O plug-in devolve para onde cada ponto deve ir, e o motor confere e aplica.
- [ ] 10.14 Dois modos: ponto a ponto para alisar e gaiola para mover uma parte inteira.
- [ ] 10.15 Primeira versão em Python com o DRTK (licença MIT), que já usamos. O `nvdiffrast` fica fora: a licença não permite uso comercial.
- [ ] 10.16 O laço, a nota e o acabamento são os mesmos, com ou sem o plug-in.

**Confiar no número**
- [ ] 10.17 Calibrar com o passado: a nota precisa pôr as versões que você aprovou à frente das que recusou. Onde errar, ela só avisa, não decide.
- [ ] 10.18 Resposta em até 10 linhas: nota antes e depois, onde falta, regra em risco e próximo traço.
- [ ] 10.19 Imagem só no fim, um antes e depois para você aprovar. Número bom não basta: num teste tudo passou e a orelha saiu com facetas.

**Pronto quando:** nas cinco áreas de teste da sololeving (vinco, orelha, lateral do cabelo, queixo e topo do cabelo), passam as 5 com alvo 3D só com o motor e 4 com vistas usando o plug-in, sem ninguém abrir imagem no meio; o alvo de IA reprovado em dezembro é recusado; a nota acerta 8 de cada 10 pares aprovado e recusado; e você aprova o resultado.

## Etapa 11: textura (G)

É a etapa de maior risco: no projeto atual, textura foi motivo de 24 das 71 versões descartadas.

**UV**
- [ ] 11.1 Marcar e limpar costura, abrir, abrir automático por ângulo e projetar por vista, cubo, cilindro ou esfera: `textura_criar`, `uv_refazer`. A ligação de Rust com o `xatlas` é de 2019; provavelmente será preciso refazê-la.
- [ ] 11.2 Editar UV: mover ilha, prender ponto, costurar, relaxar, igualar escala, arrumar no espaço e ver a distorção.

**Camadas e pintura**
- [ ] 11.3 Imagens em camadas: base, pele, roupa, olhos e retoque, com máscara, opacidade e modos de mistura.
- [ ] 11.4 Pincéis de pintura: Draw, Soften, Sharpen, Smear, Clone, Fill (com tolerância e degradê) e Mask. Conta-gotas, paleta, imagem no pincel e simetria.
- [ ] 11.5 Pintura por comando: `textura_pintar`, `textura_recolorir`, `textura_ajustar`, `textura_imagem`.
- [ ] 11.6 Projetar foto ou vista: `textura_projetar`, `projetar_vistas`.

**Passar entre malhas (bake)**
- [ ] 11.7 Cor de uma malha para outra, com gaiola, distância máxima e margem nas costuras: `textura_transferir`, `textura_casca_vizinha`, `textura_hibrida`.
- [ ] 11.8 Outros mapas: normal, altura, cavidade e sombra de contato.
- [ ] 11.9 Material simples: cor, brilho, metal, transparência e relevo por normal.

**Limpeza e rosto**
- [ ] 11.10 Limpar: `textura_limpar_pontos`, `textura_uniformizar`, `textura_tom_pele`.
- [ ] 11.11 Detalhe do rosto: `textura_detalhe`, `textura_detalhe_incluir`, `textura_ilha_extra`, `textura_desenhar`. Nunca trocar a cor do olho.
- [ ] 11.12 Conferência de cor: diferença por área e aviso de costura visível.
- [ ] 11.13 Refazer sozinha a textura quando a malha mudar, aproveitando as camadas.

**Pronto quando:** passar a textura da sololeving para uma malha refeita não deixa costura visível nem ponto solto, e você aprova o antes e depois.

## Etapa 12: rosto, cabeça, corpo e cabelo (G)

São as operações próprias do IMAGINU. Usam tudo o que veio antes.

- [ ] 12.1 Marcos do corpo e do rosto: `marcar-corpo`, `medir-corpo`, `segmentar-pele`, `blueprint`, `previa`.
- [ ] 12.2 Deformação que preserva detalhe (ARAP), base do pescoço e do busto: `registrar_nao_rigido`, `reconstruir_pescoco`, `reconstruir_faixa`.
- [ ] 12.3 Rosto: `deformar_quadro`, `simetrizar_rosto`, `moldar_rosto`, `transplantar_rosto` e o comando `comparar-rosto`.
- [ ] 12.4 Busto: comando `busto`, `trocar_busto`, `alisar_corte`, `alisar_juncao`, com `secoes-pescoco` e `inspecionar-encaixe` para conferir.
- [ ] 12.5 Cabeça: `encaixar_cabeca`, `escalar_cabeca`, `trocar_cabeca`, `estender_pescoco`, `fundir_pescoco`, `fundir_figura`, `remover_crosta`.
- [ ] 12.6 Pele do pescoço e capuz: `trocar_pele_pescoco`, `transferir_relevo`, `harmonizar_pele`, `forro_capuz`.
- [ ] 12.7 Corpo: `alongar_membro`, `engrossar_membro`.
- [ ] 12.8 Cabelo: comando `cabelo`, `cabelo_pontas`, `cabelo_realcar`, `cabelo_varrer`, `cabelo_colorir`.

**Pronto quando:** os casos reais passam e você aprova rosto, pescoço e cabelo lado a lado com a versão atual.

## Etapa 13: porta para a tela, scripts e Claude (M)

- [ ] 13.1 Servidor local com a sessão aberta. Tela e Claude usam as mesmas operações e o mesmo histórico.
- [ ] 13.2 Canal rápido para a tela: mandar só o pedaço da malha que mudou.
- [ ] 13.3 Eventos para a tela: seleção, alvo desenhado (linha, contorno ou área), progresso, cancelar, desfazer, aviso e aprovação.
- [ ] 13.4 A tela reaproveita tudo: clicar numa parte mostra o recibo, a lista de problemas vira painel e cada pedido vira botão.
- [ ] 13.5 Ponte para o Claude (MCP, com `rmcp`), separada e opcional. Poucas ferramentas e gerais, como abrir, achar área, ver problemas, medir, ensaiar, corrigir, esculpir até o alvo, conferir e explicar uma operação. Não carregar as 99 de uma vez.
- [ ] 13.6 Receita com parâmetros: salvar uma sequência aprovada, os valores que podem variar e o que não pode mudar. Repetir em outra área ou figura sem novo plano, e recusar se mudar algo da segunda lista.
- [ ] 13.7 Plug-in de IA 3D: o comando `ia` de hoje vira plug-in, que recebe os insumos, chama o Hi3D no Modal e devolve a malha alinhada.
- [ ] 13.8 Guia para escrever plug-in, com modelo pronto em Python e em Rust.
- [ ] 13.9 Vídeo e página do modelo: comandos `video` e `vitrine`.
- [ ] 13.10 Documento da porta, com exemplos, para começar a interface gráfica.

**Pronto quando:** uma página de teste abre um modelo, marca uma área, dá uma pincelada e desfaz, e o Claude enxerga a mudança em números.

## Etapa 14: usar no trabalho real, pelo GitHub (M)

O motor não entra no `imaginu-3d`. São dois projetos: este publica versões no GitHub, e o `imaginu-3d` escolhe qual usar e quando trocar. Assim dá para mexer no motor sem risco para uma entrega em andamento.

**Provar contra o antigo**
- [ ] 14.1 Rodar os planos antigos em lote e listar o que ficou diferente. Há 401 planos salvos; começar pelos das versões entregues.
- [ ] 14.2 Refazer a eudes47 e a sololeving do início ao fim só com o `mixer`.
- [ ] 14.3 Comparar STL, peças e textura com o que foi entregue, e imprimir uma peça de prova.
- [ ] 14.4 Fazer duas correções novas de cliente nos dois programas, lado a lado.
- [ ] 14.5 Comparar tempo e tokens com o medido em 0.11.

**Publicar o motor**
- [ ] 14.6 Versão com número (`v1.0.0`) na página de versões do repositório: o `mixer` já compilado, os plug-ins, a soma SHA-256 de cada arquivo e a lista do que mudou. Só sai de um commit em que o `./dev teste` passou, e só quando você pedir.
- [ ] 14.7 Conferir antes de publicar que nada de cliente vai junto: nem modelo, nem imagem, nem as pastas `casos` e `trabalhos`.
- [ ] 14.8 Promessa entre os dois projetos: comandos, plano em JSON e formato da resposta. Mudança que quebra plano antigo sobe o primeiro número da versão e vem escrita na lista. `mixer --version` diz qual está em uso.

**Usar no `imaginu-3d`** (mudança feita lá, em conversa própria naquele projeto)
- [ ] 14.9 Um arquivo guarda o número e a soma da versão escolhida. Um atalho pequeno baixa essa versão do GitHub uma vez, sem precisar de chave, confere a soma e roda no Docker, sem internet depois disso.
- [ ] 14.10 Modelos, trabalhos e versões de cliente ficam na pasta do `imaginu-3d`. O motor recebe o caminho e não guarda nada do lado dele.
- [ ] 14.11 Atualizar ou voltar é só trocar o número. O caminho antigo, com o Blender, continua disponível até você mandar tirar.

**Pronto quando:** duas entregas seguidas saem pelo `imaginu-3d` com a versão baixada do GitHub, sem abrir o Blender e sem a pasta `mixer-model` por perto; voltar para a versão anterior funciona; e você aprova as duas.

## Etapa 15: segunda leva da base (G)

Nada aqui impede as entregas. Escolha pela falta que fizer no uso.

- [ ] 15.1 Pano: pincel e filtro que simulam tecido, para puxar, apertar e formar dobra. É o primeiro da fila, porque dobra de roupa já deu trabalho aqui.
- [ ] 15.2 Pose: Pose e Boundary, para dobrar braço, perna e aba sem esqueleto.
- [ ] 15.3 Pincéis restantes: Clay Thumb, Scrape Multiplane, Thumb, Nudge, Rotate, Relax Slide, Scene Project e Density.
- [ ] 15.4 Cor na escultura: Paint, Smear e Blur, com cor por vértice.
- [ ] 15.5 Níveis de detalhe que vão e voltam (Multiresolution) e seus dois pincéis de deslocamento.
- [ ] 15.6 Curvas editáveis, giro em torno de eixo e parafuso.
- [ ] 15.7 Modificadores e edições raras da lista "Base do Blender".
- [ ] 15.8 Uso por Python (`pyo3`), para os scripts que já existem.

**Pronto quando:** cada item escolhido tem teste próprio e foi usado numa figura real.

## Como cada operação é feita

1. Ler a versão atual em Python e anotar o que ela promete, os limites e as falhas já vistas.
2. Escolher os casos de teste, inclusive um em malha irregular.
3. Escrever a operação em Rust, com o contrato.
4. Rodar os casos e medir a diferença em mm contra o resultado antigo.
5. Se mudou a aparência, mostrar antes e depois para você aprovar.
6. Medir tempo e memória. Se ficou mais lenta que a antiga, corrigir antes de seguir.

Diferença aceita, a confirmar na etapa 2: até 0,001 mm nas operações exatas e até 0,05 mm nas aproximadas (volume, redução e alisamento).

Os testes atuais viram parte do teste único: `autoteste`, `autoteste-pecas`, `teste-corpo`, `teste-fase3`, `teste-gerar`, `teste-ops-locais` e `teste-roupas`.

## Bibliotecas

Conferidas no crates.io em 26/12/2026. "Testada" quer dizer que a biblioteca de origem já rodou nas nossas malhas em Python; nenhuma foi testada em Rust.

| Para quê | Biblioteca | Licença | Situação |
|---|---|---|---|
| Contas 3D | `glam` 0.34 | MIT ou Apache-2.0 | Em uso (etapa 1) |
| Usar todos os núcleos | `rayon` 1.12 | MIT ou Apache-2.0 | Em uso (etapa 1) |
| Raio e proximidade | `parry3d` 0.31 | Apache-2.0 | Em uso (etapa 2). Contra `obvhs` e `bvh`: monta mais devagar, mas responde antes e usa menos memória |
| Booleana | `manifold3d` 0.5 | Apache-2.0 | Origem testada; é ligação para C++ |
| Booleana, reserva | `boolmesh` 0.2, toda em Rust | MPL-2.0 | A testar |
| Reduzir triângulos | `meshopt` 0.7 | MIT ou Apache-2.0 | Origem testada, sem UV |
| Volume para malha | `fast-surface-nets` 0.2 | MIT ou Apache-2.0 | A testar |
| Sistemas de equações | `faer` 0.24 | MIT | A testar |
| Triangular furos | `spade` 2.15 e `robust` 1.2 | MIT ou Apache-2.0 | A testar |
| Abrir UV | `xatlas-rs` 0.1 | MIT | Parada desde 2019 |
| STL, OBJ e PLY | leitura e gravação nossas | – | `tobj` e `stl_io` ficaram de fora: a solda e a ordem dos vértices precisam ser nossas |
| Ler GLB | `gltf` 1.4 | MIT ou Apache-2.0 | Em uso (etapa 1); a gravação é nossa |
| 3MF | gravação nossa, com `zip` 9 | MIT | `threemf` não tem cores; `lib3mf` 0.1 recusa malha com aresta de 4 faces e ficou só nos testes |
| Formato `.mixer` | `zstd` 0.14 e `bytemuck` 1 | livres | Em uso (etapa 1) |
| Imagens | `image` 0.25 e `png` 0.18; letras com `font8x8` 0.3 | MIT ou Apache-2.0 | Em uso (etapa 2); o desenho da figura é nosso |
| Contrato | `serde_json`, `schemars` 1.2 | livres | Em uso (etapa 3) |
| Plug-in de render diferencial | DRTK, em Python | MIT | Usada nos testes de dezembro; fora do motor |
| Ponte para o Claude | `rmcp` 3.17 | Apache-2.0 | A testar |

## Base do Blender: o que entra e quando

Comparado com os índices do manual oficial do Blender em 26/12/2026. **1ª** = etapas 1 a 11. **2ª** = etapa 15. **Fora** = não planejado.

**Seleção**
- 1ª: Box, Circle, Lasso, More/Less, Invert, Select Linked, Similar, All by Trait, Sharp Edges, Mirror, By Attribute e laço de borda.
- 2ª: Random, Checker Deselect e Side of Active.
- Fora: laço de quads (Select Loops).

**Transformar e objetos**
- 1ª: Move, Rotate, Scale, Mirror, Align Objects, Snap, Transform Orientation, Pivot Point, Proportional Editing, Duplicate, Join, Separate, Parenting, Apply, Clear, Convert e Show/Hide.
- 2ª: Randomize, Duplicate Linked, Constraints e Track.
- Fora: Rigid Body e Animation.

**Edição de malha**
- 1ª, volume: Extrude (Region, Along Normals, Individual, Manifold), Inset Faces, Bevel, Solidify Faces, Bridge Edge Loops, Fill, Poke Faces, Convex Hull, Intersect (Boolean).
- 1ª, corte: Bisect, Knife Project, Subdivide, Rotate Edge, Connect Vertex Path, Connect Vertex Pairs, Rip Vertices, Split, Symmetrize, Intersect (Knife), New Edge/Face from Vertices.
- 1ª, arrumação: Merge, Clean Up, Deleting & Dissolving, Normals, Shading, Smooth Vertices, Smooth Vertices (Laplacian), Slide Vertices, Edge Slide, Triangulate Faces, Beautify Faces, Weld Edges into Faces, Vertex Groups, Weights, Set Attribute.
- 2ª: Spin, Screw, Wireframe, Hooks, Vertex Crease, Snap to Symmetry, Un-Subdivide, Knife Topology Tool, Rip Vertices and Fill, Rip Vertices and Extend, Extrude to Cursor e Sort Elements.
- Fora: Loop Cut and Slide, Offset Edge Slide, Subdivide Edge-Ring, Grid Fill, Triangles to Quads, Poly Build, Blend from Shape, Propagate to Shapes e Make Vertex Parent.

**Modificadores**
- 1ª: Mirror, Array, Boolean, Bevel, Decimate, Remesh, Solidify, Subdivision Surface, Triangulate, Weld, Curve to Tube, Mesh to Volume, Volume to Mesh, Smooth, Laplacian Smooth, Corrective Smooth, Displace, Shrinkwrap, Lattice, Simple Deform, Curve, Data Transfer, Weighted Normal e Smooth by Angle.
- 2ª: Multiresolution, Mask, Wireframe, Screw, Skin, Edge Split, Scatter on Surface, Cast, Hook, Laplacian Deform, Mesh Deform, Surface Deform, Volume Displace, Warp, UV Project, UV Warp e Normal Edit.
- Fora: Armature, Build, Wave, Mesh Cache, Mesh Sequence Cache, Weight Edit, Weight Mix, Weight Proximity, Geometry Nodes e os de física.

**Escultura: os 32 tipos de pincel**
- 1ª: Draw, Draw Sharp, Clay, Clay Strips, Layer, Inflate, Blob, Crease, Smooth, Plane, Pinch, Grab, Elastic Deform, Snake Hook, Mask e Draw Face Sets.
- 2ª: Clay Thumb, Scrape Multiplane, Thumb, Pose, Nudge, Rotate, Relax Slide, Boundary, Scene Project, Cloth, Density, Paint, Smear, Blur, Erase Multires Displacement e Smear Multires Displacement.

**Escultura: o resto**
- 1ª: Mask, Hide, Face Set e Trim por gesto, Line Project, Mesh Filter, Mask by Color, Edit Face Set, Expand, Mask Extract, Mask Slice, Dyntopo e Voxel Remesher.
- 2ª: Cloth Filter, Color Filter e Multiresolution.

**UV e pintura**
- 1ª: costura, abrir, projeções, Pack Islands, Pin, Merge, Split, Rip, ímã e espelho de UV; pincéis Draw, Soften, Sharpen, Smear, Clone, Fill e Mask; bake de cor, normal, altura e sombra de contato.
- 2ª: Vertex Paint, bake de luz e pintura direto na imagem 2D.
- Fora: Pixel Art e UDIM.

**Ver e medir**
- 1ª: cinza, textura, arame, sobreposição de defeitos, corte para ver por dentro, régua, ângulo, isolar, imagem de referência ao fundo, câmera reta e com perspectiva; Overhang, Thickness, Intersections, Distortion e Sharp Edges.
- 2ª: anotação sobre o modelo.

**Geral**
- 1ª: desfazer com histórico, salvar sozinho e recuperar, trazer objeto de outro arquivo e biblioteca de peças e pincéis.
- Da tela, não do motor: alças de mover e girar, atalhos, cursor do pincel e janelas. O motor entrega a conta pronta para elas.

## O que fica de fora

- Modelo de IA dentro do motor: só por plug-in.
- Animação, esqueleto, física, fluido, partículas e fumaça.
- Editor de nós, composição, editor de vídeo e render realista.
- Quads, corte em anel, curvas NURBS e modelagem técnica (CAD, STEP e roscas). Peça técnica continua no projeto `imaginu-3d-geometria`; os dois trocam peças por STL ou 3MF.
- Os itens "Fora" da lista acima.
- Leitura direta de `.blend`: as versões antigas entram pelo `conversor`.

## Riscos

| Risco | O que fazer |
|---|---|
| Textura sair pior que a do Blender | Manter o caminho atual para textura até você aprovar a etapa 11 |
| Mapa da figura dividir mal uma malha de IA | Juntar e dividir partes por comando, etiquetas na vista e pergunta na dúvida |
| Plug-in travar ou devolver malha ruim | Processo separado, limite de tempo e a mesma conferência das operações do motor |
| Nota boa com aparência ruim | Vista escondida, aspereza por faixa, calibração com versões recusadas e sua aprovação no fim |
| `xatlas` em Rust não servir | Fazer nossa ligação com o original em C++, que é MIT |
| `manifold3d` depender de C++ | Aceitar no computador; testar `boolmesh` se um dia rodar no navegador |
| 8 GB de memória apertarem com malha grande | Limite no contêiner, medir o pico em cada etapa e compilar com menos tarefas ao mesmo tempo |
| Folga certa na conta e errada na impressão | Cupom antes da figura inteira; o resultado ajusta o perfil da impressora |
| Projeto grande parar no meio | As etapas 3 e 7 já entregam algo que funciona sozinho |
| Resultado diferente do antigo sem ninguém ver | Casos reais rodam a cada mudança, não só no fim |
| Versão nova do motor atrapalhar uma entrega | O `imaginu-3d` fica preso a um número de versão e só troca quando você quiser |

## Primeiro passo

Abrir uma conversa nova na pasta `~/Projetos/mixer-model` e pedir:

> Leia o PLANO.md e faça a etapa 0.
