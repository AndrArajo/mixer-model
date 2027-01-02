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
| 8 | Comandos simples: consertar, separar e unir com um pedido; escrita curta e arquivo da figura | G | – |
| 8B | Peças por fórmula: medida com nome, contorno, giro e rosca | G | – |
| 8C | Testes mais rápidos: medir de novo os unitários e os gerais, e cortar a espera | M | – |
| 9 | Escultura | G | 65% |
| 9B | Peça por fórmula mais firme e mais dinâmica: defeitos da 0.8.1, começar do zero, texto e contraparte ligados à medida | M | – |
| 10 | Escultura guiada por números, e plug-in de render diferencial | G | – |
| 10B | Repositório privado: o André muda no GitHub, e o que baixa de lá passa a usar chave | P | – |
| 11 | Textura | G | 86% |
| 12 | Rosto, cabeça, corpo e cabelo, como plug-in | G | 100% |
| 12B | Testes mais rápidos: o que faltou da 8C | P | – |
| 13 | Porta para a tela, scripts e Claude; a tela é outro projeto | M | – |
| 14 | Usar no trabalho real: o `imaginu-3d` baixa o motor pronto do GitHub | M | – |
| 15 | Segunda leva da base do Blender | G | – |
| 16 | Fatiador como plug-in, num projeto novo: `mixer-fatiador-plugin` | M | – |
| 17 | CAD (`build123d`, STEP) como plug-in, num projeto novo: `mixer-cad-plugin` | M | – |
| 18 | Provar na impressora: cupom de folga, pinos e uma peça inteira | P | – |

\* Acumulado sobre os 1.331 usos de operação gravados nos planos do `imaginu-3d`. Mostra a ordem de importância, não a qualidade.

**Marcos**
- **Fim da 3:** uma correção simples anda do começo ao fim, e um plug-in de exemplo já se conecta.
- **Fim da 4:** dá para apontar qualquer área da figura por nome ou número, com conferência.
- **Fim da 7:** já dá para preparar uma figura para impressão sem Blender.
- **Fim da 8:** consertar e separar em peças sai com poucos pedidos.
- **Fim da 8B:** peça sob medida nasce no motor e muda de tamanho trocando uma medida.
- **Fim da 10:** dá para esculpir até um alvo, com o motor medindo se está chegando perto.
- **Fim da 13:** a interface gráfica pode começar, em projeto próprio. Para adiantar, uma tela que só mostra o modelo já cabe depois da 3.

## Decisões que valem para tudo

1. **Figura em triângulos, peça sob medida por fórmula.** Triângulo é o que chega da IA e o que vai para a impressora. A partir da etapa 8B, base, pino, encaixe e peça técnica ficam guardados como fórmula e só viram triângulo na hora de juntar, conferir ou exportar. Até lá, só triângulos. Sem quads, não haverá corte em anel (loop cut).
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
13. **Tudo se expande por plug-in, quando precisar.** Pedido, operação, detector de problema, regra, alvo, encaixe, pincel, textura e formato de arquivo aceitam um de fora, sem mudar o motor. O de fora aparece e é chamado como os da casa. Ele pode somar e deixar mais rígido; nunca desliga conferência, trava, zona, limite ou versão. O motor vem completo e funciona sem nenhum.
14. **A peça é conferida como vai ser impressa.** Apoio, balanço, degrau de camada e detalhe fino se medem com a peça deitada na mesa dela, com o bico e a camada do perfil, não na posição da montagem.
15. **Impressão e configuração se mudam de fora.** Quem usa o motor troca impressora, bico, material, folga, limite e regra de impressão num arquivo do próprio projeto, sem recompilar e sem pedido de mudança aqui. O que vem no motor é só o padrão. O que não couber em arquivo entra por plug-in, também na pasta de quem usa. O que protege a malha (fechada, sem cruzamento novo, zona, trava e versões) não se desliga por configuração: só por aceite escrito, pedido a pedido.
16. **O motor dá insumo e padrão; não faz tudo** (André, 31/12/2026). Entra aqui a peça que vários projetos e plug-ins reaproveitam: conta, medida, conferência, mapa, imagem simples, formato e contrato. O acabamento de um projeto só (arrumação, apresentação, estilo, sequência própria de trabalho) fica no projeto ou num plug-in. Antes de cada item novo, perguntar: outro projeto usaria isto igual? Se não, o motor oferece a parte comum, e o resto sai daqui.
17. **Toda função nasce pronta para a tela e para a IA** (André, 31/12/2026), mesmo sem haver tela ainda. As duas passam pela mesma interface: um pedido em dados entra, e sai a mesma resposta; nada existe só para uma delas. Muda só o que cada uma lê primeiro: a IA, números em poucas linhas; a tela, a malha que mudou. A conta fica na biblioteca, recebe e devolve dados, e o comando é só uma casca. O que demora deve poder informar o andamento e parar no meio. A tela em si é outro projeto.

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
- [x] 5.1 Vértice, aresta e face por clique, caixa, círculo e laço. Somar, tirar, inverter, crescer e encolher.
- [x] 5.2 Seleção por critério: ligados, parecidos, borda, aresta viva, lado espelhado, material, cor e defeito. Salvar grupo com nome e peso.

**Mover e organizar**
- [x] 5.3 Mover, girar, escalar e espelhar: `transformar`, `escalar`, `girar`, `puxar`, `inflar`, `mover_vertices_npz`, `espelhar_regiao`.
- [x] 5.4 Apoios: pivô, ponto de referência, eixo global, local, da vista ou da normal, ímã, queda suave e valor digitado.
- [x] 5.5 Objetos: duplicar, juntar, separar, pai e filho, grupo, origem, alinhar, encostar no chão, esconder, travar e aplicar a transformação.

**Criar e editar**
- [x] 5.6 Formas prontas: plano, grade, cubo, círculo, esfera, icosfera, cilindro, cone, anel, texto e tubo por linha.
- [x] 5.7 Criar volume: extrudar (junto, pela normal ou cada face), inserir face, chanfrar, dar espessura, ligar bordas, preencher e envoltória.
- [x] 5.8 Cortar e dividir: plano, faca por linha, subdividir, virar aresta, ligar vértices, rasgar, separar e simetrizar.
- [x] 5.9 Arrumar: unir por distância, colapsar, dissolver, apagar e normais: `limpar`, `remover_fragmentos`, `apagar_cascas_pequenas`, `apagar_faces_pontos`, `preencher_buracos`.
- [x] 5.10 Superfície: `suavizar` sem encolher, `achatar`, sombreado liso ou facetado e aresta viva.

**Modificadores e troca de malha**
- [x] 5.11 Pilha de modificadores: ligar, desligar, mudar a ordem, duplicar e aplicar, sem mexer na malha original.
- [x] 5.12 Modificadores de forma: espelho, repetição, subdivisão, chanfro, deslocamento por imagem, projeção sobre outra malha, gaiola, dobrar, torcer, afunilar e seguir curva.
- [x] 5.13 Entrada de malha calculada fora: `aplicar_posicoes`, `transferir_posicoes_escala`, `substituir_malha_npz`, `inserir_casca_npz`.
- [x] 5.14 Volta da escultura feita no Blender: `aplicar_escultura`.
- [x] 5.15 Trazer objeto de outro arquivo e guardar peças prontas numa biblioteca (bases, pinos, acessórios).

**Pronto quando:** cada função bate com o Blender nas formas de teste (até 0,001 mm nas exatas) e os casos reais desta etapa passam.

**Resultado:** 100 formas de teste batem com o Blender, até 0,001 mm nas exatas e 0,05 mm em `seguir_curva`. Nove operações não têm par lá e são conferidas pela própria conta; a lista e o motivo estão em `testes/motor/operacoes/blender.rs`. Nos casos reais, v01, v05 e v06 da eudes47 e v206, v80 e v156 da sololeving saem iguais às versões antigas (menos de 0,001 mm). Exceções: a v80 e a v156 só passam aceitando parede fina, que o motor antigo não via; a v05 pede o limite contado em triângulos; a v114 é recusada, porque a limpeza dela abria a malha. O texto pronto usa a letra do próprio motor, sem fonte de fora.

## Etapa 6: sólidos e conserto (G)

- [x] 6.1 Unir, subtrair e intersectar com `manifold3d`, mantendo UV e material: `adicionar_forma`, `remover_forma`, `dividir`.
- [x] 6.2 Faces no mesmo plano: unir e subtrair peças que se encostam exatamente, sem abrir fenda nem deixar lasca. Vira forma de teste.
- [x] 6.3 Volume em grade (SDF) que só ocupa memória perto da superfície, e volta para malha.
- [x] 6.4 Refazer a malha por volume: `remesh_voxel`, com 0,25 mm de padrão.
- [x] 6.5 Reduzir triângulos sem estragar a UV nem abrir furo: `decimar`, com `meshopt`.
- [x] 6.6 Tapar furo difícil com tampa lisa: `reparar_furos`, `refinar_tampa`, `costurar_npz`, `remendar_local`, `limpar_intersecoes`.
- [x] 6.7 Resolver sistemas grandes de equações (`faer`) e, com isso, alisar vinco sem perder forma: `fairing_local`.
- [x] 6.8 Espessura: `engrossar` só onde falta, e casca com espessura fixa.
- [x] 6.9 Fechar vão e emendar: `fechar_sdf`, `fresta`, `emenda_tubo_smin`, `fechar_npz` e o comando `fechar-local`.
- [ ] 6.10 Só se um plano antigo pedir: `engrossar_sdf`, já superada. Nenhum caso pede: não foi feita.

**Pronto quando:** nenhum caso sai com furo novo, a booleana na eudes47 leva até os 2,1 s medidos com Manifold e a v07 da eudes47, defeituosa, é recusada.

**Resultado:** a booleana na eudes47 leva de 0,4 a 1,3 s, e a v07 é recusada em unir, subtrair e dividir. Dezessete formas de teste batem com o Blender; oito operações não têm par lá, e o motivo está em `testes/motor/operacoes/blender.rs`. Nenhum caso real sai com furo novo nem com cruzamento novo feito por nós. Contra as versões antigas da sololeving: v52, v69, v183, v208 e v212 a menos de 0,1 mm, v114 a 0,27 e v152 a 0,41 (90 pontos); a v04 da eudes47 a 0,12.

- **Engrossar, sololeving:** na capa (v148) sobram 765 pontos finos, contra 3185 na época; no conserto local (v172), 544 contra 732. Nas pontas (v149) sobram mais, 5986 contra 3710, porque a antiga criou 15 mil cruzamentos para chegar lá.
- **v114:** continua recusada com a limpeza de 0,005 mm, que abre a malha. Sem essa limpeza, passa e fecha todos os furos.
- **v04 e v212:** só passam aceitando parede fina por escrito, como a v80 e a v156. A v04 fica com 427 cruzamentos, que já vêm no arquivo do enchimento (465 nele, 610 na versão antiga).
- **`remesh_voxel` com 0,25 mm** recusa as duas figuras, que têm películas mais finas que isso (7,7 e 19,6 mm²). Para aceitar a perda existe `pode_sumir_mm2`.
- **Conferência:** quando o vértice só anda, a parede de antes e a de depois são medidas também na mesma direção. Antes disso, engrossar uma chapa simples era recusado por causa da quina.

## Etapa 7: peças e impressão (G)

Roda do começo ao fim sem o André (pedido dele). Na dúvida, vale a escolha mais segura e que dá para desfazer, e ela vai escrita no relatório. Imprimir o cupom fica para a etapa 18 e não segura nenhuma outra: até lá vale a folga de 0,3 mm.

**Configurar de fora (vem primeiro)**

Hoje o `perfis.json` é embutido no programa ao compilar, e as nove regras do critério são fixas no código: mudar uma impressora exigiria mexer neste repositório. Tudo o que esta etapa criar já nasce lendo de fora.

- [x] 7.26 Pasta de configuração no projeto de quem usa, por `--config PASTA`, por variável de ambiente ou `mixer/` na pasta atual: `perfis.json` (impressora, bico, camada, material), `encaixes.json` (folga por tipo, pino, cupom), `regras.json` e `plugins/`. Sem a pasta, valem os padrões do motor.
- [x] 7.27 Quatro camadas, da mais fraca para a mais forte: motor, projeto, trabalho e pedido. Cada uma escreve só o que muda, e um perfil pode partir de outro (`"herda": "fdm"`). `mixer config` mostra cada valor e de onde ele veio; `mixer config conferir` acha erro antes de usar.
- [x] 7.28 Nenhum número de impressão preso no código: parede, folga, balanço, degrau, pino, logo, camada, brim, cupom e densidade. Um teste muda cada campo por fora e confere que a resposta muda junto.
- [x] 7.29 Regra de impressão com limite próprio e força `impede`, `avisa` ou `desligada`. Regra nova sem programar, juntando medida, área e limite que o motor já conhece, como parede mínima só nas pontas da capa.
- [x] 7.30 Campo próprio do projeto vai no bloco `extra`: o motor guarda, não interpreta e entrega ao plug-in e ao 3MF. Fora dele, campo desconhecido é recusado, com sugestão, para erro de digitação não passar calado.
- [x] 7.31 Plug-in na pasta de quem usa, com os tipos que já existem: `medida` para conferência própria e `arquivo` para exportar do jeito do fatiador dele. `exportar` pode chamar esse plug-in no lugar do formato padrão.
- [x] 7.32 Configuração do fatiador que o projeto quiser vai inteira para dentro do 3MF, sem o motor precisar entender cada campo.
- [x] 7.33 A configuração tem número de formato: a antiga continua abrindo em motor novo. A versão do modelo guarda os valores usados, para uma entrega antiga sair igual mesmo que o arquivo mude.

**Peças, encaixe e exportação**

- [x] 7.1 Base: `achatar_base`, `trocar_base_npz` e logo gravado com `gravar_npz`. Entram também as duas criadas no `imaginu-3d` em dezembro: `trocar_tampa_npz` (troca só o fundo e solda o aro, sem booleana) e `trocar_peca_npz` (troca a peça inteira e traz peças avulsas).
- [x] 7.2 Dividir em peças por material ou altura: `separar_pecas`, `separar_acima_de_z`, `transferir_volume` e o comando `pecas-campo`. Acertar antes o `cortar_plano`: tampar um contorno grande leva até meio minuto, e ele falha onde a superfície se cruza.
- [x] 7.3 Encaixe: `pinos`, `refazer_face_npz` e `assentar_superficie_npz`. Folga por tipo, sempre medida por lado: atrito 0,05, deslizante 0,20 e livre 0,40 mm. São valores de partida; os 0,3 mm de hoje seguem como padrão dos pinos até o cupom calibrar.
- [x] 7.4 `pecas-conferir`: folga menor e típica, contato, vão, volume que se cruza e cascas entre as peças. Recusar apertado e frouxo.
- [x] 7.5 Zona livre: espaço ou distância que nada pode invadir, como "o cabelo fica a 0,5 mm do óculos". Vale para toda operação, não só para o encaixe.
- [x] 7.6 Montagem em movimento: simular a peça entrando e saindo pelo caminho do encaixe e dizer onde ela bate. Peça que cabe parada, mas não dá para instalar, é recusada.
- [x] 7.7 Cupom de teste: exportar só a fatia do encaixe, com três folgas numeradas, para imprimir em minutos. A folga que servir vai para o perfil da impressora e do material.
- [x] 7.8 `imprimir`: diagnóstico por área e plano de conserto só onde precisa.
- [x] 7.9 `exportar` STL e 3MF até 2 milhões de triângulos. Recusar se houver bloqueador, salvo ordem explícita.
- [x] 7.14 Fatiador num contêiner próprio (PrusaSlicer do Debian, por linha de comando), só para teste: abre e fatia cada STL e 3MF exportado. Programa à parte, como o Blender: não entra no motor nem na versão publicada.

