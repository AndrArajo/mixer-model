# Notas de versão

## 0.8.0

**Medidas que mudaram**
- Parede: também é medida dentro das faces, com erro de até 0,02 mm em qualquer triangulação. Peça fina de
  poucos triângulos, que passava, agora é acusada.
- Rosca (tipo com `mede: faces`) com `--eixo`: as faces perpendiculares ao eixo não contam na folga. A folga
  menor continua olhando os filetes até a ponta. Sem `--eixo`, nada muda.
- Alcance da folga: a maior folga aceita pelo tipo e mais 0,5 mm (`encaixes.conferir.alem_mm`). Antes era 1,5 mm
  para todos. Quem escreve `encaixes.conferir.alcance_mm` continua obedecido, e cada tipo pode ter o seu
  `alcance_mm`.
- Aperto: se a faixa aceita folga negativa e a menor está nela, o volume do próprio aperto não recusa.
- Peça pequena que assenta inteira na mesa não é mais recusada: vira aviso, com brim como saída.

**Novo**
- `analisar`: parte da área abaixo da parede mínima e da recomendada. Nas regras, são as medidas
  `parede_abaixo_do_minimo_pct` e `parede_abaixo_do_recomendado_pct`.
- `engrossar` funciona em chapa de poucos triângulos.
- `pecas-conferir --json` grava o arquivo também quando não há peças perto, com esse motivo.
- `--opcao=valor` em todas as opções e `--help` em cada comando.

**Atenção para quem usa em programa**
- Código de saída, em todos os comandos: 0 passa, 1 não passa, 2 erro de uso ou de configuração. Antes, muitos
  erros de uso saíam com 1.
- Na biblioteca, `Espera::eixo` virou `Option`: `None` é "ninguém disse". Valem Z e a conta de antes.
- Nenhum comando nem campo de JSON saiu.
