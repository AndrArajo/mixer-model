# Prompt para o projeto de geometria: 0.8.2

Cole o que está abaixo da linha numa conversa aberta na pasta do projeto de geometria. Só serve depois de a `v0.8.2` estar publicada.

---

Atualize o motor `mixer` deste projeto da 0.8.1 para a 0.8.2. Ela traz os itens de `ferramentas/pedido_mixer_formula.md`.

## O que não muda
- Nenhuma peça já entregue é refeita, movida ou apagada, nem os scripts dela. Use cópias temporárias.
- `medidas.json`, STEP, `modelos/CLAUDE.md`, as travas, `--motor python` e a configuração em `mixer/` ficam como estão.
- Não envie modelo para serviço nenhum e não altere o projeto `mixer-model`. Defeito do motor não se compensa aqui: anote com os números e me mostre.

## 1. Trocar
```bash
cd ferramentas/mixer
cp mixer mixer-0.8.1
curl -fLO https://github.com/AndrArajo/mixer-model/releases/download/v0.8.2/mixer-v0.8.2-linux-x86_64.tar.gz
echo "7fbf387d39f9ae9ab60ee49f10386974c1fa779820cdd4d94de02e577bb3a6a8  mixer-v0.8.2-linux-x86_64.tar.gz" | sha256sum -c -
tar -xzf mixer-v0.8.2-linux-x86_64.tar.gz && ./mixer --version
```
Se a soma não bater, pare. Rode as versões entregues com o motor antigo e o novo: os vereditos têm de ser os mesmos.

## 2. O que mudou no uso
```
mixer novo --nome suporte --perfil geo_petg
construir peca=suporte forma=cilindro diametro="aro + 6" altura=4 medidas={"aro": {"valor": 25.5, "fonte": "foto", "encaixe": true}}
construir peca=suporte parte=boca forma=furo diametro="aro + 2 * folga(atrito)"
construir peca=suporte parte=aba forma=caixa largura=18 fundo=9 altura=2 y=-19
construir peca=suporte parte=numero forma=texto faz=tirar texto="{aro:.1f}" altura_letra=5 espessura=0.6 y=-19 z=1.5
construir peca=aro_real contraparte_de=suporte forma=cilindro diametro=aro altura=4
trocar peca=suporte medida=aro valor=26.2
```
- Não use mais o cubo de 1 mm, nem refaça a contraparte por fora: `trocar` muda a peça, o número gravado e a contraparte.
- No `pedido.json`, `{"trabalho": "PASTA", "peca": "NOME"}` entra no lugar de `{"stl": ...}` em peça, contraparte e zona livre.
- Furo sem `altura` atravessa. Em `passos` valem `largura`, `fundo`, `topo`, `x`, `vezes`.
- `altura` do texto continua sendo o corpo da fonte; `altura_letra` é a altura do que se vê. `{aro:.1f}` arredonda a metade para cima: 31.25 dá 31.3, e o Python dá 31.2.
- Rosca contra rosca: na contraparte, ponha a rosca a um número inteiro de passos da rosca da peça, e deixe `chanfro` na boca.
- Peça fina, pedaço solto e furo que afina a parede são recusados igual num pedido só e em passos. De propósito: `aceitando parede "por quê"`.
- Peça por fórmula com rosca: `analisar trabalhos/NOME/vNN.mixer` (pelo arquivo, e não pelo nome), `problemas NOME` e `exportar NOME` já medem a parede sem o fio (com a regra `..._fora_da_rosca_pct`). Não precisa mais de `--forcar` por causa dele. STL solto continua contando o fio.
- `aceitando parede` agora libera o `exportar NOME` para aquela parede.

## 3. Prova
Refaça por fórmula, numa cópia, uma peça simples já entregue, com a contraparte. Tem de ficar a até 0,02 mm do STL (fora do fio da rosca). Troque uma medida e rode `conferir-projeto`.

No fim, me mostre: a tabela de vereditos, a distância até o STL, o que não deu para escrever e o que não foi testado.