**O que a primeira impressão real ensinou (base da sololeving, 27/12)**

A base da v215/v216 passou na conferência e saiu ruim da impressora: o topo veio com 5 degraus, um dos três pinos caiu e o logo quase não aparecia. Nada disso era defeito de malha. O `imaginu-3d` corrigiu na v217 e na v218, que ainda não foram impressas.

- [x] 7.15 Plano da mesa por peça: cada peça guarda a face que apoia, e `exportar` a deita em Z = 0. Apoio, balanço e equilíbrio são medidos nessa posição. Recusar se o plano guardado não for o apoio da peça nesta versão.
- [x] 7.16 Aviso de degrau: face grande quase deitada, mas não paralela à mesa. Responder quantos degraus e a que distância (camada ÷ inclinação). Caso medido: 0,44° em 105 mm dá 0,8 mm de desnível e, com camada de 0,16, uma linha a cada 21 mm, igual à foto. Contato entre peças nasce paralelo à mesa das duas.
- [x] 7.17 Pino solto como padrão para pino pequeno: furo nas duas peças e pino impresso deitado, com ponta chanfrada, um lado chato e um de reserva. O pino de Ø5 × 3 mm em pé quebrou entre as camadas. O diâmetro em que o pino em pé passa a servir sai do cupom (7.7).
- [x] 7.18 Logo a partir de imagem: achar o eixo do traço e refazer com largura única, o que salva imagem pequena (150 px). Limites pelo bico: traço de 3 linhas e vão de 2. Conferir que pingos e pontos não sumiram, que se lê de baixo sem espelhar e que sobra material até os furos. Com bico 0,4, o de 35 mm tinha 39% dos vãos menores que uma linha; o de 70 mm, com traço de 1,3, resolveu na conta.
- [x] 7.19 Prévia da primeira camada: quanto de cada rebaixo e furo continua aberto com o bico, a compensação e o brim escolhidos. Pela simulação, o brim interno deixa só 4% do logo aberto, contra 95% sem ele. Conferir essa conta no fatiador da 7.14.
- [x] 7.20 Cuidados do fatiador junto do 3MF, em até 5 linhas e só o que vale para aquela peça: sem brim interno se há furo ou rebaixo na primeira camada, compensação de contorno que aperta pino e furo, e altura de camada que fecha exata.
- [x] 7.21 Altura que fecha com a camada: sugerir espessura e profundidade que caem em camada inteira (a base de 7,88 mm serve para 0,08, 0,12 e 0,16, com a primeira de 0,2).
- [x] 7.22 Peça avulsa de propósito: `soltas` declaradas no plano não contam como casca solta no ar. E triângulos no mesmo plano, em peça inclinada, não podem virar "faces que se cruzam": na v218 foram 155 avisos falsos, provados pela soma das áreas.

**Dados para engenharia, por plug-in**

Cálculo de queda, esforço e quebra não é o foco e não entra no motor. O motor só entrega os dados prontos, para um plug-in não precisar refazer a conta. A resposta simples, se a figura para em pé, já existe na 2.

- [x] 7.10 Pacote `fisica` nos insumos: malha fechada de cada peça, volume, massa, centro de massa, momento de inércia, área de apoio e onde as peças se encostam. Em mm, g e N, com a unidade escrita.
- [x] 7.11 Material no perfil: densidade, preenchimento, resistência e sentido das camadas. Valor sem fonte sai marcado como estimado.
- [x] 7.12 O pedido pode levar área fixa, força e queda, sempre por área com nome. O plug-in devolve nota, um valor por vértice para virar mapa de cor, e onde está o pior ponto.
- [x] 7.13 Plug-in de exemplo: inclinar a figura até ela tombar e responder em graus.

**Levar para o projeto de geometria**

O `imaginu-3d-geometria` (peças sob medida) passa a conferir e exportar pelo motor. O desenho continua lá, no `build123d`, pelo menos até a etapa 8B. Quem pede a mudança é o André, à mão, naquele projeto: daqui sai só o texto do pedido, e lá só se lê.

- [x] 7.23 Prompt pronto em `PROMPT_GEOMETRIA.md`, para copiar e colar inteiro. Diz o que trocar (`validar`, `cupom` e `exportar`), o que não mexer (medidas, desenho, STEP, regras e travas de lá), qual comando do `mixer` faz cada parte e como baixar a versão e conferir a soma. Inclui a pasta de configuração (7.26) já preenchida com os perfis e as folgas de lá. Pede para manter o caminho antigo, rodar os dois nas peças já entregues e mostrar as diferenças antes de trocar. Sem nome de cliente, porque o repositório é público.
- [x] 7.24 Versão de teste do motor (`v0.7.0`) montada, com a soma SHA-256, para o prompt ter o que baixar. Fica pronta nesta máquina; publicar no GitHub, só com o ok do André.
- [x] 7.25 Provar o prompt antes de entregar: rodar cada comando dele numa cópia temporária de uma peça já entregue e comparar folga, parede e veredito com os de lá.

**Pronto quando:** as peças da sololeving v215 e a eudes47 v06 saem fechadas, com a mesma folga, e o fatiador do contêiner (7.14) abre e fatia sem aviso; um arquivo com furo, de propósito, precisa dar aviso nele. Os pinos da v215 entram na simulação sem bater, uma peça de teste que não dá para instalar é recusada, e o cupom sai com as três folgas. A base da v216 precisa dar aviso de degrau e de pino fraco, e a da v218 passar sem nenhum dos dois; as duas entram em `casos`. E os comandos do `PROMPT_GEOMETRIA.md` funcionam numa cópia de uma peça já entregue. Numa pasta fora do repositório e sem recompilar, dá para criar impressora e material, mudar parede e folga, desligar um aviso, criar uma regra e usar um exportador próprio; o motor obedece a cada um, e sem a pasta volta ao padrão.

**Resultado:** as peças da sololeving v215 e a eudes47 v06 saem fechadas, e o fatiador abre e fatia as dez entregas sem aviso; o arquivo com furo de propósito dá aviso. Na v215, base e coluna ficam com 0,30 mm de folga, menor e típica, e os pinos entram e saem sem bater. A v216 avisa 5 degraus, um a cada 21 mm, e três pinos fracos; a v218, nenhum dos dois. O fatiador confirma a prévia da primeira camada: com brim interno sobram 3% do logo aberto (a prévia diz 0%), e sem ele, 100%.

- **Superfície encostada:** a coluna e o personagem da v215 abriam com arestas soltas no fatiador, e o STL da coluna já entregue pelo `imaginu-3d` tem o mesmo defeito. O motor agora recusa esse caso, e a operação nova `desencostar` conserta, movendo menos de 0,01 mm.
- **Triângulos:** o limite de 2 milhões vale por peça. A v215 soma 2,03 milhões nas quatro.
- **Montagem:** a simulação testa linha reta ou trechos dados, e não giro, como o de uma rosca.
- **Revisão no fim:** seis falhas achadas e corrigidas, cada uma com teste: peça aberta ou do avesso na conta do volume dividido; faces só perto dadas como encaixe; furo de pino sem boca; regra de malha afrouxada por valer só numa peça; versão antiga com perfil próprio que não abria; e olho de letra fechado no logo.
- **Geometria:** folgas, volume, massa e contato iguais aos de lá. A parede difere, porque lá se tolera 0,5% da superfície fina; o motivo está no `PROMPT_GEOMETRIA.md`.
- **Publicada:** a `v0.7.0` saiu no GitHub em 29/12/2026, como versão de teste.
- **Falta:** imprimir o cupom, que ficou para a etapa 18. Até lá, vale a folga de 0,3 mm.

## Etapa 8: comandos simples (G)

No Blender, uma tarefa simples pede o modo certo, o objeto ativo, a seleção e várias ferramentas em ordem. Aqui um pedido diz o resultado: o quê, onde e quanto.

| Pedido | O que costuma exigir no Blender |
|---|---|
| `engrossar "indicador direito" ate=1.6` | Entrar em edição, selecionar, empurrar com queda e medir a parede à mão |
| `consertar P7` | Achar o furo, limpar a borda, preencher, alisar e conferir as normais |
| `separar "cabelo" encaixe=pinos folga=0.3` | Separar, tapar os dois lados, criar pinos, fazer duas booleanas e medir a folga |
| `unir "braço" "tronco" suave=2` | Booleana, apagar a emenda, refazer a malha, alisar e refazer a textura |

Feita em duas partes, uma conversa para cada. A primeira já serve sozinha.

### Parte 1: comandos, problemas e plug-ins

**Pedidos**
- [x] 8.1 Três níveis: pedido, operação (as 99) e edição de vértice e face. Quem chama começa pelo pedido e só desce se precisar.
- [x] 8.2 Primeiros verbos: consertar, separar, unir, engrossar, alisar, mover, encaixar e preparar para imprimir. As etapas seguintes acrescentam os seus, como esculpir e pintar.
- [x] 8.3 Nada escondido: sem modo, objeto ativo ou seleção esquecida. Todo pedido leva a área e a unidade.
- [x] 8.4 Valor que faltar vem do perfil de impressão. Parâmetro desconhecido é recusado, com sugestão do nome certo.
- [x] 8.5 Simular: dizer o que mudaria, o risco e as alternativas, sem criar versão.
- [x] 8.6 Erro com saída: "não fiz, a parede ficaria com 0,9 mm; opções: engrossar antes ou reduzir para 0,4 mm".

**Achar e consertar problemas**
- [x] 8.7 Lista de problemas com código (P1, P2...). Cada um já vem com área, medida, gravidade, causa provável e conserto sugerido. Quem chama não precisa selecionar nada.
- [x] 8.8 `consertar` um, vários ou todos os seguros, medir de novo e recusar o conserto que cria problema novo.
- [x] 8.9 Repetir até zerar ou até sobrar só o que pede decisão sua.

**Separar em partes**
- [x] 8.10 Propor as partes pelo mapa da figura: cor, material, tamanho da mesa, balanço e corte escondido. Cada corte vem com área de contato, espessura e se vai aparecer.
- [x] 8.11 Separar com tampa dos dois lados, folga, pino e textura mantida.
- [x] 8.12 Conferir a montagem: peças fechadas, volume somado, folga, zonas livres e caminho de encaixe, com as contas da etapa 7.

**Expandir por plug-in**

Hoje o plug-in só entra por `plugin rodar`: não cabe num plano em JSON nem aparece no `ref` e no `decidir`.

- [x] 8.14 Operação de plug-in dentro do plano, com nome composto, como `"op": "figuras.trocar_cabeca"`. Vale em `corrigir`, `ensaiar`, `sessao`, `desfazer`, `ref`, `decidir` e `mapa`, com os mesmos limites e a mesma resposta. Pode misturar com as do motor no mesmo plano, e ou passa tudo ou nada muda.
- [x] 8.15 Pedido novo: o plug-in devolve um plano de operações, em vez de malha pronta, e o motor confere e executa. Assim ele reaproveita as do motor sem copiar nada.
- [x] 8.16 Outro jeito para um pedido que já existe: `consertar P7 com=NOME`. O jeito do motor é o padrão; o de fora só vale quando pedido ou escolhido no perfil do trabalho.
- [x] 8.17 Detector de problema: acrescenta itens à lista da 8.7, com código próprio, área, medida e conserto sugerido. Também pode acrescentar regra ao critério, nunca tirar.
- [x] 8.34 Validação de impressão por plug-in: a mesma conferência que hoje o motor faz (`analisar`, `imprimir` e a trava do `exportar`) pode chamar também um ou mais validadores de fora, escolhidos na configuração de quem usa. O validador recebe as peças já deitadas, o perfil e as regras, e devolve problemas no formato dos do motor: peça, lugar, medida, se impede ou avisa, e conserto sugerido. Eles entram na mesma lista e na mesma resposta. As regras de impressão do motor podem ser desligadas na configuração e ficar por conta do plug-in; as que protegem a malha, nunca. Validador que falta, trava ou responde errado vira erro com saída, e nunca "passou".
- [x] 8.18 Um registro só para tudo que é da casa e de fora. Nome repetido é recusado, plug-in ausente ou parado vira erro com saída, e o plano guarda nome e versão do que usou.

**Pronto quando (parte 1):** dez tarefas reais comuns saem com até 3 pedidos cada, os defeitos de teste somem sem criar outro, um plug-in de teste acrescenta um pedido, uma operação e um detector sem mudar uma linha do motor, sem ele tudo continua passando, e a sololeving é separada em peças fechadas com a folga certa.

**Resultado (parte 1):** doze tarefas com a eudes47 e a sololeving saem com um ou dois pedidos cada, contando a simulação e a recusa. A cabeça da eudes47 sai com dois pinos. A sololeving v156 vira duas peças fechadas, com 0,30 mm de folga e sem pino: o de 5 mm não cabe nas pernas, e a recusa diz qual cabe. Na v214, base e coluna ganham os três pinos num pedido só. Um plug-in de teste acrescenta pedido, operação, detector e validador sem mudar o motor.

- **Corte que afina:** é recusado quando deixa uma lasca que pesa mais de um décimo dele. A beira inclinada, que sempre afina, e a pontinha solta viram aviso com o lugar.
- **Parede fina pelo código:** desde a `v0.7.0`, o conserto sugerido não dizia onde agir e mexia na peça inteira. Agora age só no lugar, com teste.
- **Recusado de propósito:** o cabelo da sololeving em corte curvo, e engrossar até 1,6 mm a armação dos óculos da eudes47, que não tem para onde crescer.
- **Tempo:** na figura inteira, de 10 a 70 s por pedido; consertar todos os seguros da eudes47 leva 3 min e meio.
- **Provas:** o `./dev teste` inteiro passou nesta máquina em 29/12/2026. Antes, parte das provas rodou no Modal, com licença do André só naquele dia; o volume com os modelos foi apagado de lá.
- **Contra a `v0.7.0` publicada:** nas duas figuras, nenhum campo de JSON sumiu e nenhum código de saída mudou.

**Visto na conferência, para acertar depois da parte A (que muda a conta da parede):** `consertar seguros` leva 3 min 12 s na eudes47 v06 e 3 min 51 s na sololeving v215, onde para no limite de medições; e quase tudo o que impede é parede fina, decidida uma por uma. Falta um jeito de decidir várias de uma vez, com simulação antes.

### Correções pedidas pelo projeto de geometria (A), logo depois da parte 1

Pedido do André de 29/12/2026, depois de usar a `v0.7.0` em 27 versões, 46 peças, 87 encaixes e 125 zonas livres. Os sete itens foram reproduzidos na versão publicada; o número medido está em cada um. Cada item começa por um teste que falha com esse número. O que não está pedido não muda. Rodar `mixer casos` antes e depois e mostrar a diferença. Peça de lá não entra no Git: rosca e baioneta de teste são feitas por fórmula no próprio teste.

