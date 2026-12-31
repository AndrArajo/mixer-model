# Prompt para o projeto de geometria: 0.8.1 e peça por fórmula

Cole o que está abaixo da linha numa conversa aberta na pasta do projeto de geometria. Só serve depois de a `v0.8.1` estar publicada.

---

Atualize o motor `mixer` deste projeto da 0.8.0 para a 0.8.1. Depois, prepare o uso de peça **nova** por fórmula. São três partes, nesta ordem; pare e me mostre no fim de cada uma.

## O que não muda
- Nenhuma peça já entregue é refeita, movida ou apagada, nem os scripts dela. Para comparar, use cópias temporárias.
- Medidas (`medidas.json`), STEP, regras de `modelos/CLAUDE.md`, travas e o `--motor python` continuam valendo.
- Não envie modelo para serviço nenhum e não altere o projeto `mixer-model`.
- Defeito do motor não se compensa aqui: anote com os números e me mostre.

## Parte 1: atualizar

**1. Baixar.** Antes, guarde os vereditos de hoje das versões de `ferramentas/comparacao_motor_mixer.md`.
```bash
cd ferramentas/mixer
cp mixer mixer-0.8.0
curl -fLO https://github.com/AndrArajo/mixer-model/releases/download/v0.8.1/mixer-v0.8.1-linux-x86_64.tar.gz
echo "e15ac0c32bf0237f2993c3b8a39cb08ac67c3832c87ce5ba594e4e6c80461ed7  mixer-v0.8.1-linux-x86_64.tar.gz" | sha256sum -c -
tar -xzf mixer-v0.8.1-linux-x86_64.tar.gz && ./mixer --version
```
Se a soma não bater, pare.

**2. Configuração**, em `mixer/`. Só depois de trocar o programa: a 0.8.0 recusa o bloco `rosca`.
- `perfis.json`, no perfil `geo`: `"rosca": { "camada_mm": 0.12, "passo_min_mm": 0.7, "fios_min": 2, "fios_recomendado": 3 }`
- `encaixes.json`: em `livre`, `"frouxo": "avisa", "sem_contato": "avisa"`; em `apoio`, `"frouxo": "avisa"`; em `rosca`, `"gira": "rosca"`; em `baioneta`, `"gira": "baioneta"`. Só o `conferir-projeto` os obedece; o `pecas-conferir` continua recusando.
- `regras.json`:
```json
"parede_fora_da_rosca": { "medida": "parede_abaixo_do_minimo_fora_da_rosca_pct", "forca": "impede", "limite": 0.5, "diz": "parede abaixo do mínimo absoluto" },
"parede_fina_fora_da_rosca": { "medida": "parede_abaixo_do_recomendado_fora_da_rosca_pct", "forca": "avisa", "limite": 1.0, "diz": "parede abaixo da recomendada" }
```

**3. Um pedido só.** No `validar`, troque a conferência peça a peça por:
```bash
mixer conferir-projeto pedido.json --json resposta.json
```
```json
{
  "formato": 1,
  "perfil": "geo_petg",
  "pecas": { "adaptador": { "stl": "pecas/adaptador.stl", "graus": [0, 0, 0] } },
  "contrapartes": { "lupa_m52": { "stl": "contrapartes/lupa_m52.stl" } },
  "zonas_livres": { "campo_visao": { "stl": "zonas_livres/campo_visao.stl" } },
  "encaixes": [
    { "peca": "adaptador", "contraparte": "lupa_m52", "tipo": "rosca", "eixo": [0, 0, 1], "passo": 0.75 }
  ]
}
```
- Vem do `projeto.json` de cada versão: `graus` é a `orientacao_impressao`; `perfil` é o de `perfil_de(material)`. Campo sem valor não se escreve, e campo desconhecido é recusado. Os caminhos partem da pasta do pedido: grave-o numa pasta temporária, com cópias.
- Baioneta: acrescente `"giro_graus": 60` para conferir a montagem. Sem ele, sai o aviso `montagem_sem_conferir`. Se nenhuma das duas peças for redonda, diga também o `"centro": [x, y, z]` do eixo; vale para a rosca.
- Resposta: `passa`, e `problemas` com `codigo`, `valor`, `limite`, `unidade`, `onde` e `impede`. Use o `codigo`, não o começo da frase. Saída: 0 passa, 1 não passa, 2 erro de uso.
- Cada encaixe com rosca traz `fase_mm`, `fios`, `folga_menor_mm` e `montagem`.
- Saem do Python: a busca da fase, os fios engajados, "livre" e "apoio" frouxos como aviso, a regra de parede de 0,5% e 1% e a massa maciça (`massa_macica_g`, ao lado de `massa_impressa_g`). Tire uma por vez, comparando.

