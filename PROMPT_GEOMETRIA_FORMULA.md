# Prompt para o projeto de geometria: peça nova por fórmula

Segundo prompt, depois do `PROMPT_GEOMETRIA.md`. Só serve com uma versão publicada que tenha a etapa 8B: a `v0.8.0` ainda não tem. Troque `VERSAO` e `SOMA` pelos da página de versões e cole o que está abaixo da linha numa conversa aberta na pasta do projeto de geometria.

---

O motor `mixer` agora guarda peça por fórmula: formas, medidas com nome e contas. Quero que uma peça **nova** possa nascer nele. As que já existem continuam no `build123d`.

## O que não muda
- Nenhuma peça já entregue é refeita, movida ou apagada, nem os scripts dela.
- Medidas (`medidas.json`), STEP, regras de `modelos/CLAUDE.md` e travas continuam valendo.
- Não envie modelo para serviço nenhum e não altere o projeto `mixer-model`.
- Defeito do motor não se compensa aqui: anote com os números e me mostre.

## 1. Baixar
```bash
cd ferramentas/mixer
curl -fLO https://github.com/AndrArajo/mixer-model/releases/download/VERSAO/mixer-VERSAO-linux-x86_64.tar.gz
echo "SOMA  mixer-VERSAO-linux-x86_64.tar.gz" | sha256sum -c -
tar -xzf mixer-VERSAO-linux-x86_64.tar.gz && ./mixer --version && ./mixer ref construir
```
Se a soma não bater, ou se `ref construir` não existir, pare e me avise.

## 2. Quando a peça nova nasce no motor
| Peça | Onde |
|---|---|
| Caixa, cilindro, furo, cone, esfera, anel, tubo, texto, rosca | motor |
| Contorno de linhas, arcos e furos: esticado, inclinado, girado ou ligando dois | motor |
| Canto ou chanfro da própria forma | motor |
| Arredondar aresta depois de unir, casca, contorno puxado por um caminho, STEP | `build123d` |

Na dúvida, pergunte antes de começar. A mesma peça não fica nos dois.

## 3. Como se escreve
```
construir peca=suporte forma=cilindro diametro=60 altura=4
construir peca=suporte parte=pinos forma=cilindro diametro=5 altura=4 x=20 z=4 vezes=3
construir peca=suporte parte=furo forma=furo diametro="tubo + 2 * folga(deslizante)" altura=4 medidas={"tubo": 4}
trocar peca=suporte medida=diametro valor=70
simular trocar medida=diametro valor=70
```
- `folga(TIPO)` vem de `mixer/encaixes.json` e do perfil. Não escreva a folga à mão.
- Medida de encaixe leva a origem: `{"valor": 25.5, "fonte": "pesquisa", "encaixe": true}`. Sem confirmar, `exportar` recusa. Depois de medir na peça de verdade, `trocar medida=NOME valor=N confirmar=NOME`.
- As medidas de `medidas.json` continuam a fonte: passe o valor e a origem de lá.
- O triângulo se afasta até 0,01 mm da fórmula, sempre para o lado da folga: furo nunca menor, eixo nunca maior.
- O texto fica centrado pela letra desenhada. O `build123d` centra pelos pontos de controle da curva, e a posição dele difere até 0,1 mm.

## 4. Prova, antes de usar em peça de verdade
1. Escolha uma peça já entregue e simples, e refaça por fórmula numa **cópia temporária**.
2. Compare com o STL entregue. Tem de ficar a até 0,02 mm. Aqui, três peças ficaram entre 0,016 e 0,019 mm.
3. Troque uma medida com um pedido só e rode `pecas-conferir` e `exportar`.

No fim, me mostre: a peça, a distância até o STL, o que não deu para escrever e o que não foi testado. Só depois eu digo em que peça nova usar.