- [x] 8.39 **Parede (o mais grave: deixa passar peça fina).** A conta sai só dos vértices, pela diagonal da quina (`Espessura`, em `medir/impressao.rs`). Placa 30×30×0,7 de 8 vértices mede 1,212 e a de 1,0 mede 1,732; subdivididas, 0,700 e 1,000; anel de raios 4 e 7,6 com 0,7 de altura mede 0,98. Medir também dentro das faces, pela normal da face, com erro de até 0,02 mm em qualquer triangulação. Dar a porcentagem da ÁREA abaixo de cada limite, e deixar usar isso nas regras. A porcentagem de vértices continua no campo de hoje.
- [x] 8.40 **Rosca.** Com o eixo dado, face perpendicular a ele não entra na folga típica. A folga menor continua olhando os filetes até a ponta. Lupa M52×0,75 na fase certa: típica 0,37, "frouxo"; sem a ponta plana, 0,11. A M37, igual, dá 0,19.
- [x] 8.41 **Alcance** de `pecas-conferir`: por padrão, o máximo aceito mais 0,5 mm, ajustável por tipo, no lugar do 1,5 fixo. Folga real de 2,0 com faixa [0,3, 3,5] responde "não há duas peças perto"; baioneta com 0,20 e um vão de 1,4 ao lado dá típica 1,40, "frouxo".
- [x] 8.42 **Aperto permitido.** Se a faixa aceita folga negativa e a menor está dentro dela, o volume dividido não recusa. Pino com -0,04 em atrito [-0,05, 0,15] é recusado por 12,55 mm³. Fora da faixa, continua recusando.
- [x] 8.43 **Peça pequena.** A operação `mesa` recusa o calço de 60,6 mm² ("só 60.6 mm² planos encostam"). Contato pequeno vira aviso de brim; `mesa_errada` só quando o lado não assenta de fato.
- [x] 8.44 **Código de saída:** 0 passa, 1 não passa, 2 erro de uso ou de configuração. Hoje os três erros testados saem com 1. "Sem peças perto" grava o JSON com esse motivo; hoje não grava nada.
- [x] 8.45 **Argumentos:** aceitar `--z=-2,2`, e `--help` em cada comando.

**Pronto quando (A):** os sete testes passam, `mixer casos` foi comparado e mostrado, as peças do projeto de geometria dão o mesmo que o validador de lá sem as compensações de `motor_mixer.py`, e o pacote novo está montado com notas e soma. Publicar só com o ok do André.

**Situação em 29/12/2026:** pronta e publicada na `v0.8.0`. Contra o validador da geometria, 178 de 187 encaixes dão o mesmo veredito; os 9 que restam ficam no limite exato da faixa. As 125 zonas livres não foram comparadas.

### Arrumação do código, entre as duas partes

Pedido do André. Só muda de lugar e divide: nada muda no que o motor faz. Começa depois que a parte 1 passar na conferência, e vai num commit só dela.

- [x] 8.35 Testes em pastas, iguais às do código: `testes/motor/area/`, `testes/motor/operacoes/`, `testes/motor/medir/` e as outras. Hoje são 81 arquivos soltos em `testes/motor`. O que todos usam (boneco, amostras, oficina) vai para `testes/motor/apoio/`, e os scripts do `./dev`, para `testes/scripts/`.
- [x] 8.36 O mesmo na `cli`, no código e nos testes, com os comandos separados por assunto.
- [x] 8.37 No motor, dividir arquivo que trata de mais de um assunto (olhar primeiro os com mais de 800 linhas) e a pasta `operacoes`, a maior. Só onde ajudar a achar; tamanho sozinho não é motivo. Os nomes públicos do `lib.rs` não mudam.
- [x] 8.38 Acertar o que aponta para os lugares antigos: `./dev rapido NOME`, a lista de testes que rodam sozinhos, `testes/mapa.py`, cobertura, `MAPA.md`, `README.md` e `CLAUDE.md` (que também não cita `montagem`, `configuracao` e `fatiador`).

**Pronto quando:** a quantidade de testes e de verificações é a mesma de antes, nenhum teste foi afrouxado, o `./dev teste` inteiro passa com a mesma cobertura, o Git mostra os arquivos como movidos, para não perder o histórico, e a saída do `mixer` é igual à de antes nos dois modelos.

### Parte 2: escrita curta e arquivo da figura

**Escrita curta, como no SQL**

Uma linha diz onde e o quê: `em "braço direito": decimar 50%`. Serve para gente, para o Claude e para a tela. Por baixo é o mesmo plano em JSON: um vira o outro sem perda. Não é linguagem de programação: sem laço nem condição. Quem precisar disso usa um script que gera o plano.

**Voltar e refazer, aqui, usam as versões de hoje.** A etapa 19 traz o controle de versão como no Git e revê essas linhas (19.15 a 19.17). Por isso, a linha chama as funções de versão num lugar só, sem guardar regra própria de como voltar.

- [x] 8.69 **Primeiro de todos.** Área em palavras numa figura que teve peças removidas responde "a superfície mudou demais desde que ganhou nome" (visto na arrumação das pastas, 29/12/2026). Reproduzir, virar teste que falha e corrigir: a linguagem depende disso.
- [x] 8.70 Teste próprio para o conserto de furo comum, hoje pouco testado (o trecho sozinho ficava com 87% das linhas).
- [x] 8.19 Mexer: `em ÁREA onde CONDIÇÃO: VERBO valores`, como `em partes onde parede < 0.8: engrossar ate=1.2`. Aceita vários verbos em ordem, e ou passa tudo ou nada muda.
- [x] 8.20 Perguntar: `mostrar nome, parede de partes onde parede < 1.2 até 5`. Responde só as colunas e linhas pedidas e nunca cria versão. Candidata para a resposta: tabela no formato TOON, com os nomes das colunas escritos uma vez só. Na lista de partes das duas figuras deu 30% menos tokens (conta aproximada) que o texto de hoje e 55% menos que o JSON enxuto. Só para o motor responder: para escrever pedido, continua JSON ou linha curta. Decide na 8.25.
- [x] 8.21 Travas: a área é obrigatória, e mexer na figura inteira só escrevendo `em tudo`. Área vazia é recusada; se a condição pegar mais do que o esperado, mostra o recibo e pergunta.
- [x] 8.22 Arquivo da figura, com quatro blocos. O motor compara, mostra o que falta e faz só isso; rodar de novo não muda nada. Regras obrigatórias em conflito viram pergunta (8.26). Escultura e sequência em que a ordem importa continuam como plano.
  - `medidas`: valores com nome, origem e confirmação (3.11).
  - `regras`: como a figura precisa ficar, como `parede >= 1.2 em tudo`, `furos = 0` e `não mexer em "rosto"`.
  - `limites`: até onde o motor pode ir sozinho: quanto mover em mm, quanto volume e triângulo pode mudar, em que áreas, quantas tentativas e quanto tempo, o que pode ser aceito e o que precisa do seu sim. Bateu no limite, para, guarda o melhor até ali e diz o que faltou.
  - `entrega`: arquivos, impressora, bico, camada, tamanho e peças, e as conferências que precisam passar antes de exportar.
- [x] 8.23 Completar e corrigir: dada meia linha, dizer o que pode vir depois. Serve à tela e à mensagem de erro.
- [x] 8.24 Área já conferida ganha código curto (`A3`) naquela versão, para não ser descrita de novo. Se a versão mudou o lugar, o código não vale mais, e o motor avisa.
- [x] 8.25 Medir nas dez tarefas: JSON contra linha curta, contando erros, pedidos e tokens. A linha vira o padrão do Claude só se ganhar. Ponto de partida, nos 473 planos salvos: a mesma coisa em linha tem só 11% menos letras que o JSON sem espaços; tirar os espaços do JSON já dá 36%. O ganho grande tem de vir de menos pedidos, resposta menor e menos imagem.
  - **Feito:** a linha ganhou, com a mesma figura, nenhum erro nos dois e 49% menos letras no pedido. Virou o padrão. Letras, e não tokens, que nada aqui conta. Números em `PONTO_DE_PARTIDA.md`.
- [x] 8.26 Regra obrigatória ou desejável: `parede >= 0.8 obrigatória, >= 1.2 desejável`. A obrigatória impede; a desejável o motor tenta e, se não der, diz onde e quanto faltou. Só vira pergunta o conflito entre duas obrigatórias.
- [x] 8.27 Regra entre duas partes: `folga entre "cabelo" e "óculos" >= 0.5`, e também encostar, alinhar e ser simétrico. Usa a zona livre (7.5) e a conferência de encaixe (7.4).
- [x] 8.28 O que se espera da área, na própria linha: `em "mão direita" (1 pedaço, até 40 mm): ...`. Se vier diferente, para antes de mexer. É o `espera` que o plano em JSON já tem.
- [x] 8.29 Busca com nome: `chamar "pontas finas" = partes onde parede < 0.8`. Guarda a pergunta, não a lista: refaz a conta em cada versão. Nome igual ao de uma parte é recusado, e busca que depende dela mesma também.
- [x] 8.30 Plano B na mesma linha: `engrossar ate=1.2 senão ate=1.0 senão perguntar`. Vale o primeiro que passar na conferência, e a resposta diz qual foi e por que os outros não.
- [x] 8.31 Modelo da casa: `usa padrao_bico_04`, guardado na pasta de configuração (7.26). A figura escreve só o que muda. O motor mostra o arquivo completo quando pedido, e a versão guarda o que valia na hora, para o modelo mudar depois sem alterar entrega antiga.
- [x] 8.32 Testar pela linha de comando, sem interface gráfica. `./dev mixer linha NOME 'em "capa": engrossar ate=1.2'` roda uma linha só; `./dev mixer linha NOME`, sem o pedido, abre um terminal que fica esperando a próxima, com o modelo já na memória. Nele, a tecla Tab completa (8.23), a seta para cima repete, pergunta do motor se responde com o número da opção, `simular` na frente não muda nada e `desfazer` volta. Mostra também o mesmo pedido em JSON quando pedido.
- [x] 8.33 Treino sem risco: `./dev mixer linha --treino` abre uma cópia descartável de uma figura de `casos` ou o boneco dos testes. No fim, grava num arquivo o que foi digitado, a resposta e o que não foi entendido, para corrigir a escrita com o uso de verdade.

- [x] 8.55 Tudo o que a parte 1 fez cabe na linha (pedido do André de 29/12/2026), sem precisar de outro comando nem de JSON:
  - os oito pedidos da 8.2, com os mesmos campos, e os que vierem de plug-in: `em "cabeça": separar nome=Figura.cabeca folga=0.2`;
  - a lista de problemas e o conserto pelo código: `mostrar problemas até 5`, `consertar P1 P3`, `consertar seguros`;
  - simular, e a recusa com as opções, que se escolhem pelo número;
  - a ação com a imagem de antes e depois na mesma linha: `em "capa": engrossar ate=1.6 com imagem`. Hoje são dois comandos: `pedir` e depois `comparar NOME --imagem ARQ.png`. O `ensaiar --imagem` faz num só, mas não grava versão. Sem `com imagem`, a resposta continua só em números.

- [x] 8.56 Avaliar o que mais a linha pode ter (pedido do André de 29/12/2026), antes de fechar a escrita:
  - olhar cada comando do `mixer`, os planos salvos em `trabalhos/` e o que o projeto de geometria faz por script, e ver o que ainda obriga a sair da linha;
  - para começar: conferir encaixe e montagem, travar área e zona livre, exportar, desfazer e trocar de versão, comparar versões, ver uma área em imagem, e ensaiar várias medidas para escolher uma;
  - para cada ideia: um exemplo escrito, quantos pedidos poupa, o que custa fazer e o risco;
  - levar a lista ao André com a recomendação. Só entra o que ele escolher; continuam de fora laço, função e regra de gosto.

- [x] 8.57 Operadores na condição e contas prontas (pedido do André de 29/12/2026):
  - ligar condições com `e`, `ou`, `não` e parênteses: `em partes onde (parede < 0.8 ou furos > 0) e não em "rosto": consertar`. Ordem fixa: `não`, depois `e`, depois `ou`;
  - comparar com `<`, `<=`, `>`, `>=`, `=`, `!=`, `entre 0.8 e 1.2` e `é um de "mão", "pé"`. Unidade errada para a medida é recusada;
  - juntar os números da resposta: `contar`, `somar`, `menor`, `maior` e `média`, e também `por peça` e `em ordem de parede`: `mostrar contar, menor parede de partes por peça onde parede < 1.2`;
  - conta simples num valor, `+ - * /`: `engrossar ate=parede_min + 0.4`. O plano guarda o número pronto e a conta que o deu;
  - cuidado: na área, `e` já quer dizer juntar (`camisa e calça` são as duas), com `+`, `-`, `&` e parênteses. Na condição, `e` restringe. Os dois sentidos não se misturam na mesma parte da linha: o recibo diz em palavras o que foi entendido, e a frase que ficar com dois sentidos vira pergunta;
  - são contas prontas do motor. Função escrita por quem usa, laço e variável que muda continuam de fora.
  - como ficou: `parede_min`, uma medida com nome, vem do arquivo da figura (8.22). Até lá a conta usa número ou a medida de outra área (8.58).

- [x] 8.58 Juntar e cruzar partes, e levar a medida de uma para a outra (pedido do André de 29/12/2026):
  - `unir`, `cruzar` e `tirar` servem para área e para o resultado de uma busca: `(partes onde parede < 0.8) unir (partes onde furos > 0)`. É o que `+`, `&` e `-` já fazem nas áreas. A mesma parte não aparece duas vezes;
  - cruzar duas listas por uma relação, como o `join`: `mostrar a.nome, b.nome, folga de partes a com partes b onde a encosta em b`. As relações são prontas: encosta, perto até X mm, par da direita e da esquerda, mesma peça. Par sem o outro lado aparece como "sem par", e não some;
  - medir num lugar e aplicar no outro: `em "braço esquerdo": engrossar ate=parede de "braço direito"`. Vale também para altura, largura, diâmetro e posição. Quem escreve diz se é a menor, a média ou a típica; sem dizer, o motor usa a típica e avisa;
  - antes de mexer, o recibo mostra a medida lida, onde foi lida e o que vai mudar: `braço direito: 3,2 mm (típica); braço esquerdo: 2,6 → 3,2`. O plano guarda o número e de onde veio;
  - se o destino já passa da medida, `engrossar` não afina: o motor diz isso e pergunta. Área que falta, medida que não existe ali e regra que depende dela mesma são recusadas. Os limites da operação continuam valendo.

- [x] 8.59 Igualar e aumentar uma parte (pedido do André de 29/12/2026):
  - `em "olho direito": igual a "olho esquerdo"`. Por baixo é o `espelhar_regiao`, que já existe e aceita espelho inclinado, mas hoje só pelo plano em JSON e com o plano do espelho escrito à mão. Falta achar o plano sozinho: o meio entre as duas partes, seguindo a cabeça quando ela está virada. Sem plano confiável, pergunta;
  - ele copia só a forma. Dizer se a cor e a textura também vão (`com cor`), e avisar quando não foram;
  - `em "mão direita": aumentar 10%` e `aumentar 0.5mm`, com o `escalar` e o `inflar` que já existem, a partir do ponto em que a parte se prende no resto, com a borda presa e a passagem suave;
  - virar também pedido da 8.2, com os mesmos limites em mm: `./dev mixer pedir NOME igualar "olho direito" de="olho esquerdo"` (`com=` já é o plug-in);
  - provar nos olhos e nas mãos da eudes47 e da sololeving, com imagem de antes e depois. Ainda não foi testado nos olhos, onde óculos e cabelo podem atrapalhar.
  - **Feito:** olhos da sololeving; orelha, braço e sobrancelha da eudes47, que tem os olhos atrás dos óculos e as mãos no bolso. A mão da sololeving é recusada por parede fina e pede `aceitando parede`.

- [x] 8.60 Aumentar a área escolhida, quando falta um trecho (pedido do André de 29/12/2026). Já existe e vale na linha: `em "capa, crescer 3 mm": ...`, `crescer 3 mm até a costura` e `encolher 1 mm`. Falta:
  - o recibo dizer o que ficou logo ao lado e parece da mesma parte: `ficou de fora: 12 mm² na barra, com a mesma cor. Incluir?`, com a opção pronta para escolher pelo número;
  - guardar a área corrigida no nome, para não faltar de novo na próxima versão;
  - não confundir com aumentar a forma (8.59): `crescer` dentro das aspas muda o que está escolhido; `aumentar` depois dos dois-pontos muda a figura.
