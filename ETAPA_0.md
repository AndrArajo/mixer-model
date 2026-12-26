# Instruções para a sessão da etapa 0

Faça a etapa 0 do `PLANO.md` desta pasta, e só ela. Responda ao usuário (André) em português simples e gaste poucos tokens.

**Leia no `PLANO.md`:** introdução, "Decisões que valem para tudo", "Etapa 0", "Bibliotecas" e "Riscos". O resto só se precisar.

## Contexto
O André corrige figuras para impressão 3D no projeto `/home/andrs/Projetos/imaginu-3d`, que hoje depende do Blender do Windows chamado pelo WSL. O Mixer Model é o motor próprio dele, em Rust, do zero e sem IA dentro. Oferece insumos para IA e aceita plug-ins. A interface gráfica vem depois.

## Já conferido em 26/12/2026
- Docker 29.9.2 e Compose 5.6.1 funcionam; 4 núcleos, 8 GB de memória, uns 780 GB livres.
- O Rust da máquina é o 1.75, velho demais: não usar.
- Versões e licenças das bibliotecas vieram do crates.io; nenhuma foi testada em Rust.
- `bpy` 5.3.1 existe no PyPI para Linux e pede Python 3.13. Não foi testado com os arquivos do projeto, salvos pelo Blender 5.1.

## Onde estão os dados (só leitura, montar com `:ro`)
Em `/home/andrs/Projetos/imaginu-3d`:
- Versões: `modelos/trabalho/eudes47/` e `modelos/trabalho/sololeving/` (`vNN_*.blend`), planos em `planos/vNN_*.json`, origem e motivo de descarte em `historico.json`.
- Tempo: `modelos/trabalho/_logs/eventos.jsonl`.
- Operações: `ferramentas/docs/MAPA.md`, linha 13. Limites: `ferramentas/perfis.json`.
- Mais usadas: adicionar_forma, apagar_cascas_pequenas, engrossar, aplicar_posicoes, reparar_furos, textura_desenhar, textura_limpar_pontos, limpar, textura_projetar, deformar_quadro.
- Incluir, se o `.blend` ainda existir: sololeving v127, v141, v170, v189 e v209 (área errada) e eudes47 v07 (malha defeituosa). Se faltar, anotar.

## Regras
- Nada instalado na máquina: só Docker. Sem `sudo` e sem `rustup` fora do contêiner.
- Não alterar, criar nem apagar nada em `imaginu-3d`; não rodar `ferramentas/imaginu`; não fechar `blender.exe`.
- Os modelos são de cliente: ficam nesta máquina, fora do Git, e não vão para serviço nenhum.
- Não apagar imagem, volume ou contêiner de outro projeto. Os deste começam com `mixer-model-`.
- Converter uma versão por vez, com limite de memória. Provar primeiro com um `.blend` só.
- Se o `bpy` não abrir os arquivos, parar esse passo e perguntar antes de usar o Blender do Windows. Seguir com os outros passos.
- O código do Blender é GPL: não copiar nem traduzir para o motor.
- Sem commit nem push sem o usuário pedir. Não começar a etapa 1.

## Fim
Marcar `[x]` no `PLANO.md` só no que foi testado. Terminar quando valer o "Pronto quando" da etapa 0, e dizer o que passou, o que não passou e o que não foi testado.
