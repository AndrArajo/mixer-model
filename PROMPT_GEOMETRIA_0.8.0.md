Atualize o motor mixer deste projeto da 0.7.0 para a 0.8.0 e tire as compensações que deixaram de ser necessárias. Os sete problemas da parte A do nosso pedido foram corrigidos.

Regras:
- Não altere peças já entregues nem versões em `modelos/trabalho`: para comparar, trabalhe em cópias temporárias.
- Não mude as tolerâncias de `perfis.json` nem de `mixer/`. Mantenha `--motor python` funcionando.
- Não envie modelo para serviço nenhum e não altere o projeto `mixer-model`.
- Defeito do motor não se compensa aqui: anote com os números e me mostre.

1. Antes de trocar, rode com a 0.7.0 o `geo autoteste` e o `validar` das versões que estão em `ferramentas/comparacao_motor_mixer.md`. Guarde veredito, folgas, parede e avisos: é o "antes". Guarde também o programa antigo, para poder voltar:

```bash
cd ferramentas/mixer
cp mixer mixer-0.7.0
curl -fLO https://github.com/AndrArajo/mixer-model/releases/download/v0.8.0/mixer-v0.8.0-linux-x86_64.tar.gz
echo "56afe8268932c0cfbf38635f96d52b8c87f3482c385e59f93e7c2dc3f4ae4946  mixer-v0.8.0-linux-x86_64.tar.gz" | sha256sum -c -
tar -xzf mixer-v0.8.0-linux-x86_64.tar.gz && ./mixer --version
```

Se a soma não bater, pare.

2. Em `ferramentas/py/motor_mixer.py`, faça primeiro este ajuste, que é obrigatório:
- **"Sem peças perto" agora grava o JSON.** Antes não havia arquivo, e `conferir_par` devolvia `None`. Agora vem um item com folgas nulas e o motivo "não há duas peças perto uma da outra para conferir". Sem o ajuste, um encaixe `livre` sem contato passa de aviso a bloqueador. Em `conferir_par`, devolva `None` quando algum motivo começar com `SEM_PAR`. `zona_livre` não muda: longe continua saindo com 0 e sem motivo.
- **Código de saída:** 0 passa, 1 não passa, 2 erro de uso ou de configuração. Continue aceitando só 0 e 1 como resposta de medida; 2 tem de parar com a mensagem do motor.

3. Depois tire as compensações, uma por vez, comparando com o "antes" a cada uma:
- **Alcance:** tire o `--ajustar encaixes.conferir.alcance_mm=...`. O padrão do motor já é a faixa máxima + 0,5 mm, inclusive quando a faixa vem por `--ajustar encaixes.tipos.TIPO`.
- **Pontas da rosca:** tire `_sem_pontas` e a segunda medição. No lugar, passe `--eixo X,Y,Z` ao `pecas-conferir`, sempre que o tipo for rosca. Sem o eixo o motor mede como antes. Com um valor negativo, use `--eixo=-1,0,0`.
- **Aperto:** tire o `--ajustar encaixes.conferir.cruza_max_mm3=1000`. Com a folga dentro da faixa, o volume do próprio aperto não recusa mais; volume que o aperto não explica, como um pino que passa do fundo do furo, continua recusado. Por isso, no julgamento do volume em `avaliar_encaixe`, não descarte mais o motivo "as peças dividem" quando a faixa aceita aperto.
- **Mesa:** tire o `--ajustar ...area_contato_min_mm2` de `_abrir`. Contato abaixo de 80 mm² agora é aviso de brim. Se `CONTATO_MINIMO_MM2` e o rebaixamento de `mesa_errada` em `analisar` ficarem sem uso, tire também.

4. Continua em Python, não tire:
- a busca da fase da rosca (`_centrar_fase`), os fios engajados e os painéis;
- "livre" e "apoio" frouxos como aviso;
- as regras de parede de 0,5% abaixo de 0,8 mm e 1% abaixo de 1,2 mm, que não contam a rosca. O motor agora informa a parte da ÁREA em `parede.area_abaixo_do_minimo_pct` e `parede.area_abaixo_do_recomendado_pct`, mas ele conta a rosca. Mostre os dois números lado a lado, sem trocar a regra.

5. Confira e me mostre uma tabela de antes e depois:
- **Rosca M52 da `akaso_brave7_lupa`:** v10 e v11 com folga típica perto de 0,10 mm. **Baioneta da câmera:** 0,20 mm. As duas passam.
- **Calço de 1,0 mm:** a parede tem de sair 1,00, e não 1,40.
- **Parede:** peça fina que passava pode ganhar aviso ou impedimento. Diga qual peça, onde e se é parede fina de verdade; não esconda nem mude a regra.
- **`ptfe_k2_pinca` v06 a v11:** 9 encaixes ficam no limite exato da faixa: 6 de apoio, com -0,00 contra o mínimo 0, e 3 de rosca, com 0,075 contra 0,08. O Python os aceita por uma pequena tolerância (`EN.SLACK`); o motor recusa. Não mude: me mostre e pergunte.
- **As 125 zonas livres:** ainda não foram comparadas entre o Python e o motor. Compare todas.
- Um encaixe `livre` sem contato continua aviso; um pino de atrito com folga -0,04 passa, e um com -0,10 é recusado.

6. Atualize os textos: a versão em `modelos/CLAUDE.md`, os trechos de `referencia-cli.md` e de `comparacao_motor_mixer.md` que falam das compensações, e as mensagens do código. Rode o `geo autoteste` inteiro.

Se algum veredito mudar sem explicação, volte para o `mixer-0.7.0` e me mostre. No fim, diga: compensações tiradas, tabela de antes e depois, vereditos que mudaram e por quê, linhas de código que saíram, e o que não foi testado.