- [x] 8.61 Fazer mesmo com a recusa, em versão nova (pedido do André de 29/12/2026): `em "capa": engrossar ate=1.2 aceitando parede "é só enfeite"`.
  - quem pede diz qual aviso aceita e por quê. Hoje só o plano em JSON tem isso (`aceitar`), e só para a parede; o `pedir` não tem;
  - sai sempre em versão nova, marcada como forçada, com o motivo no diário e na lista de versões. A versão boa de antes continua lá, e `desfazer` volta. O `exportar` continua travado nela, e só sai com o `--forcar "motivo"` que já existe;
  - nunca dá para forçar: malha aberta ou quebrada, mexer fora da área pedida, área travada (essa tem o `aceitar-zona`) e valor fora do limite do campo;
  - plug-in e pedido automático não forçam: só gente, escrevendo.

- [x] 8.62 Ponto exato na linha, quando for necessário (pedido do André de 29/12/2026): `em ponto 10,5,30: mover z=0.5`.
  - escolher vértice, aresta ou face por coordenada, número ou grupo guardado no `selecionar`, e usar as operações que já existem: `puxar`, `extrudar`, `chanfrar`, `ligar_vertices`, `dissolver` e as outras;
  - pôr um vértice numa posição escrita, sem arquivo `.npz`: `em vértice 1234: ir para 10,5,30`. Hoje só o `mover_vertices_npz` faz isso;
  - número de vértice só vale na versão em que foi lido: se os triângulos mudaram, recusa e pede a coordenada. Coordenada longe da superfície ou entre dois pontos vira pergunta;
  - a conferência é a mesma: malha, parede e área. Depois da edição, conferir que o mapa de partes e os nomes continuam certos, e avisar qual parte mudou.

- [x] 8.63 Imagem no próprio pedido (pedido do André de 29/12/2026): `./dev mixer pedir NOME separar ... --simular --imagem ARQ.png`, e o mesmo no `consertar` e na linha (`com imagem`, 8.55).
  - antes em cima e depois embaixo, com ou sem `--simular`. Simulando, nenhuma versão é criada. Sem `--imagem`, a resposta continua só em números;
  - quando o pedido separa peças, elas aparecem também afastadas, para ver o corte. É só na imagem: a posição guardada não muda. Com o vão de 0,3 mm da sololeving v156, o corte quase não se vê com as peças no lugar;
  - quando a mudança é pequena, incluir um close da área mexida;
  - se o pedido for recusado, dizer isso e não gravar um "depois" igual ao antes;
  - até lá, quem faz é o `ensaiar NOME PLANO.json --imagem ARQ.png`, que pede o plano em JSON e não mostra riscos nem montagem.

- [x] 8.64 Visão sem sombras (pedido do André de 29/12/2026): `--sem-sombra` no `render`, no `ensaiar`, no `comparar` e na imagem do pedido (8.63), em cinza e com textura. Some a sombra que uma parte joga na outra, mas a forma continua legível. Hoje o mais perto é o `render --modo textura`, só com a sombra fraca, e o `ensaiar` sai sempre em cinza com sombra.
- [x] 8.65 Corte inclinado, que acompanha o pescoço (pedido do André de 29/12/2026): `em "cabeça": separar`, sem escrever caixa.
  - achar sozinho o plano que melhor passa pela emenda da parte, com qualquer inclinação, e mostrar o ângulo e o que fica de cada lado. Também aceitar o plano escrito, por ponto e direção;
  - avisar quando sobra pedaço da parte do outro lado do corte, com a área e o lugar;
  - caso de teste: eudes47, que é inclinada para trás. A caixa reta em Z = 74 é aceita, mas deixa uma aba da parte de trás da cabeça no corpo; pelo nome, `destacar` recusa ("a área se prende no resto em 2 lugares, que não ficam no mesmo plano"). Pronto quando a cabeça sai pelo nome, sem aba, com as duas peças fechadas.

**As 20 ideias escolhidas (8.56, André, 29/12/2026).** O desenho da escrita, com exemplos, fica no `ESCRITA.md`. Os exemplos não são frases fixas: qualquer área, condição, ação e final combinam, também com verbo de plug-in, e os testes montam combinações sozinhos.
- [x] 8.71 Vários passos, em áreas diferentes, numa versão só (campo novo `passos` no JSON).
- [x] 8.72 Ensaiar vários valores: `{a | b | c}`, até 12, só com `simular` e no `cupom`. Com imagem, as opções lado a lado, e `escolher 2`.
- [x] 8.73 `travar "rosto" porque "aprovado"` e zona livre na linha, junto com a espera (8.28).
- [x] 8.74 `conferir encaixe de A com B`, `conferir montagem` e `conferir tudo`.
- [x] 8.75 Aceite que continua valendo: `aceitar P3, P7 porque "..."`. Volta a perguntar se o problema aumentar, mudar de lugar ou for novo.
- [x] 8.76 `passar para=PEÇA`: um pedaço muda de peça.
  - **Feito:** provado com a adaga direita da sololeving. Na eudes47, o relógio é recusado, com razão, porque não encosta na cabeça.
- [x] 8.77 `refazer passos de v02 até v05 sobre v01`. Para no passo que não couber e pergunta.
- [x] 8.78 `consertar problemas onde ...`. Sem `simular` antes, mostra a lista e pergunta.
- [x] 8.79 `ligar a=PEÇA diametro=0.8`: pedaço solto ligado ao corpo. Operação nova, por último.
  - **Feito:** provado na eudes47, com a cabeça separada e presa de novo. Na sololeving só houve pedaço que não servia, e a recusa disse por quê.
- [x] 8.80 `cupom rosca folga={0.15 | 0.20 | 0.25}`, e o que serviu ou não serviu na impressora, por perfil.
  - **Feito:** anota em `mixer/perfis.json`. Ninguém imprimiu o cupom ainda.
- [x] 8.81 Regra de distância no arquivo da figura.
- [x] 8.82 `ver`, `comparar`, `ir para`, `desfazer`, `refazer`, `exportar` e `deitar ... na mesa` na linha.
- [x] 8.83 `porque "motivo"` e `usando perfil=petg`.
- [x] 8.84 `em "queixo": como em v120`: traz só um pedaço de outra versão.
- [x] 8.85 `em clique 350,420 de "frente.png"`.
- [x] 8.86 `onde nasceu P7`.
- [x] 8.87 `exportar stl ate=800000 triângulos`: arquivo mais leve, conferido, sem criar versão.
- [ ] 8.89 **Defeito aberto:** `em "mão direita": passar para=Figura.efeitos_proximos peca=Figura.personagem`, na sololeving, é recusado: o corte pela borda muda 3 pontos em -34.9,-6.9,62.4, a 12,9 mm da peça nova. Com `"mão direita + parte 174"`, o pedaço sem nome colado nela, passa, e a recusa sugere isso. Achar por que o corte chega lá, sem afrouxar a conferência.

Fica para depois, sem refazer nada: perguntar entre versões, como `mostrar parede de "mão" em v03 até v07`, para achar onde um defeito nasceu. Fica de fora: laço, função, variável que muda e regra de gosto. Cada pedido tem um jeito só de ser escrito.

**Medir a facilidade**
- [x] 8.13 Contar pedidos, tokens e erros por tarefa e comparar com o medido em 0.11.
  - **Feito:** no `PONTO_DE_PARTIDA.md`: três correções antigas refeitas e dez tarefas contadas. Os tempos são de outra máquina, e os tokens não foram contados, só as letras.

**Fechar a etapa: testes claros** (pedido do André de 29/12/2026)
- [x] 8.88 Rever os testes, como último passo da etapa 8, depois das partes 4, 5 e 6:
  - quem lê o nome do teste sabe o que ele confere, e o começo de cada arquivo diz de que parte do motor ele cuida;
  - quando falha, a mensagem diz o que era esperado, o que veio e o que fazer: qual arquivo olhar e qual `./dev rapido NOME` repete só ele;
  - teste repetido, ou que não protege nada, vira lista para o André decidir. Nenhum sai sem o ok dele, e a cobertura não cai;
  - um guia curto em `testes/`: o que rodar em cada situação, quanto demora e o que fazer com cada tipo de falha.
  - **Feito:** nenhum teste repetido foi achado, então não há lista para decidir. O guia é o `testes/LEIA.md`.

**Pronto quando (parte 2):** todo plano de teste e todo pedido da parte 1 vai de JSON para linha e volta igual, um pedido sem área é recusado, e o arquivo da figura, rodado duas vezes, não muda nada na segunda. Duas regras obrigatórias em conflito viram pergunta, uma desejável que não deu aparece na resposta com lugar e medida, e uma área diferente da esperada para o pedido antes de mexer. Tudo isso na eudes47 e na sololeving. No fim, você testa: um roteiro de dez pedidos para digitar no terminal, e o que você achar ruim de escrever muda antes de a etapa fechar.

## Etapa 8B: peças por fórmula (G)

A figura continua em triângulos: rosto e cabelo esculpidos não têm fórmula. Já base, pino, encaixe, logo e peça técnica passam a ser guardados como fórmula: formas, medidas com nome e contas. Hoje a medida se perde assim que a forma é criada, e o cilindro sai com 32 lados, o que dá 0,14 mm de erro num de 60 mm, contra uma folga deslizante de 0,20.

**Guardar**
- [x] 8B.1 Dois tipos de peça na cena: malha ou fórmula. A fórmula é uma árvore de formas, posições, uniões, subtrações e intersecções, com conta em `f64`, salva no `.mixer` e em cada versão. Arquivo antigo abre igual.
- [x] 8B.2 Medida com nome e conta simples, como `furo = tubo + 2 * folga(deslizante)`. Usa a origem e a confirmação da 3.11. Recusar conta em círculo, nome que não existe e medida impossível.
- [x] 8B.3 Triângulos só quando precisa, com erro máximo em mm (0,01 de padrão) e lados calculados pelo raio. O erro cai sempre para o lado da folga: o furo nunca sai menor nem o eixo maior que o pedido. Mesma saída com qualquer número de núcleos.

**Formas**
- [x] 8B.4 As prontas da etapa 5, agora por fórmula: caixa, cilindro, cone, esfera, anel, tubo e texto.
- [x] 8B.5 Contorno com linhas, arcos e furos: esticar, com ou sem inclinação, girar em torno de um eixo e ligar dois contornos.
- [x] 8B.6 Rosca interna e externa: diâmetro, passo, comprimento, mão e folga. Tabela das roscas comuns, com a norma de onde veio cada valor.
- [x] 8B.7 Canto arredondado e chanfro como medida da forma: caixa, cilindro, furo e contorno. Aresta qualquer, depois de unir, fica para o plug-in.

**Mudar e usar**
- [x] 8B.8 Trocar uma medida refaz a peça numa versão nova e diz o que mudou em mm. Dá para simular antes.
- [x] 8B.9 Folga por tipo de encaixe tirada do perfil (7.3). A contraparte e a zona livre (7.4 e 7.5) também podem ser fórmula.
- [x] 8B.10 Juntar com a figura: base, pino, furo e logo. Só o encontro vira triângulo, e a fórmula fica guardada para refazer com outra medida.
- [x] 8B.11 Esculpir ou alisar uma peça por fórmula a transforma em malha, menos a parte exata da peça mista (8B.15). O motor avisa e pergunta antes; a fórmula continua na versão anterior.
- [x] 8B.15 Peça mista: o encaixe continua em fórmula e só a casca de fora é esculpida (pedido do André de 29/12/2026).
  - quem pede diz o que fica exato (furo, pino, rosca, face de apoio) e o que pode ser esculpido. Sem dizer, o motor propõe a partir dos encaixes e da zona livre da peça, e pergunta;
  - a parte exata fica travada, com uma margem em mm em volta, que vem da configuração. Escultura que entra nela é recusada, com o lugar;
  - a peça final junta as duas: a parte exata entra por último, por cima da casca, para a medida nunca sair do que a fórmula diz. A parede entre a escultura e o encaixe é conferida;
  - trocar a medida do encaixe refaz só a parte exata e mantém a escultura. Se a parede ficar fina ou a emenda não fechar, recusa e mostra onde;
  - se a mudança for na própria casca, como o diâmetro da base, o motor avisa que a escultura precisa ser refeita e não a estica sozinho.
- [x] 8B.16 Contorno por fórmula em cima da figura (pedido do André de 30/12/2026), como o do olho:
  - o contorno da 8B.5, feito de linhas e arcos com medida com nome, deitado sobre a pele curva: a linha acompanha a superfície, e a profundidade é a mesma em toda a volta;
  - três resultados: sulco, relevo ou só pintura, com largura e profundidade em mm. Limites e parede conferidos como nas outras operações;
  - preso a uma área com nome, com posição e giro, como `em "olho direito"`. O outro lado usa as mesmas medidas, espelhado. Área que não cabe no contorno ou que dobra demais é recusada, com o lugar;
  - trocar uma medida refaz a partir da figura sem o contorno, sem acumular marca. Se a figura mudou por baixo depois, o motor aplica de novo na forma atual ou recusa e diz por quê;
  - fica por fórmula só a linha: o volume da pálpebra e do globo é escultura (etapa 9).
- [x] 8B.12 Pelos comandos simples da etapa 8, com um pedido para criar e um para mudar a medida. Tudo aparece no `ref`, no `decidir` e no mapa.

**Fora do motor**
- [x] 8B.13 Porta para plug-in: entregar a fórmula e as medidas em JSON, e aceitar fórmula de volta, não só malha. Aqui fica só um plug-in de exemplo para teste; o de verdade é o `mixer-cad-plugin` (etapa 17).
- [x] 8B.14 Segundo prompt para o projeto de geometria, como o da 7.23: peça nova pode nascer no motor; as antigas continuam no `build123d`.

**Ficou em aberto:**
- [x] 8B.17 Seguir a parte de fórmula do `PROMPT_GEOMETRIA_0.8.1.md` numa cópia do projeto de geometria: só dá depois de publicar uma versão com a 8B.
- [x] 8B.18 Aresta fina que já existia e só mudou de lugar não devia recusar a troca de medida (cupom M10, `altura` de 10 para 12). Hoje dá para aceitar com o motivo.

**Pronto quando:** três peças já entregues do projeto de geometria (uma com rosca, uma com contorno esticado e uma com texto), refeitas por fórmula, ficam a até 0,02 mm do STL de lá; trocar uma medida é um pedido só, e a peça nova passa na conferência; os pinos da sololeving v215, por fórmula, dão a mesma folga de hoje; a eudes47 ganha uma base por fórmula e troca de diâmetro sem mudar a figura; uma base com pinos, alisada só na lateral, mantém furos e pinos a até 0,01 mm da fórmula, antes e depois de trocar a folga; o contorno do olho direito da sololeving e o de uma sobrancelha da eudes47 (os olhos dela ficam atrás dos óculos) saem por fórmula com a profundidade a até 0,02 mm do pedido em toda a volta, e trocar a largura não deixa marca da anterior; e os arquivos antigos abrem iguais.

## Etapa 8C: testes mais rápidos, de novo (M)

Pedido do André. A primeira rodada, antes da etapa 7, baixou o `./dev teste` de 39 para 22 min e 33 s; a meta de 15 não foi atingida. A etapa 7 somou testes e o fatiador, e ele voltou a 27 min e 20 s. As etapas 8 e 8B somam mais, e a 9, a 10 e a 11 trazem conta pesada: vale rever antes delas.

Ponto de partida, na medida de 22 min e 33 s:

| Parte | Tempo |
|---|---|
| Unitários com cobertura | 543 s, dos quais 346 só compilando |
| Sólidos reais | 495 s |
| Edição real | 160 s |
| Medidas, casos e fio reais | 71 s |
| Áreas reais | 69 s |
| Todo o resto | menos de 25 s |

