# Prompt para o projeto de geometria

Copie tudo o que está abaixo da linha e cole numa conversa aberta na pasta do projeto de geometria. Ele troca as contas de malha de lá pelas do Mixer, sem mexer no desenho das peças.

O passo 1 baixa a `v0.8.0`, publicada no GitHub. Quem já instalou a `v0.7.0` só repete o passo 1 e lê as "Mudanças da 0.8.0", no fim.

---

Quero que este projeto passe a usar o motor `mixer` para conferir, cortar e exportar as peças. Hoje isso é feito em Python por `ferramentas/geo validar`, `cupom` e `exportar`.

## O que não muda
- As medidas (`medidas.json`), os scripts de desenho (`build123d`), o STEP, os padrões de rosca, as regras de `modelos/CLAUDE.md` e as travas (medida crítica sem confirmar, versão sem validar, ganchos).
- Nenhuma peça já entregue é refeita, movida ou apagada.
- O caminho antigo continua funcionando. Ele só deixa de ser o padrão quando eu disser que pode.

## 1. Baixar o motor
```bash
mkdir -p ferramentas/mixer && cd ferramentas/mixer
curl -fLO https://github.com/AndrArajo/mixer-model/releases/download/v0.8.0/mixer-v0.8.0-linux-x86_64.tar.gz
echo "56afe8268932c0cfbf38635f96d52b8c87f3482c385e59f93e7c2dc3f4ae4946  mixer-v0.8.0-linux-x86_64.tar.gz" | sha256sum -c -
tar -xzf mixer-v0.8.0-linux-x86_64.tar.gz && ./mixer --version
```
Se a soma não bater, pare e me avise. O programa vem pronto: não instale Rust nem copie código de lá. Deixe o `.tar.gz` e o programa fora do Git.

## 2. A configuração deste projeto
Crie a pasta `mixer/` na raiz, com os três arquivos abaixo. São os perfis e as folgas de `ferramentas/perfis.json`; se lá mudou algum número, vale o de lá.

`mixer/perfis.json`
```json
{
  "formato": 1,
  "padrao": "geo_petg",
  "perfis": {
    "geo": {
      "herda": "fdm",
      "descricao": "FDM, bico 0,4 mm, camada 0,12 a 0,20 mm",
      "bico_mm": 0.4, "camada_mm": 0.16,
      "parede_min_mm": 0.8, "parede_recomendada_mm": 1.2,
      "overhang_graus": 45, "area_contato_min_mm2": 80, "saliencia_min_diametro_mm": 0.8,
      "triangulos_max": 1500000,
      "extra": {
        "camada_rosca_mm": 0.12, "parede_minima_do_projeto_mm": 1.2, "ponte_max_mm": 10,
        "cama_mm": [220, 220, 250], "rosca_passo_min_mm": 0.7, "rosca_engajamento_min_fios": 3
      }
    },
    "geo_pla":  { "herda": "geo", "descricao": "PLA",  "densidade_g_cm3": 1.24, "material": { "nome": "PLA" } },
    "geo_petg": { "herda": "geo", "descricao": "PETG", "densidade_g_cm3": 1.27, "material": { "nome": "PETG" } },
    "geo_abs":  { "herda": "geo", "descricao": "ABS",  "densidade_g_cm3": 1.04, "material": { "nome": "ABS" } },
    "geo_asa":  { "herda": "geo", "descricao": "ASA",  "densidade_g_cm3": 1.07, "material": { "nome": "ASA" } },
    "geo_tpu":  { "herda": "geo", "descricao": "TPU",  "densidade_g_cm3": 1.21, "material": { "nome": "TPU" } }
  }
}
```