**4. Sem criar trabalho.** Quando for uma peça só:
```bash
mixer analisar PECA.stl --perfil geo_asa --lado 0,0,-1 --rosca --saida r.json
mixer exportar PECA.stl --perfil geo_asa --lado 0,0,-1 --rosca --formatos stl,3mf --saida PASTA
mixer vitrine IMAGEM.png --projeto pedido.json
```
`--rosca` usa a camada de rosca do perfil, e só nas peças com rosca. As duas regras de parede fora da rosca só o `conferir-projeto` mede; aqui, com `--rosca`, elas saem com aviso. Sem `--rosca`, e no `exportar` de um trabalho, o filete conta como parede fina e pode impedir: exporte a peça com rosca direto do STL, depois de o projeto passar. A camada usada sai no arquivo de cuidados; a configuração do fatiador dentro do 3MF não muda. A `vitrine` entra no lugar do Blender.

**5. Três ajustes que você pediu.** Confira:
- pé de 2 e de 5 mm² (o da nossa conversa): contato de 2,0 e 5,0 mm², com aviso de brim e sem "ponta abaixo do apoio";
- esfera de raio 10: `analisar --lado 0,0,-1` responde com parede, balanço e massa, e `mesa_errada` em `impede`;
- mensagem no limite: "folga menor 0.075 mm, mínimo 0.08".

**6. Diferenças já conhecidas**, medidas aqui em cópias de 48 versões: 42 com o mesmo veredito do `validar`, entre elas todas as 27 entregues. As outras seis:
| Versão | Lá | Motor | Por quê |
|---|---|---|---|
| `ptfe_k2_pinca` v06, v07, v08, v11 | passa | não passa | a peça tomba e o apoio fica no limite 0; já decidido deixar assim |
| `ptfe_k2_pinca` v15 | não | passa | parede fina em 0,55% dos pontos lá e 0,46% da área aqui, limite 0,5% |
| `ptfe_k2_pinca` v20 | não | passa | parede desenhada com 0,8 mm, medida com 0,799 lá |

Fases medidas: M52 0,075 mm com 4,0 fios; M10 −0,100 com 6,3; G1/8 −0,193 com 6,9. Um projeto com rosca grande leva de 5 a 10 s, quase tudo na simulação da montagem.

Rode as 27 entregues e me mostre a tabela de antes e depois. Se um veredito mudar sem explicação, volte para o `mixer-0.8.0`.

## Parte 2: quando a peça nova nasce no motor

| Peça | Onde |
|---|---|
| Caixa, cilindro, furo, cone, esfera, anel, tubo, texto, rosca | motor |
| Contorno de linhas, arcos e furos: esticado, inclinado, girado ou ligando dois | motor |
| Canto ou chanfro da própria forma | motor |
| Arredondar aresta depois de unir, casca, contorno puxado por um caminho, STEP | `build123d` |

Na dúvida, pergunte antes de começar. A mesma peça não fica nos dois.

```
construir peca=suporte forma=cilindro diametro=60 altura=4
construir peca=suporte parte=pinos forma=cilindro diametro=5 altura=4 x=20 z=4 vezes=3
construir peca=suporte parte=furo forma=furo diametro="tubo + 2 * folga(deslizante)" altura=4 medidas={"tubo": 4}
trocar peca=suporte medida=diametro valor=70
simular trocar medida=diametro valor=70
```
- São linhas do terminal do motor: `mixer linha NOME` o abre, e `mixer linha NOME 'PEDIDO'` faz uma. `mixer ref construir` é o manual.
- `folga(TIPO)` vem de `mixer/encaixes.json` e do perfil. Não escreva a folga à mão.
- Medida de encaixe leva a origem: `{"valor": 25.5, "fonte": "pesquisa", "encaixe": true}`. Sem confirmar, `exportar` recusa. Depois de medir na peça de verdade: `trocar medida=NOME valor=N confirmar=NOME`. A fonte continua sendo `medidas.json`: passe o valor e a origem de lá.
- O triângulo se afasta até 0,01 mm da fórmula, sempre para o lado da folga: furo nunca menor, eixo nunca maior.
- Contorno: linhas, arcos e furos num desenho só, esticado ou girado.
- Peça mista: `esculpir peca=suporte exato=pinos,furo` diz o que continua exato, e o resto vira casca que se alisa e esculpe.
- O texto fica centrado pela letra desenhada. O `build123d` centra pelos pontos de controle da curva, com até 0,1 mm de diferença.

## Parte 3: prova, antes de usar em peça de verdade
1. Escolha uma peça já entregue e simples, e refaça por fórmula numa **cópia temporária**.
2. Compare com o STL entregue: tem de ficar a até 0,02 mm. No motor, três peças ficaram entre 0,016 e 0,019 mm.
3. Troque uma medida com um pedido só e rode `pecas-conferir` e `exportar`.

No fim, me mostre: a tabela de antes e depois, o que saiu do Python, a peça da prova e a distância até o STL, o que não deu para escrever e o que não foi testado. Só então eu digo em que peça nova usar a fórmula.