**Medir**
- [x] 8C.1 Refazer a tabela com a máquina parada: compilar e rodar separados, memória de pico, os vinte testes mais lentos e quanto cada arquivo novo somou desde a etapa 7. Fazer uma vez com o cache quente e uma com ele frio.
- [x] 8C.2 Dizer, de cada teste com mais de 10 s, o que ele prova que nenhum outro prova. Repetido vira candidato a juntar; único fica.

Medido em 30/12/2026, em segundos. "Quente" é com o cache já feito; "frio", com pasta de cache nova. As partes do fim da 8B foram medidas pela sessão daquela etapa.

| Parte | Fim da 8B, quente | Antes, frio | Depois, quente |
|---|---|---|---|
| Unitários com cobertura | 805 | 1691 (872 compilando) | 425 a 498 |
| Compilar as provas reais | sem medida | 807 | 0 a 39 (eram 416 com o motor mudado) |
| Áreas reais | 49 | 76 | 83 a 89 |
| Medidas, casos e fio | 260 | 428 | 449 a 623 |
| Edição real | 149 | 197 | 222 a 268 |
| Sólidos reais | 318 | 408 | 492 a 649 |
| Entregas para o fatiador | 102 | 441 | 119 a 130 |
| Fatiar os reais | 188 | sem medida | 2 a 3 (230 na primeira vez) |
| Tudo | 46 min | sem medida | 36 min 41 s e 37 min 56 s |
| Memória de pico dos programas | sem medida | 3,4 GB | 2,5 GB |

A soma dos unitários, teste a teste, caiu de 2137 para 982 s, e a cobertura segue em 96,85%. Os testes novos desde a etapa 7 somavam 968 s, os maiores em `pedido::completar` (186), `ordens` (126) e `de_pecas` (84). As provas reais não ficaram mais rápidas nesta tabela: no fim da medição a máquina estava uns 40% mais lenta, e o mesmo teste, no executável antigo e no novo, foi de 59 para 81 a 85 s. A lista de todos os testes está em `trabalhos/etapa8c/`.

**O que impede os 15 min:** só as provas de medidas, edição e sólidos, uma de cada vez e com a máquina boa, somam 1111 s, ou 18 min e meio. Duas ao mesmo tempo passam de 3 GB; o tempo das duas não foi medido lado a lado (12B.1). Baixar disso pede recorte (8C.6) ou operação mais rápida no motor.

**Unitários**
- [x] 8C.3 Compilar menos: não compilar tudo de novo para a cobertura quando só um arquivo mudou, e medir se separar o motor em bibliotecas menores compensa. Medido: as 12 pastas do motor se usam em círculo, e separar não compensa; o ganho veio dos perfis de compilação.
- [ ] 8C.4 Unitário com mais de 2 s: forma menor, com a tolerância encolhendo junto, ou conta feita uma vez para vários. `vao::a_fresta_fecha_ou_abre` leva 78 s na cobertura. Em parte: os com mais de 10 s caíram de 25 para 14, e ainda há 112 com mais de 2 s; este leva 53 s. O resto foi para a 12B.
- [ ] 8C.5 `./dev rapido`: meta de até 30 s para um assunto, contando a compilação. Em parte: função de um assunto só, 25 a 38 s (eram 434); função que o motor todo usa, 52 s (eram 383). Compilar leva 13 s, e o resto é a conferência de avisos, que divide os núcleos com os testes. O resto foi para a 12B.

**Gerais, com os modelos reais**
- [ ] 8C.6 Recorte no lugar da figura inteira onde o resto dela não muda a resposta. Fica pelo menos uma prova com cada figura inteira por assunto. Não feito: cada prova grande que sobrou confere algo da figura inteira, e trocar pede o ok do André. O resto foi para a 12B.
- [x] 8C.7 Rodar só o que a mudança pode afetar, e dizer o que ficou de fora. O `./dev teste` inteiro continua existindo e continua obrigatório para fechar etapa. É o `./dev teste mudou`.
- [x] 8C.8 Fatiador: guardar o resultado de arquivo que não mudou, pela soma dele, pelo fatiador e pela configuração.
- [x] 8C.9 Operação lenta é defeito do motor, não do teste: anotar cada uma, como o `cortar_plano` em contorno grande, e acertar as que também atrasam quem usa. `desencostar`: 21,8 para 8,5 s na eudes47 e 29,6 para 12,3 na sololeving; `fechar_sdf` na sololeving: 14,5 para 9,8. Saída idêntica nas duas, com 1 e 3 núcleos.

**Pronto quando:** o `./dev teste` inteiro leva até 15 min nesta máquina, ou está escrito o que impede, com número; `./dev rapido NOME` leva até 30 s; nenhum teste ou verificação sumiu; defeitos postos de propósito, um por assunto, continuam sendo pegos; a cobertura não caiu; e a memória de pico não passa de 3 GB.

**Fechada em parte (André, 30/12/2026):** os 15 min e os 30 s em todo caso não saíram. O que falta foi para a etapa 12B, e nada mais espera por isso.

## Etapa 8D: conferência mais dinâmica, pedida pelo projeto de geometria (B)

Mesmo pedido, nesta ordem. Mudou de lugar a pedido do André (29/12/2026): faz-se depois da linguagem declarativa e antes da etapa 9. Só acrescenta: comando e campo de JSON de hoje não mudam. Se algum precisar mudar, avisar o André antes.

- [x] 8.46 `mixer conferir-projeto ARQ.json --json SAIDA.json`: peças (STL, material, orientação em graus ou lado da mesa), contrapartes, zonas livres e encaixes (peça, contraparte, tipo, eixo, passo e, opcionais, faixa, alcance e força). Uma saída e um veredito. Cada malha carregada uma vez, contas em paralelo, com limite de memória.
- [x] 8.47 Regra por encaixe, sem `--ajustar` com JSON na linha de comando: faixa, alcance e se "frouxo" impede ou avisa (em `livre` e `apoio`, avisa).
- [x] 8.48 Motivo com código estável, valor, limite, lugar e texto. Vale também para `impede` e `avisos`, e é o mesmo formato da lista de problemas (8.7).
- [x] 8.49 Rosca completa: com eixo e passo, achar a fase do macho ao longo de um passo (centro da maior faixa sem interferência), medir nela e devolver a fase e os fios engajados. Conferir com a M52: fase 0,075 e 4 fios.
- [x] 8.50 `montagem` com giro: rosca (gira e avança pelo passo) e baioneta (entra reto e gira).
- [x] 8.51 Massa maciça e massa impressa em campos separados. `massa_g` fica como está, e a resposta diz que ela já desconta o preenchimento.
- [x] 8.52 Camada por peça: com rosca, usar a camada de rosca do perfil na análise e no arquivo de cuidados.
- [x] 8.53 `analisar` e `exportar` direto de um STL, com `--perfil`, `--lado` e `--saida`, sem criar trabalho.
- [x] 8.54 `mixer vitrine`, no lugar do Blender: peça de cima, de baixo e meio-corte montado com a contraparte. No corte, cada peça mantém a sua cor. Aceitar vários STL com cor e nome, sem GLB, e poder desligar o rótulo "DIREÇÃO LIVRE". Pela decisão 16: no motor, só o que qualquer um usa (corte com a cor de cada peça, vários STL, sem rótulo); o comando é um atalho fino, sem estilo próprio.

**Pronto quando (B):** as 27 versões do projeto de geometria são conferidas com `conferir-projeto` e dão o mesmo veredito do validador de lá, ou a diferença está explicada; uma rosca e uma baioneta montam girando, e uma que não encaixa é recusada; as imagens saem sem o Blender; e há versão nova, com notas, pacote linux-x86_64 e soma.

### Ajustes pedidos depois da 0.8.0 (André, 29/12/2026)
A 0.8.0 passou na conferência do projeto de geometria: 33 versões, 67 peças, 120 encaixes e 203 zonas livres, sem nenhum veredito mudado. Faltam três ajustes. Reproduzir cada caso antes de mudar e transformá-lo em teste que falha; se algum não se reproduzir, parar e mostrar ao André.

- [x] 8.66 **Defeito: com contato muito pequeno, `analisar` mede o apoio em outra face.** Peça: pé cilíndrico de 5 mm de altura, unido a um cilindro de raio 8 e altura 10 em cima (z de 4,9 a 14,9); lado guardado com `{"op":"mesa","lado":[0,0,-1]}`, perfil PETG. Pé de 2 mm²: apoio de 200,98 mm² (o disco de cima) e impede com "ponta de 26.6 mm² abaixo do apoio". Pé de 5 mm²: 200,98 e "ponta de 43.8 mm²". Pé de 8 mm²: 8,0 e só o aviso de brim, que é o certo. A 0.7.0 já fazia isso. Esperado: o apoio é sempre o plano mais baixo do lado guardado, com a área real e o aviso de brim, que não pode sumir justamente quando o contato é menor.
- [x] 8.67 **Lado que não assenta sai como resultado, não como erro.** Esfera de raio 10 (`icosphere`, 3 subdivisões): `corrigir --op mesa` recusa com "só 3.7 mm² planos encostam na mesa guardada" e, sem versão gravada, o resto da análise não roda. Esperado: um jeito de analisar a peça nessa orientação e receber parede, balanço e massa, com `mesa_errada` em `impede`. A recusa do `corrigir` pode continuar sendo o padrão.
- [x] 8.68 **Mensagem no limite da faixa.** Hoje sai "folga menor -0.00 mm, mínimo 0" e "folga menor 0.07 mm, mínimo 0.08" (o valor é 0,075). Esperado: casas suficientes para mostrar a diferença, até 4. O veredito não muda: abaixo do mínimo continua recusado.
- [x] 8.90 **Prompt único para o projeto de geometria (pedido do André de 30/12/2026):** o de atualização para a versão nova traz também as peças por fórmula, no lugar de dois prompts.
  - parte 1, atualizar: baixar, conferir a soma, trocar a conferência peça a peça pelo `conferir-projeto`, os três ajustes e as diferenças de resultado que já se conhecem;
  - parte 2, fórmula: quando a peça nova nasce no motor e quando fica no `build123d`, como se escreve e como se troca medida, com `folga(TIPO)` e a origem da medida; peça mista e contorno. As já entregues não são refeitas;
  - parte 3, prova: uma peça já entregue refeita por fórmula numa cópia temporária, a até 0,02 mm do STL, com uma medida trocada. Só depois o André diz em que peça usar;
  - todo comando do prompt é rodado antes com o pacote da versão nova. O `PROMPT_GEOMETRIA_FORMULA.md` entra neste e sai como arquivo à parte.

**Pronto quando (ajustes):** um teste por item, com os números acima; `mixer casos` antes e depois, com o que mudou; nenhum comando nem campo de JSON quebrado (só acrescentar; se precisar mudar, avisar o André antes); versão nova com notas, pacote linux-x86_64 e soma sha256. Ele pediu 0.8.1; se outra versão já tiver saído até lá, usar o número seguinte e dizer a ele.

## Etapa 9: escultura (G)

**Motor**
- [x] 9.1 Pincel: raio, força, pressão da caneta, espaçamento, somar ou tirar, acumular e só faces da frente. Atualizar só a parte tocada. Decidido:
  - um traço é uma passada e nunca passa da altura pedida; para somar, manda-se outro traço. Só ponto e aerógrafo somam no mesmo lugar, até 10 mm por traço;
  - o traço que encosta em área travada para na borda dela, com queda, e a resposta diz quantos pontos ficaram presos e em qual trava (escolha do André, 31/12/2026). Traço todo dentro da trava é recusado. As outras operações continuam recusando.
- [x] 9.2 Queda: suave, esfera, raiz, aguda, linear, constante e curva própria, em esfera ou projetada na vista.
- [x] 9.3 Traço: contínuo, ponto, aerógrafo, ancorado, linha e curva, com estabilizador, tremor e tracejado.
- [ ] 9.4 Imagem no pincel, para carimbar poro, tecido e costura.
- [x] 9.5 Simetria em X, Y e Z e radial.
- [x] 9.6 Guardar cada traço, para desfazer, repetir e aplicar em outra versão. Salvar pincéis próprios.

- [ ] 9.30 **Traço ao vivo, antes dos outros pincéis (pedido do André de 31/12/2026).** A tela (etapa 13) precisa do relevo enquanto a mão se move; hoje o motor só aceita o traço inteiro.
  - começar o traço, mandar pontos aos poucos, terminar ou cancelar. Cancelar devolve a figura idêntica; terminar vale um só desfazer;
  - no fim, o resultado é idêntico, bit a bit, ao do mesmo traço mandado inteiro, com qualquer divisão em pedaços. Estabilizador, curva e tremor também: se um deles precisar dos pontos seguintes, o trecho ainda solto pode mudar, e a resposta diz qual é;
  - cada pedaço, o fim, o cancelar, o desfazer e o refazer dizem quais pontos mudaram, para a tela receber só eles (13.2);
  - trava, zona, simetria, altura máxima e recusa valem em cada pedaço. A conferência inteira e a gravação ficam para depois de soltar, sem travar o próximo traço; se reprovar, volta e avisa;
  - sem interface gráfica: prova por teste, com traços gravados. Medir o tempo por pedaço (mediana e pior) na eudes47 e na sololeving, com raio 5 e 10 mm, com e sem simetria. Meta: até 16 ms por pedaço, 60 por segundo; se não couber, o número e o motivo;
  - todo pincel das próximas partes nasce funcionando dos dois jeitos.

**Pincéis da primeira versão**
- [ ] 9.7 Volume: Draw, Draw Sharp, Clay, Clay Strips, Layer, Inflate, Blob e Crease.
- [ ] 9.8 Superfície: Smooth, Plane (achatar, encher, raspar e aparar) e Pinch.
- [ ] 9.9 Mover: Grab, Elastic Deform e Snake Hook.
- [ ] 9.10 Voltar à forma original com pincel.
- [ ] 9.21 Variações do mesmo motor de pincel, trazidas da etapa 15: Clay Thumb, Scrape Multiplane, Thumb, Nudge, Rotate, Relax Slide e Density.
- [ ] 9.22 Pincéis prontos com nome, que são só ajustes salvos dos tipos acima, como o Blender faz: aparar em plano travado, polir superfície dura, vinco fino, puxar de leve e puxar só a silhueta.

**Ideias de add-ons, feitas do zero** (só a ideia: add-on do Blender costuma ser GPL)
- [ ] 9.23 Padrão que se repete ao longo do traço: costura, corda, corrente, zíper, rachadura e cicatriz, com começo e fim suaves.
- [ ] 9.24 Peça pronta ao longo de um traço ou num ponto: rebite, botão, fivela e espinho, da biblioteca da 5.15. Sai como peça solta, para unir depois.
- [ ] 9.25 Mecha de cabelo por linha: largura, altura, ponta e torção.
- [ ] 9.26 Dano: lasca, corte e desgaste na quina, com semente fixa para sair sempre igual.
- [ ] 9.27 Biblioteca de imagens de pincel, com a licença anotada em cada uma. Só entra o que permite uso comercial.
- [ ] 9.28 Pincel de fora de dois jeitos. Por arquivo (curva de queda, imagem, espaçamento e combinação dos tipos prontos), roda dentro do motor e na mesma velocidade. Por programa, recebe o traço inteiro e devolve o resultado: serve para efeito especial, não para os 50 ms.