`mixer/encaixes.json`
```json
{
  "formato": 1,
  "padrao": "deslizante",
  "tipos": {
    "atrito":     { "folga_mm": 0.05, "aceita_mm": [-0.05, 0.15], "descricao": "por pressão: tampa sobre aro, luva" },
    "deslizante": { "folga_mm": 0.20, "aceita_mm": [0.10, 0.30], "descricao": "entra e sai com a mão" },
    "livre":      { "folga_mm": 0.40, "aceita_mm": [0.30, 1.00], "descricao": "só posiciona, com folga à vista" },
    "rosca":      { "folga_mm": 0.20, "aceita_mm": [0.08, 0.35], "mede": "faces", "descricao": "rosca impressa contra rosca padrão" },
    "baioneta":   { "folga_mm": 0.20, "aceita_mm": [0.10, 0.35], "descricao": "abas de baioneta" },
    "snap":       { "folga_mm": 0.15, "aceita_mm": [0.05, 0.30], "descricao": "clip, fora do gancho" },
    "apoio":      { "folga_mm": 0.00, "aceita_mm": [-0.02, 0.20], "descricao": "face encostada em face" },
    "zona_livre": { "folga_mm": 0.00, "aceita_mm": [0.00, 0.00], "mede": "volume", "descricao": "nada pode ocupar este lugar" }
  },
  "conferir": { "cruza_max_mm3": 0.5 }
}
```

`mixer/regras.json`
```json
{
  "formato": 1,
  "regras": {
    "paredes_finas": { "forca": "avisa" },
    "parede_do_projeto": { "medida": "parede_mm", "forca": "avisa", "limite": 1.2, "diz": "parede abaixo do mínimo do projeto" },
    "largura_da_mesa": { "medida": "largura_mm", "forca": "impede", "limite": 220, "diz": "não cabe na mesa" },
    "fundo_da_mesa": { "medida": "profundidade_mm", "forca": "impede", "limite": 220, "diz": "não cabe na mesa" },
    "altura_da_mesa": { "medida": "altura_mm", "forca": "impede", "limite": 250, "diz": "não cabe na mesa" },
    "balanco_pct": { "forca": "desligada" },
    "balanco_do_projeto": { "medida": "balanco_mm2", "forca": "avisa", "limite": 2, "diz": "balanço que pede suporte" }
  }
}
```

Confira com `ferramentas/mixer/mixer config conferir`. Para ver cada número e de onde ele veio: `ferramentas/mixer/mixer config perfis.geo`. Da raiz do projeto, o motor acha a pasta sozinho; de outro lugar, passe `--config` com o caminho inteiro dela.

## 3. O que cada comando troca
Nos exemplos, `mixer` é `RAIZ/ferramentas/mixer/mixer --config RAIZ/mixer`, com o caminho inteiro da raiz deste projeto, e `V` é a pasta da versão (`RAIZ/modelos/trabalho/NOME/vNN_rotulo`). `pecas-conferir`, `montagem` e `exportar` saem com código 0 quando a peça passa e 1 quando não passa. `analisar` só mede e sai com 0: o veredito está na lista `impede` do JSON, vazia quando a peça passa.

| Hoje | Com o motor |
|---|---|
| `validar`: folga e interferência de cada encaixe | `mixer pecas-conferir V/pecas/PEÇA.stl V/contrapartes/OUTRA.stl --tipo TIPO --json ARQ.json` |
| `validar`: encaixe com `faixa` própria | o mesmo, com `--ajustar 'encaixes.tipos.livre={"folga_mm":0.35,"aceita_mm":[0.2,0.5]}'` |
| `validar`: zona livre | `mixer pecas-conferir V/pecas/PEÇA.stl V/zonas_livres/ZONA.stl --tipo zona_livre` |
| `validar`: malha fechada, parede, balanço, mesa | `mixer analisar trabalhos/NOME/v01.mixer`, depois de abrir a peça num trabalho (abaixo) |
| dá para montar? (não existe hoje) | `mixer montagem V/pecas/PEÇA.stl V/contrapartes/OUTRA.stl --eixo X,Y,Z` |
| `cupom`: fatia entre duas alturas | `mixer cupom SAIDA.stl --de V/pecas/PEÇA.stl --z Z0,Z1` |
| `exportar`: STL e 3MF deitados na mesa | `mixer exportar NOME --formatos stl,3mf --separadas` |

**Um trabalho por peça.** O motor guarda a peça dele em `trabalhos/NOME`, na pasta em que é chamado. Rode numa pasta temporária. Assim nada é escrito dentro de `V`.
```bash
mixer novo V/pecas/PEÇA.stl --nome NOME --perfil geo_asa
mixer corrigir NOME --op '{"op": "mesa", "lado": [0, -1, 0]}'
mixer analisar trabalhos/NOME/v01.mixer
mixer exportar NOME --formatos stl,3mf --separadas
```
O perfil é o do material: `geo_pla`, `geo_petg`, `geo_abs`, `geo_asa` ou `geo_tpu`. `lado` é a direção da peça que vai para a mesa: para `orientacao_impressao` `[90, 0, 0]` é `[0, -1, 0]`. No caso geral, é `(0, 0, -1)` girado ao contrário da orientação. O JSON da análise fica onde o comando mostra: é uma lista de dois itens, e o segundo tem `pecas`, `impede` e `avisos`.