**Proteger e agir em área**
- [ ] 9.11 Máscara: pintar, caixa, laço, crescer, borrar, contraste, inverter, por cavidade e por cor. Ligada à trava da etapa 3.
- [ ] 9.12 Conjuntos de faces: criar, pintar, crescer, esconder e isolar.
- [ ] 9.13 Expandir seleção pela superfície a partir de um ponto e proteção automática por borda, cavidade ou conjunto.
- [ ] 9.14 Gestos: esconder e aparar por caixa, laço ou linha. Extrair peça a partir da máscara.
- [ ] 9.15 Filtro na área toda: alisar, inflar, relaxar, afiar, realçar detalhe e arredondar.
- [ ] 9.16 Detalhe: aumentar ou reduzir a malha só onde o pincel passa, sem perder UV, e refazer por volume.

**Escultura por comando**
- [ ] 9.17 `pincel`, `esculpir`, `gravar`, `suavizar_cavidades`.
  - **`esculpir` é da escultura (André, 31/12/2026).** O pedido de hoje com esse nome (8B, `por_formula.rs`) é o passo de antes: peça por fórmula não se esculpe, precisa virar triângulo primeiro (8B.11). Ele faz isso de dois jeitos: `exato=pinos,furos` vira malha só na casca e guarda os encaixes; `exato=nada` larga a fórmula inteira, que continua na versão anterior.
  - Esse passo passa a se chamar `liberar_casca`, com os mesmos campos. As operações guardadas, `esculpir_casca` e `virar_malha`, não mudam de nome.
  - `esculpir` numa peça que ainda é fórmula não esculpe nem converte calado: para e pergunta o que continua exato, com as duas saídas prontas. Em peça já liberada, esculpe só a casca (9.29). Em figura, esculpe direto.
  - A 0.8.1 já saiu com o nome antigo: `esculpir peca=X exato=...` continua funcionando e avisa o nome novo. Teste para cada caso acima; atualizar manual, notas e o prompt do projeto de geometria.
- [ ] 9.18 Roupa: `dobra_linhas`, `realcar_dobras`, `detalhes_roupa`.
- [ ] 9.19 Copiar forma: comando `copiar-forma` e `aplicar_delta_vista`.
- [ ] 9.20 Só se um plano antigo pedir: `aplainar_protuberancia`, já superada.

- [ ] 9.29 Pincel em peça mista (8B.15): a trava da parte exata vale no traço, e o encaixe sai com a mesma medida de antes.

**Pronto quando:** um traço em malha de 2 milhões de triângulos responde em até 50 ms, cada pincel tem teste próprio, e você aprova o antes e depois da dobra da eudes47 v08.

## Etapa 9B: peça por fórmula mais firme e mais dinâmica (M)

Pedido do André de 31/12/2026, depois de usar a 0.8.1 para nascer peça sob medida num projeto FDM. Um gabarito de aro já entregue saiu por fórmula a 0,019 mm do STL original: a base funciona, e o que segue atrapalhou. Faz-se depois da etapa 9, não dentro dela.

**Regras do pedido:** reproduzir cada item antes de consertar e dizer o que não for defeito. Nada se compensa do lado de quem usa. Cada item tem teste que falha antes e passa depois, e o `mixer ref` atualizado. O veredito de projeto que passa hoje no `conferir-projeto` não muda sem mostrar os números ao André antes.

**Defeitos** (perfil `geo_petg`)
- [x] 9B.1 Passo separado é recusado, e o mesmo desenho num pedido só, com `passos=[...]`, passa. O terceiro passo diz "a figura mudou fora do lugar da fórmula em 1 pontos, como em -3.06,-14.07,0.00", na junção da aba com o anel:
```
construir peca=g forma=cilindro diametro=28.8 altura=3
construir peca=g parte=aba forma=caixa largura=18 fundo=9 altura=2 y=-17.9
construir peca=g parte=furo forma=furo diametro=25.6 altura=3
```
- [x] 9B.2 Rosca como segundo passo é recusada por parede fina; num pedido só, com `passos`, é aceita. A checagem de parede tem de dar o mesmo resultado nos dois caminhos.
  - cilindro de 26 × 8 mm e depois `parte=fio forma=rosca faz=tirar rosca=M20x1.5 folga="folga(rosca)" altura=8`: "27,9 mm² abaixo de 0.8 mm, até 0,02 mm". Com diâmetro 40 dá igual: é a ponta do fio, não a parede da peça;
  - com `chanfro=1`, 20,6 mm². Rosca macho sobre uma base: 3,0 mm², até 0,41 mm.
- [x] 9B.3 Erro que não diz o que corrigir. Medida `{"valor": 9, "fonte": "usuario", "encaixe": true}` (também `padrao`, `derivada` e medida sem fonte) dá "data did not match any variant of untagged enum Cota". Dizer as fontes que valem: `medida`, `foto`, `pesquisa` e `estimada`. Procurar outros erros crus como este.
- [x] 9B.4 `altura` do texto é o corpo da fonte, e o manual diz "de baixo até em cima". Com DejaVu Bold, `altura=3.7817 texto=25.5` desenha dígitos de 2,86 mm; só `altura=5` dá os 3,78. Ou passa a ser a altura da letra desenhada, ou o manual diz que é o corpo. Peça já guardada não pode mudar de tamanho sozinha.
- [x] 9B.5 `em "zz": apagar_peca` é recusado com "apagaria a figura inteira: diga em objeto". Pelo `corrigir --op`, com `objeto`, funciona.
- [x] 9B.6 `mixer medida NOME` diz "nenhuma medida anotada" num trabalho com medidas de encaixe na fórmula.

**Mais dinâmico**
- [x] 9B.7 Começar do zero: `mixer novo --nome N`, sem arquivo. Hoje se começa de um cubo de 1 mm que se apaga depois, e enquanto ele existe o `exportar` recusa, porque tomba.
- [x] 9B.8 Texto a partir de medida: `texto="{aro:.1f}"`. Hoje o `trocar` muda o furo, e o número gravado fica antigo.
- [x] 9B.9 Os mesmos nomes na linha e em `passos`. A linha usa `largura`, `fundo`, `altura` e `topo`; dentro de `passos`, a caixa é `lados:[x,y,z]` e o cone é `diametro_topo`. Os nomes antigos continuam aceitos. O erro mostra só a forma pedida, e não todas de uma vez.
- [x] 9B.10 Contraparte por fórmula ligada à peça: declarar o objeto real com as mesmas medidas. Um `trocar` atualiza a peça e a contraparte, e o `conferir-projeto` vale sem refazer a contraparte por fora.
- [x] 9B.11 STEP da peça por fórmula: ver se é viável e responder ao André. O caminho previsto é o `mixer-cad-plugin` (17.4), que não depende das etapas 11 a 16 e pode ser adiantado: aqui se confere, com três peças, se a fórmula entregue pela porta da 8B.13 basta para gravar as faces exatas, e o que faltar entra no motor.
- [x] 9B.12 Trazidos da 8B: 8B.17 (seguir o prompt numa cópia do projeto de geometria) e 8B.18 (aresta fina que já existia e só mudou de lugar).
- [x] 9B.13 **Avaliar os pedidos inteiros (pedido do André de 31/12/2026):** usar `construir`, `trocar`, `esculpir`, `contornar` e a linha como quem faz uma peça de verdade, e procurar o que mais atrapalha, além dos itens acima. Fazer cedo, para os consertos já nascerem juntos.
  - o mesmo desenho por todos os caminhos (linha, passos separados, `passos=[...]`, arquivo da figura, `corrigir --op`) dá a mesma malha e o mesmo veredito;
  - cada erro diz o que corrigir, com um exemplo que funciona: nenhum texto cru de biblioteca. O manual bate com o que o motor faz, e todo exemplo dele roda;
  - trocar medida, desfazer, repetir e exportar depois de vários passos; medida ligada a outra; nome repetido, vazio, com acento; zero, negativo, enorme; ordem trocada das partes;
  - a lista sai com o que é defeito, o que é falta e o que está certo, com o comando que mostra. Defeito pequeno do mesmo tipo se conserta aqui; o que mudar o jeito de usar ou for grande vai para o André decidir.
- [x] 9B.14 `trocar` sem dizer a peça: quando mais de uma tem a medida, com valores diferentes, o motor pergunta qual. Com valores iguais, muda todas, como hoje (André, 31/12/2026).
- [x] 9B.15 Furo sem `altura` atravessa a peça, e continua atravessando quando a altura dela muda. Com `altura`, fica como hoje (André, 31/12/2026).
- [x] 9B.16 `exportar`, `analisar` e `validar` de peça por fórmula com rosca: medir a parede sem contar o fio. Hoje a luva M52 é recusada com 2,66%, limite 0,5%, e o `conferir-projeto` a passa (André, 31/12/2026).
- [x] 9B.17 `aceitando parede "por quê"` passa a liberar o `exportar`, como o `aceitar P3` (André, 31/12/2026).

**Pronto quando:** cada item reproduzido tem o teste e o número de antes e depois, e o que não era defeito está explicado; o gabarito refeito em passos separados e num pedido só dá a mesma malha, a até 0,02 mm do entregue; os projetos de geometria dão no `conferir-projeto` o mesmo veredito de antes, ou a diferença foi mostrada antes; versão nova com notas e soma, publicada só com o ok do André.

## Etapa 9C: um critério só para a parede fina (P)

Ficou fora da 0.8.2 (André, 31/12/2026). Muda o que o motor recusa: **antes de valer, mostrar ao André os vereditos de antes e depois.** Detalhes medidos no fim da 9B:

| Exemplo (perfil `geo_petg`) | Hoje |
|---|---|
| Placa de 100 × 60 × 5 mm, furo cego de 3 mm que deixa 0,5 mm de fundo | `construir` recusa (1 mm² fixo no código); `analisar` e `conferir-projeto` passam (0,1%, limite 0,5%) |
| A área fina dessa placa | o `construir` diz 28,4 mm² até 0,73 mm; são 7,1 mm² e 0,50 mm |
| Aleta de 0,5 mm já aceita, de 12 para 20 mm de altura | a troca passa sem dizer nada; o `exportar` recusa: "piorou", de 11,07% para 17,17% |
| A mesma aleta, andando 16 mm | a troca e o `exportar` passam. Fica assim (André, 31/12/2026) |

- [ ] 9C.1 O mesmo critério de parede em todos os comandos, vindo do perfil, e não do código.
- [ ] 9C.2 Medir só a área que é fina, com pontos espalhados na face, e não um terço de cada triângulo que toca um ponto fino.
- [ ] 9C.3 Ao trocar medida, recusar quando a parede fina já aceita cresce, comparando a área fina de cada parte. Folga proposta, a medir: 1 mm² e 1%. Crescer aos poucos também conta: comparar com a versão em que ela foi aceita.
- [ ] 9C.4 A resposta da troca avisa quando a parede aceita cresce ou anda.
- [ ] 9C.5 No perfil padrão `fdm`, ver duas diferenças para o `geo_petg`: parede aceita que anda mais de uns 8,8 mm trava o `exportar`; e peça por fórmula com rosca ainda é recusada por causa do fio, porque a regra "fora da rosca" só existe na configuração do projeto de geometria (porca de 26 mm com M20x1.5).
- [ ] 9C.6 Arquivo que não existe responde em inglês ("No such file or directory") em `analisar`, `info`, `render` e `conferir-projeto`. Dizer em português o que falta e, se for nome de trabalho, o caminho certo.

**Pronto quando:** a placa e a aleta dão a mesma resposta em todos os comandos; a área medida bate com a conta à mão; a tabela de vereditos de antes e depois (os projetos de geometria, os trabalhos por fórmula, a eudes47 e a sololeving) foi mostrada ao André e aceita.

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

**Plug-ins em repositório próprio** (antes da 10.13, que é o primeiro deles)

Cada plug-in de verdade tem o seu repositório. Aqui fica só o `inflar`, que é exemplo e teste.

- [ ] 10.29 `plugin instalar ENDEREÇO@versão`, `atualizar` e `remover`. Um arquivo guarda endereço, versão e soma SHA-256 de cada um. Mostrar a ficha e pedir seu sim antes de instalar.
- [ ] 10.30 Pasta de instalados fora do Git do motor e fora do `./dev teste` dele. Cada repositório traz os próprios testes.
- [ ] 10.31 Ambiente próprio: o plug-in diz qual contêiner usa, com as bibliotecas dele e GPU se precisar. Sem internet, salvo com `--autorizar fora`.
- [ ] 10.32 Versão do contrato na ficha: plug-in feito para outra versão é recusado com o motivo.
- [ ] 10.33 `plugin conferir PASTA`: teste do contrato que cada repositório roda sozinho antes de publicar.

**Mapas que guiam o render diferencial**

Cada mapa entra com peso próprio e pode ser desligado. O motor já desenha profundidade, normal, máscara, área e curvatura (2.7), então figura e alvo saem da mesma câmera e da mesma conta.

- [ ] 10.20 Mapas de forma: silhueta, profundidade, normal, curvatura e linhas de vinco e contorno.
- [ ] 10.21 Mapas de apoio: máscara de cada parte com nome, pontos marcados (canto do olho, ponta da orelha), cinza com luz conhecida e cor.
- [ ] 10.22 Mapa de confiança: quanto vale cada pixel. Borda, região escondida e superfície de lado para a câmera pesam menos.
- [ ] 10.23 Profundidade em mm ou só relativa. A relativa é alinhada antes, por escala e deslocamento, na parte que não vai mudar. Se não alinhar, é recusada.
- [ ] 10.24 Concordância: normal, profundidade e silhueta precisam contar a mesma forma, e as vistas também. O mapa que discorda perde peso ou é recusado, com o motivo.
- [ ] 10.25 Do grosso para o fino: primeiro silhueta e profundidade, depois normal e curvatura. Imagem pequena antes da grande.
- [ ] 10.26 Freios: não esticar triângulo, não cruzar face, não mudar volume além do limite, manter a simetria quando pedida e não mexer na borda da área.
- [ ] 10.27 Malha pobre para o detalhe pedido: o motor refina entre uma rodada e outra (9.16). O plug-in não muda a ligação dos triângulos.
- [ ] 10.28 Provar cada mapa: medir a mesma área com e sem ele, nos dois modelos. Só fica ligado por padrão o que melhorar a prova escondida (10.7).

**Confiar no número**
- [ ] 10.17 Calibrar com o passado: a nota precisa pôr as versões que você aprovou à frente das que recusou. Onde errar, ela só avisa, não decide.
- [ ] 10.18 Resposta em até 10 linhas: nota antes e depois, onde falta, regra em risco e próximo traço.
- [ ] 10.19 Imagem só no fim, um antes e depois para você aprovar. Número bom não basta: num teste tudo passou e a orelha saiu com facetas.

**Pronto quando:** nas cinco áreas de teste da sololeving (vinco, orelha, lateral do cabelo, queixo e topo do cabelo), passam as 5 com alvo 3D só com o motor e 4 com vistas usando o plug-in, sem ninguém abrir imagem no meio; o alvo de IA reprovado em dezembro é recusado; a nota acerta 8 de cada 10 pares aprovado e recusado; e você aprova o resultado.

## Etapa 10B: repositório privado (P)

Hoje o repositório é público, e quem usa o motor baixa a versão por um endereço aberto. No privado esse endereço para de funcionar sem chave. Por isso o caminho com chave fica pronto e testado **antes** da troca, e quem já baixou não para: o programa instalado não consulta o GitHub.

**Antes da troca**
- [ ] 10B.1 Um atalho só para baixar: recebe o número da versão e a soma, usa a chave se houver, confere a soma e para se não bater. Sem chave ou com chave vencida, o erro diz o que fazer. Testar com um servidor de mentira, sem usar a chave real nos testes.
- [ ] 10B.2 Lugar da chave: variável de ambiente ou arquivo fora de qualquer repositório, lido só por você. Ela nunca aparece na tela, no diário, num plano nem na resposta. Um teste confere.
- [ ] 10B.3 Trocar os endereços abertos: `PROMPT_GEOMETRIA.md`, `README.md`, a decisão 9, a 14.9 e a instalação de plug-ins (10.29), que precisa aceitar repositório privado.
- [ ] 10B.4 Passar o histórico do Git: conferir que não há chave, dado pessoal nem modelo de cliente. Privado não apaga o que já foi copiado enquanto era público.

**O André faz**
- [ ] 10B.5 Criar no GitHub uma chave só de leitura, só para este repositório e com data de validade, e guardar no lugar da 10B.2. Não mandar a chave em conversa nenhuma.
- [ ] 10B.6 Mudar o repositório para privado, em Settings, no fim da página. O passo a passo, com o que o GitHub avisa na hora, vem escrito nesta etapa.
- [ ] 10B.7 Decidir se os repositórios dos plug-ins (etapas 16 e 17) nascem privados, e qual licença o motor leva se um dia for entregue a alguém.

**Depois da troca**
- [ ] 10B.8 Provar numa pasta limpa: com a chave baixa e a soma confere; sem a chave, é recusado com a mensagem certa; e o endereço aberto não responde mais.
- [ ] 10B.9 Entregar um texto curto para colar no projeto de geometria, que troca só o jeito de baixar. Lá, daqui, só se lê.

**Pronto quando:** o repositório está privado, o motor baixa com a chave e falha com clareza sem ela, o projeto de geometria segue funcionando, e o envio de código daqui continua igual.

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
- [ ] 11.14 Ponto de entrada para plug-in: gerar ou mudar uma camada, abrir a UV e passar cor entre malhas. A camada nova entra por cima, sem apagar as outras.

**Pronto quando:** passar a textura da sololeving para uma malha refeita não deixa costura visível nem ponto solto, e você aprova o antes e depois.

## Etapa 12: rosto, cabeça, corpo e cabelo, como plug-in (G)

São as operações próprias do IMAGINU. Usam tudo o que veio antes, mas moram no plug-in `figuras`, em repositório próprio, escrito em Rust e usando o motor como biblioteca. O motor fica geral e funciona sem ele. O plug-in também é só conta, sem IA, e passa pela mesma zona, trava e conferência de qualquer outro.

**No motor, porque serve para qualquer figura**
- [ ] 12.9 Pedido de plug-in com duas figuras, várias peças e pontos marcados. Hoje ele leva uma área de uma peça só.
- [ ] 12.10 Plug-in que troca a emenda: a borda que pode mudar vem escrita no pedido, e o motor confere se a emenda fechou.
- [ ] 12.11 Deformação que preserva detalhe (ARAP), usada pela 12.2.

**No plug-in**

- [ ] 12.1 Marcos do corpo e do rosto: `marcar-corpo`, `medir-corpo`, `segmentar-pele`, `blueprint`, `previa`.
- [ ] 12.2 Base do pescoço e do busto, com a deformação da 12.11: `registrar_nao_rigido`, `reconstruir_pescoco`, `reconstruir_faixa`.
- [ ] 12.3 Rosto: `deformar_quadro`, `simetrizar_rosto`, `moldar_rosto`, `transplantar_rosto` e o comando `comparar-rosto`.
- [ ] 12.4 Busto: comando `busto`, `trocar_busto`, `alisar_corte`, `alisar_juncao`, com `secoes-pescoco` e `inspecionar-encaixe` para conferir.
- [ ] 12.5 Cabeça: `encaixar_cabeca`, `escalar_cabeca`, `trocar_cabeca`, `estender_pescoco`, `fundir_pescoco`, `fundir_figura`, `remover_crosta`.
- [ ] 12.6 Pele do pescoço e capuz: `trocar_pele_pescoco`, `transferir_relevo`, `harmonizar_pele`, `forro_capuz`.
- [ ] 12.7 Corpo: `alongar_membro`, `engrossar_membro`.
- [ ] 12.8 Cabelo: comando `cabelo`, `cabelo_pontas`, `cabelo_realcar`, `cabelo_varrer`, `cabelo_colorir`.

**Pronto quando:** sem o plug-in, o motor passa em todos os testes; com ele, os casos reais passam e você aprova rosto, pescoço e cabelo lado a lado com a versão atual.

## Etapa 12B: testes mais rápidos, o que faltou da 8C (P)

A 8C baixou o `./dev teste` de 46 para 38 min e o `./dev rapido` de uns 7 min para 25 a 52 s. O André decidiu deixar o resto para cá (30/12/2026).

- [ ] 12B.1 Provas reais: no fim da etapa 8, com duas por vez, medidas, edição e sólidos somaram 727 s; na 8C, uma por vez para caber em 3 GB, somaram 1111 s com a máquina boa e 1163 a 1540 s no fim do dia. Medir os dois jeitos no mesmo momento, com o pico de memória, e voltar a duas onde couber.
- [ ] 12B.2 Unitários com mais de 2 s (resto da 8C.4) e `./dev rapido` até 30 s em todo caso (resto da 8C.5).
- [ ] 12B.3 Recorte no lugar da figura inteira (8C.6), com o ok do André em cada prova trocada, e os três pares de testes parecidos da lista `trabalhos/etapa8c/testes_lentos.md`.
- [ ] 12B.4 Teste que falta: duas faces de número seguido que se cruzam (`motor/src/medir/defeitos.rs`, `g > f`). Hoje nenhum acusa se o motor deixar de ver.
- [ ] 12B.5 `./dev teste mudou` com mudança pesada, no motor e no comando; e o `./dev teste` com o cache frio.

**Pronto quando:** cada item tem o número de antes e depois, nenhum teste sumiu ou afrouxou, e o que não der para baixar está escrito com o motivo.

## Etapa 13: porta para a tela, scripts e Claude (M)

A interface gráfica é outro projeto, em repositório próprio. Ela usa uma versão publicada do motor (14.6), como o `imaginu-3d`. Aqui fica só a porta: servidor, eventos, receitas e a ponte MCP, para o Claude usar o motor mesmo sem a tela. O Claude fica do lado de fora: o motor recebe pedidos e nunca chama uma IA.


- [ ] 13.1 Servidor local com a sessão aberta. Tela e Claude usam as mesmas operações e o mesmo histórico.
- [ ] 13.2 Canal rápido para a tela: mandar só o pedaço da malha que mudou. Usa o traço ao vivo (9.30).
- [ ] 13.3 Eventos para a tela: seleção, alvo desenhado (linha, contorno ou área), progresso, cancelar, desfazer, aviso e aprovação.
- [ ] 13.4 A tela reaproveita tudo: clicar numa parte mostra o recibo, a lista de problemas vira painel e cada pedido vira botão. Cada clique mostra a linha que ele escreveu (8.19), que dá para copiar, mudar e repetir.
- [ ] 13.5 Ponte para o Claude (MCP, com `rmcp`), separada e opcional. Poucas ferramentas e gerais, como abrir, achar área, ver problemas, medir, ensaiar, corrigir, esculpir até o alvo, conferir e explicar uma operação. Não carregar as 99 de uma vez.
- [ ] 13.6 Receita com parâmetros, no mesmo arquivo da 8.22: salvar uma sequência aprovada, os valores que podem variar e o que não pode mudar. Repetir em outra área ou figura sem novo plano, e recusar se mudar algo da segunda lista.
- [ ] 13.7 Plug-in de IA 3D: o comando `ia` de hoje vira plug-in, que recebe os insumos, chama o Hi3D no Modal e devolve a malha alinhada.
- [ ] 13.8 Guia para escrever plug-in, com modelo pronto em Python e em Rust.
- [ ] 13.9 Vídeo e página do modelo: comandos `video` e `vitrine`.
- [ ] 13.10 Documento da porta, com exemplos e número de versão, para o projeto da interface gráfica começar sem ler o código do motor.
- [ ] 13.17 **Tudo o que o motor faz, a tela também faz (pedido do André de 31/12/2026).** Lista de cada comando, operação e pedido, com o jeito de chamar pela porta. Um teste reprova o que existir só no comando; o que for mesmo só de terminal (completar com Tab, tecla) fica escrito como exceção.
  - **uma interface só na biblioteca** (um `trait` ou equivalente, a desenhar com a skill `arquiteto-modelagem`): listar o que existe, descrever, ensaiar, fazer, acompanhar, cancelar, desfazer e perguntar. Terminal, tela, IA e script são clientes dela, e o teste compara os quatro com a mesma lista;
  - tela e IA na mesma sessão ao mesmo tempo: cada passo guarda quem pediu, um pedido espera o outro, e a dúvida do motor vira pergunta nas duas. O que cada cliente pode fazer sozinho e o que pede a aprovação do André (aceitar fora do limite, apagar versão, exportar) vem da configuração;
  - conta e regra moram na biblioteca: o comando e a porta só leem o pedido e mostram a resposta. O que ainda estiver no `cli` desce para o motor;
  - o esquema de cada operação (campo, unidade, limite, opções e texto) sai pela porta, para a tela montar o formulário sozinha. Operação de plug-in aparece igual;
  - pedido demorado não prende a tela: diz em que parte está, dá para cancelar sem estragar a figura e devolve só o que mudou. Hoje só plug-in se cancela;
  - o que é leve o bastante aparece ao vivo enquanto se arrasta o valor (mover, girar, escala, medida de fórmula); o pesado mostra uma prévia só da área. Medir e escrever em qual grupo cada operação cai.

**Porta para geradores 3D**

O gerador (difusão latente com SDF, reconstrução direta, malha autorregressiva ou o que vier) é uma rede treinada, com GPU: mora em plug-in, em repositório próprio. O motor faz a conta de antes e de depois. A aposta para figura de impressão é a difusão com SDF, porque a saída já é um volume; a autorregressiva ainda faz malha leve demais (até umas 64 mil faces, contra quase 2 milhões da eudes47).

- [ ] 13.11 Exportar para uso de fora, em `.npz`: o volume com a distância até a superfície (6.3) e pontos da superfície com a normal, com reforço nas quinas e nos detalhes finos. Tudo em mm, com a escala e o centro para voltar ao lugar. Hoje o motor só lê esse formato.
- [ ] 13.12 Receber um volume pronto e transformar em malha fechada pela conta da 6.3. Avisar parede dupla, casca solta e quina borrada, que são os defeitos comuns desses modelos.
- [ ] 13.13 Tipo de plug-in `gerador`: recebe imagem, vistas, pontos ou uma área e devolve uma ou várias opções, em malha ou volume. Cada opção entra como peça nova, nunca por cima da figura.
- [ ] 13.14 Comparar as opções com a mesma régua: conserto, espessura, furos, detalhe e semelhança com as vistas pedidas (etapa 10). O motor ordena e mostra os números; quem escolhe é você.
- [ ] 13.15 Pacote de treino: malha, volume, vistas, pedido e se foi aprovada ou recusada (3.13). Só entra modelo marcado como liberado, e o padrão é não liberado. Modelo de cliente fica de fora sem autorização dele. O pacote fica nesta máquina.
- [ ] 13.16 Na ficha do plug-in, a licença do modelo e se permite uso comercial. Sem isso escrito, o motor avisa antes de rodar.

**Pronto quando:** uma página de teste abre um modelo, marca uma área, dá uma pincelada e desfaz, e o Claude enxerga a mudança em números. Um gerador de mentira, só para teste, devolve três opções (uma em volume, uma com furo e uma com parede dupla); o motor conserta ou recusa cada uma e põe na ordem certa. O volume exportado da eudes47 e da sololeving volta a ser malha a até meio quadradinho da original, e o pacote de treino recusa modelo não liberado.

## Etapa 14: usar no trabalho real, pelo GitHub (M)

O motor não entra no `imaginu-3d`. São dois projetos: este publica versões no GitHub, e o `imaginu-3d` escolhe qual usar e quando trocar. Assim dá para mexer no motor sem risco para uma entrega em andamento.

**Provar contra o antigo**
- [ ] 14.1 Rodar os planos antigos em lote e listar o que ficou diferente. Há 401 planos salvos; começar pelos das versões entregues.
- [ ] 14.2 Refazer a eudes47 e a sololeving do início ao fim só com o `mixer`.
- [ ] 14.3 Comparar STL, peças e textura com o que foi entregue. A peça impressa de prova fica para a etapa 18.
- [ ] 14.4 Fazer duas correções novas de cliente nos dois programas, lado a lado.
- [ ] 14.5 Comparar tempo e tokens com o medido em 0.11.

**Publicar o motor**
- [ ] 14.6 Versão com número (`v1.0.0`) na página de versões do repositório: o `mixer` já compilado, os plug-ins, a soma SHA-256 de cada arquivo e a lista do que mudou. Só sai de um commit em que o `./dev teste` passou, e só quando você pedir.
- [ ] 14.7 Conferir antes de publicar que nada de cliente vai junto: nem modelo, nem imagem, nem as pastas `casos` e `trabalhos`.
- [ ] 14.8 Promessa entre os dois projetos: comandos, plano em JSON, arquivos de configuração e formato da resposta. Mudança que quebra plano antigo sobe o primeiro número da versão e vem escrita na lista. `mixer --version` diz qual está em uso.

**Usar no `imaginu-3d`** (mudança feita lá, em conversa própria naquele projeto)
- [ ] 14.9 Um arquivo guarda o número e a soma da versão escolhida. Um atalho pequeno baixa essa versão do GitHub uma vez, confere a soma e roda no Docker, sem internet depois disso. Com o repositório já privado (etapa 10B), usa a chave só de leitura de lá.
- [ ] 14.10 Modelos, trabalhos e versões de cliente ficam na pasta do `imaginu-3d`. O motor recebe o caminho e não guarda nada do lado dele.
- [ ] 14.11 Atualizar ou voltar é só trocar o número. O caminho antigo, com o Blender, continua disponível até você mandar tirar.

**Pronto quando:** duas entregas seguidas saem pelo `imaginu-3d` com a versão baixada do GitHub, sem abrir o Blender e sem a pasta `mixer-model` por perto; voltar para a versão anterior funciona; e você aprova as duas.

## Etapa 15: segunda leva da base (G)

Nada aqui impede as entregas. Escolha pela falta que fizer no uso.

- [ ] 15.1 Pano: pincel e filtro que simulam tecido, para puxar, apertar e formar dobra. É o primeiro da fila, porque dobra de roupa já deu trabalho aqui.
- [ ] 15.2 Pose: Pose e Boundary, para dobrar braço, perna e aba sem esqueleto.
- [ ] 15.3 Pincel restante: Scene Project. Os outros foram para a 9.21.
- [ ] 15.4 Cor na escultura: Paint, Smear e Blur, com cor por vértice.
- [ ] 15.5 Níveis de detalhe que vão e voltam (Multiresolution) e seus dois pincéis de deslocamento.
- [ ] 15.6 Curvas editáveis. O giro em torno de eixo e a rosca foram para a 8B.
- [ ] 15.7 Modificadores e edições raras da lista "Base do Blender".
- [ ] 15.8 Uso por Python (`pyo3`), para os scripts que já existem.

**Pronto quando:** cada item escolhido tem teste próprio e foi usado numa figura real.

## Etapa 16: fatiador como plug-in, em projeto novo (M)

O projeto se chama **`mixer-fatiador-plugin`** e tem repositório próprio. Ele fatia a peça com o fatiador e o perfil de quem usa e devolve ao motor o que só o fatiador vê. Entra como um dos validadores da 8.34 e se instala pela 10.29. Não depende da 11 à 15, nem da 17: dá para adiantar. O motor continua funcionando sem fatiador nenhum, e o contêiner `fatiador` da 7.14 continua aqui, só como teste do motor.

**Licença** (textos lidos nos repositórios em 29/12/2026; não é parecer de advogado)