**Rosca.** O motor não gira o macho para achar a posição dele. Isso continua no Python: ele acha a fase, como hoje, grava o macho já deslocado e o motor mede. A conta dos fios engajados também continua no Python.

**Cupom com `--param`.** Quem gera cada variação é o script da peça. O motor só corta a fatia de cada uma.

**Exportar.** O motor recusa peça com defeito. As travas de medida deste projeto vêm antes dele e continuam aqui. O STEP continua saindo do `build123d`.

## 4. A ordem do trabalho
1. Baixe, confira a soma, crie a pasta `mixer/` e rode `mixer config conferir`.
2. Ponha as chamadas ao motor atrás de uma opção (`--motor mixer`), com o caminho antigo como padrão.
3. Escolha todas as peças já entregues. Copie cada uma para uma pasta temporária e rode os dois caminhos na cópia.
4. Monte uma tabela por peça: folga menor e típica, interferência, parede mais fina, balanço, contato com a mesa, volume, massa e veredito, dos dois lados.
5. Mostre a tabela e explique cada diferença antes de trocar o padrão. Diferença sem explicação é defeito: pare e me mostre.
6. Só troque o padrão depois do meu ok.

## 5. Diferenças que já se conhecem
Medidas numa cópia de uma peça já entregue, com rosca M10×1 em ASA, na posição de impressão:

| | Aqui | Motor |
|---|---|---|
| Rosca, folga menor e típica | 0,123 e 0,126 mm | 0,12 e 0,13 mm |
| Apoio | 0,02 mm | 0,02 mm |
| Dois furos M3 | 0,25 mm | 0,25 mm |
| Interferência em 4 encaixes e 6 zonas livres | 0 mm³ | 0 mm³ |
| Volume e massa | 5745 mm³ e 6,1 g | 5745 mm³ e 6,1 g |
| Contato com a mesa | 1277 mm² | 1277 mm² |
| Balanço acima de 45° | 66,4 mm² | 66,1 mm² |
| Parede mais fina | 0,181 mm | 0,09 mm, e 0,02 mm numa quina |
| Veredito | sem bloqueador, com aviso | sem bloqueador, com aviso |

- **Parede.** Aqui se sorteiam pontos na superfície, sem contar os que ficam perto da rosca, e só reprova quando mais de 0,5% dela tem menos de 0,8 mm. O motor mede em cada vértice e dentro das faces, e aponta cada lugar fino, mesmo pequeno. Naquela peça ele achou dois: a ponta do último fio da rosca, com 0,09 mm, e 0,25 mm entre o rebaixo de um parafuso e a lateral. Por isso `paredes_finas` entra como aviso, e a regra dos 0,5% continua na conta daqui.
- **Pinos em pé.** O motor avisa de pino impresso em pé com menos de 8 mm, que quebra entre as camadas. É um aviso novo, tirado de uma impressão real.
- **Faces no mesmo lugar.** O motor recusa exportar STL que o fatiador abriria aberto, mesmo com a peça certa no desenho. O conserto é a operação `desencostar`.

## 6. Mudanças da 0.8.0
As compensações feitas para a `v0.7.0` podem sair, uma de cada vez, conferindo que o veredito das peças entregues não muda:
- **Alcance:** vem da faixa de cada encaixe (máximo aceito + 0,5 mm). Não precisa mais de `--ajustar encaixes.conferir.alcance_mm`.
- **Rosca:** com `--eixo`, as faces planas das pontas não entram na folga típica. Não precisa mais cortar as pontas da contraparte. Achar a fase continua sendo daqui.
- **Aperto:** folga negativa dentro da faixa não é mais recusada pelo volume.
- **Parede:** peça fina de poucos triângulos agora é acusada. Uma peça que passava pode ganhar aviso.
- **Código de saída:** 0 passa, 1 não passa, 2 erro de uso ou de configuração. Quem trata 1 como erro precisa mudar.