| Fatiador | Licença | Dá para usar? |
|---|---|---|
| PrusaSlicer, OrcaSlicer, Bambu Studio | AGPL-3.0 | Sim, chamado como programa à parte |
| Creality Print, CuraEngine | GPL-3.0 no arquivo de licença | Sim, do mesmo jeito. O Creality Print pode trazer partes em AGPL: tratar como AGPL |
| Kiri:Moto | MIT | Sim, sem essas restrições; falta medir a qualidade |

Uso comercial é permitido, e o G-code e as medidas que saem não herdam a licença do fatiador. A obrigação da AGPL para uso em rede só vale para quem altera o programa.

- [ ] 16.1 Chamar o fatiador só por linha de comando, com arquivo entrando (3MF ou STL e a configuração) e arquivo saindo. Não ligar com a `libslic3r` nem copiar ou traduzir código: aí o plug-in teria de seguir a licença dele.
- [ ] 16.2 Usar o fatiador sem alteração. Se um dia precisar mudar algo nele, a mudança vai para um repositório próprio, aberto, com a mesma licença.
- [ ] 16.3 Publicar a receita do contêiner, que baixa o fatiador da fonte oficial, e nunca a imagem pronta: quem distribui a imagem distribui o fatiador e passa a ter de entregar o código-fonte dele.
- [ ] 16.4 Não copiar os perfis de impressora que vêm no fatiador. O plug-in usa os da instalação ou o arquivo de quem usa.
- [ ] 16.5 Escolher a licença do plug-in (sugestão: MIT) e listar os programas de fora, com a licença e o endereço do código de cada um. **Quem decide é o André.**

**O que ele faz**
- [ ] 16.6 Repositório com testes, contêiner e ficha de plug-in próprios. Nada dele entra neste, e aqui só fica um validador de mentira para testar a 8.34.
- [ ] 16.7 Primeiro o PrusaSlicer, o mesmo da 7.14; depois o OrcaSlicer. Cada fatiador numa peça trocável, para somar outro sem mexer no resto. Fatiador que não rodar por linha de comando fica de fora, com o motivo escrito.
- [ ] 16.8 Receber as peças já deitadas, o perfil e a configuração de fora (7.32), e fatiar sem abrir janela e sem internet.
- [ ] 16.9 Devolver no formato da 8.34: aviso ao abrir, parede que some, primeira camada, suporte e ponte, com peça, lugar e medida. E, à parte, tempo, gasto de material e número de camadas.
- [ ] 16.10 Dizer qual fatiador, versão e perfil deram o resultado. Fatiador que falta, trava ou passa do tempo é erro, nunca "passou".
- [ ] 16.11 Guardar o G-code só quando pedido. O plug-in não manda nada para a impressora.
- [ ] 16.12 Comparar com a conta do motor (paredes, primeira camada da 7.19, suporte) e listar onde os dois discordam. Discordância vira caso de teste do motor.

**Pronto quando:** instalado com `plugin instalar`, ele confere as peças da sololeving v215 e a eudes47 v06 com um pedido só; uma peça estragada de propósito é recusada com o lugar e a medida; sem o fatiador instalado, a resposta é erro claro e o motor segue funcionando; e o repositório não tem código, perfil nem imagem de fatiador. Criar o repositório no GitHub e publicar só com o ok do André.

## Etapa 17: CAD como plug-in, em projeto novo (M)

O projeto se chama **`mixer-cad-plugin`** e tem repositório próprio. O nome diz o que ele faz, e não a biblioteca: por dentro é o `build123d`, que o projeto de geometria já usa, e dá para trocar um dia sem mudar o nome. Ele faz o que a etapa 8B deixa de fora: ler e gravar STEP e mexer em qualquer aresta. Usa a porta da 8B.13 e se instala pela 10.29. Não depende da 11 à 16: dá para adiantar.

**Licença** (textos lidos em 29/12/2026): o `build123d` e a ligação dele com o OpenCASCADE são Apache-2.0; o OpenCASCADE é LGPL-2.1 com exceção. Uso comercial permitido, e a peça que sai não herda licença nenhuma.

- [ ] 17.1 Usar o OpenCASCADE sem alteração, pela biblioteca instalada. Publicar a receita do contêiner, não a imagem pronta. Conferir a licença de cada biblioteca que vem junto. A licença do plug-in quem decide é o André.
- [ ] 17.2 Repositório com testes, contêiner e ficha próprios. Começar na mesma versão do `build123d` do projeto de geometria, para a mesma peça sair igual nos dois.
- [ ] 17.3 Ler STEP: cada sólido vira uma peça com nome, em mm, com o erro máximo da 8B.3. O que for caixa, cilindro, furo ou contorno volta como fórmula; o resto volta como malha, e a resposta diz qual é qual.
- [ ] 17.4 Gravar STEP a partir da peça por fórmula, com curva de verdade, e não triângulos. Figura esculpida é recusada, com o motivo.
- [ ] 17.5 Arredondar e chanfrar qualquer aresta depois de unir. A aresta é escolhida por descrição (as de cima, as do furo, as entre duas faces) e conferida antes, como as áreas da etapa 4. Raio que não cabe é recusado, com o maior que cabe.
- [ ] 17.6 Casca com parede certa, contorno puxado por um caminho e ligação suave entre contornos, para o que a 8B.5 não alcança.
- [ ] 17.7 Medida exata entre faces, eixos e furos de um STEP, para conferir contra o arquivo do cliente.
- [ ] 17.8 A folga continua do lado certo: o plug-in devolve a peça, e quem confere medida, malha e impressão é o motor.
- [ ] 17.9 Avaliar rodar os desenhos que já existem no projeto de geometria. Desenho é programa: só dentro do contêiner, sem internet, e com a pasta de lá só para leitura.

**Pronto quando:** um STEP real do projeto de geometria entra, muda de medida e sai como STEP que abre em outro programa com a mesma medida, a até 0,01 mm; uma base por fórmula da eudes47 e o pino da sololeving v215 ganham canto arredondado depois de unidos, e passam na conferência; raio impossível é recusado; e sem o plug-in o motor segue funcionando. Criar o repositório no GitHub e publicar só com o ok do André.

## Etapa 18: provar na impressora (P)

Só o André pode fazer a parte de imprimir, quando quiser. Nenhuma outra etapa espera por esta. Até lá, a folga de 0,3 mm e os limites de pino e logo são valores de partida, não provados.

- [ ] 18.1 Gerar o cupom de folga (7.7) para a impressora, o bico e o material em uso, com a posição e os cuidados de impressão.
- [ ] 18.2 O André imprime, testa os encaixes e diz qual folga serviu. Ela vai para a pasta de configuração, por impressora e material, e não para o código.
- [ ] 18.3 Provar o pino em pé e o pino solto (7.17): a partir de que diâmetro o pino em pé aguenta.
- [ ] 18.4 Imprimir uma peça inteira: a base da sololeving v218, com os pinos e o logo, ou outra que o André escolher. Comparar degrau, primeira camada e logo com o que o motor previu.
- [ ] 18.5 Cada diferença entre a previsão e a peça vira caso de teste, com foto só nesta máquina.

**Pronto quando:** a folga que serviu na impressora está na configuração, a peça de prova monta com ela, e as previsões do motor que erraram foram corrigidas ou anotadas.

## Etapa 19: controle de versão das figuras, como no Git (G)

Pedido do André (29/12/2026). Hoje cada versão é um arquivo inteiro que não muda, e guarda de qual versão nasceu; dá para desfazer, descartar e comparar. Falta trabalhar em caminhos paralelos, juntar dois caminhos e não repetir no disco o que não mudou. Fica no fim, a pedido do André; até lá, a textura (etapa 11), a tela (13) e o uso no trabalho real (14) seguem com as versões de hoje, e esta etapa revê também o que eles usarem.

É parecido com o Git no jeito de usar, mas é do motor: o Git compara linhas de texto e não sabe juntar duas malhas. Nada disso entra no Git do projeto: modelo de cliente continua só nesta máquina.

**Caminhos**
- [ ] 19.1 Caminho com nome, a partir de qualquer versão: criar, trocar, listar e apagar. O trabalho de hoje vira o caminho principal, e `v01`, `v02`... continuam valendo.
- [ ] 19.2 Marca com nome numa versão, como `entregue ao cliente`: não anda sozinha, e a versão marcada não é apagada pela limpeza.
- [ ] 19.3 Desenho dos caminhos em texto curto: de onde cada versão saiu, o que mudou e qual foi entregue.

**Voltar**
- [ ] 19.4 Três jeitos de voltar, com nomes que não se confundem: ir para outra versão, sem perder nada; desfazer o último passo; e tirar só um passo do meio, mantendo os seguintes. O último cria versão nova e, se um passo seguinte depender do que saiu, para e pergunta.
- [ ] 19.5 Voltar só uma área: `em "queixo": como em v120` passa a aceitar também caminho e marca.
- [ ] 19.6 Nada some sem querer: o que saiu do caminho ainda pode ser recuperado, até uma limpeza pedida por gente.

**Comparar e juntar**
- [ ] 19.7 Comparar dois caminhos: que áreas mudaram em cada um, quanto em mm, e os problemas que entraram e saíram. Imagem só quando pedida.
- [ ] 19.8 Juntar dois caminhos refazendo os passos de um sobre o outro. Se mexeram em áreas diferentes, junta sozinho; se foi na mesma área, é conflito: mostra o lugar e pergunta qual vale. Nunca mistura duas superfícies por conta própria. O resultado passa pela conferência inteira, e ou junta tudo ou nada muda.
- [ ] 19.9 Trazer um passo só de outro caminho.
- [ ] 19.10 Achar em que versão um defeito nasceu, sem medir todas: divide ao meio a cada tentativa.

**Guardar**
- [ ] 19.11 Guardar uma vez só o que não mudou entre versões. Antes de escolher o jeito, medir nos trabalhos reais quanto se economiza e quanto custa abrir uma versão antiga. Cada versão abre sozinha, sem refazer passos, e tem soma de conferência.
- [ ] 19.12 Limpeza só quando pedida: mostra antes o que sai e quanto libera, e não toca em versão marcada, travada ou entregue.
- [ ] 19.13 Queda de energia no meio de gravar, juntar ou limpar não perde versão. Dois comandos ao mesmo tempo no mesmo trabalho: o segundo espera ou é recusado com clareza.
- [ ] 19.14 Trabalho antigo abre como está. A passagem para o formato novo é pedida, confere tudo e guarda o antigo até o André liberar.

**Voltar à linguagem declarativa (obrigatório nesta etapa)**
O que a etapa 8, parte 2, fizer para voltar e refazer usa as versões de hoje. Quando chegar aqui, tem de ser revisto para usar o comportamento novo:
- [ ] 19.15 Rever na linha: `ir para v03`, `desfazer`, `refazer`, `refazer passos de v02 até v05 sobre v01`, `em ÁREA: como em v120`, `comparar v01 com v03` e `onde nasceu P7`. Todos passam a aceitar caminho e marca, e a usar por baixo o que esta etapa fez, sem duas contas para a mesma coisa.
- [ ] 19.16 Acrescentar à linha o que é novo: criar e trocar de caminho, marcar, juntar, trazer um passo e tirar um passo do meio. O mesmo vale para o terminal, o `--simular`, a ajuda e o completar.
- [ ] 19.17 Rever os comandos `versoes`, `descartar`, `estado`, `comparar` e `diario`, o arquivo da figura (8.22) e o `aceitar` por versão. Linha e plano escritos antes continuam funcionando; se algum tiver de mudar, avisar o André antes.

**Pronto quando:** na eudes47 e na sololeving, dois caminhos que mexeram em áreas diferentes são juntados e a malha passa na conferência; dois que mexeram na mesma área viram pergunta; um passo do meio é tirado sem perder os seguintes; as linhas de voltar da etapa 8 passam pelos mesmos testes de antes e pelos novos; os trabalhos antigos abrem iguais; e o espaço em disco antes e depois está medido.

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
| Booleana | `manifold3d` 0.5 | Apache-2.0 | Em uso (etapa 6), só no pedaço perto do corte; é ligação para C++ |
| Booleana, reserva | `boolmesh` 0.2, toda em Rust | MPL-2.0 | A testar |
| Reduzir triângulos | `meshopt` 0.7 | MIT ou Apache-2.0 | Em uso (etapa 6), com UV; o erro e os cruzamentos são conferidos por nós |
| Volume para malha | conta nossa | – | `fast-surface-nets` ficou de fora: pede a grade inteira na memória e deixa aresta com quatro faces |
| Sistemas de equações | `faer` 0.24 | MIT | Em uso (etapa 6) |
| Triangular furos | conta nossa | – | `spade` e `robust` não fizeram falta: o furo não é plano |
| Abrir UV | `xatlas-rs` 0.1 | MIT | Parada desde 2019 |
| STL, OBJ e PLY | leitura e gravação nossas | – | `tobj` e `stl_io` ficaram de fora: a solda e a ordem dos vértices precisam ser nossas |
| Ler GLB | `gltf` 1.4 | MIT ou Apache-2.0 | Em uso (etapa 1); a gravação é nossa |
| 3MF | gravação nossa, com `zip` 9 | MIT | `threemf` não tem cores; `lib3mf` 0.1 recusa malha com aresta de 4 faces e ficou só nos testes |
| Formato `.mixer` | `zstd` 0.14 e `bytemuck` 1 | livres | Em uso (etapa 1) |
| Imagens | `image` 0.25 e `png` 0.18; letras com `font8x8` 0.3 | MIT ou Apache-2.0 | Em uso (etapa 2); o desenho da figura é nosso |
| Contrato | `serde_json`, `schemars` 1.2 | livres | Em uso (etapa 3) |
| Plug-in de render diferencial | DRTK, em Python | MIT | Usada nos testes de dezembro; fora do motor |
| `mixer-cad-plugin` (etapa 17) | `build123d`, em Python, sobre o OpenCASCADE | Apache-2.0; o OpenCASCADE é LGPL-2.1 | Já usado no projeto de geometria; fora do motor, em repositório próprio |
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
- 1ª: Draw, Draw Sharp, Clay, Clay Strips, Layer, Inflate, Blob, Crease, Smooth, Plane, Pinch, Grab, Elastic Deform, Snake Hook, Mask, Draw Face Sets, Clay Thumb, Scrape Multiplane, Thumb, Nudge, Rotate, Relax Slide e Density.
- 2ª: Pose, Boundary, Scene Project, Cloth, Paint, Smear, Blur, Erase Multires Displacement e Smear Multires Displacement.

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
- Quads, corte em anel, curvas NURBS e o miolo de um programa de CAD. Ler e gravar STEP, e arredondar qualquer aresta depois de unir, só pelo `mixer-cad-plugin` (etapa 17).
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
| Malha perfeita e impressão ruim (degrau, pino quebrado, logo tampado) | Medir na posição da mesa e com o bico (7.15 a 7.19); cada foto de impressão com defeito vira caso de teste |
| Licença do fatiador passar para o plug-in ou para o motor | Regras 16.1 a 16.4: programa à parte, sem alteração, sem código nem perfil copiado |
| A etapa 8B crescer até virar um CAD | Só entram as formas da lista dela; o resto fica para o `mixer-cad-plugin` (etapa 17) |
| Projeto grande parar no meio | As etapas 3 e 7 já entregam algo que funciona sozinho |
| Resultado diferente do antigo sem ninguém ver | Casos reais rodam a cada mudança, não só no fim |
| Versão nova do motor atrapalhar uma entrega | O `imaginu-3d` fica preso a um número de versão e só troca quando você quiser |

## Primeiro passo

Abrir uma conversa nova na pasta `~/Projetos/mixer-model` e pedir:

> Leia o PLANO.md e faça a etapa 0.
