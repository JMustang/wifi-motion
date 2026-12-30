# Experimentos

Registro das gravações e dos resultados do projeto, na ordem em que aconteceram.
Os números vêm de `cargo run -- --sweep <arquivo>` e `--eval`.

> **Legenda:** itens marcados com **(preencher)** são informações que não foram
> registradas na hora. Complete-os de memória ou deixe como "não registrado".

## Ambiente

| Item | Valor |
|---|---|
| Máquina | Mac mini (não dá para mover; a distância ao roteador é sempre a mesma) |
| Interface WiFi | `en1` |
| Rede | 5 GHz, canal 149 (80 MHz), 802.11ac, WPA2 |
| Posição | Mac e roteador na mesma sala |
| RSSI típico | -41 a -45 dBm (sinal muito forte) |
| Ruído (noise) | -87 a -88 dBm |

## Fontes de dados testadas

| Fonte | Tempo por leitura | Veredito |
|---|---|---|
| `system_profiler SPAirPortDataType` | ~10 s | Inviável: varre as redes vizinhas a cada chamada |
| `wdutil info` | ~1 s, exige `sudo` | Descartada |
| **CoreWLAN** (`CoreWlanSource`) | ~0,2 s (~4,8 Hz) | **Adotada.** Compilou de primeira |

A estimativa inicial para o `system_profiler` era de 1 a 3 s. A medição deu ~10 s.

## Protocolo de gravação

Gravação guiada (`--guided`), 120 s, rótulo escrito pelo programa no CSV:

| Tempo | Fase | Rótulo |
|---|---|---|
| 0 a 30 s | Parado | `still` |
| 30 a 60 s | Andando | `motion` |
| 60 a 90 s | Parado | `still` |
| 90 a 120 s | Andando | `motion` |

Avaliação: amostras a menos de 3 s de uma troca de fase são ignoradas (`GUARD`).

- **Recall** = TP / (TP + FN): dos movimentos reais, quantos o detector pegou.
- **Falso alarme** = FP / (FP + TN): dos momentos parados, quantas vezes disparou.

## Sessões

| Sessão | Arquivo | Ventilador | Rótulos | O que foi feito |
|---|---|---|---|---|
| 1 | `session1.csv` | **ligado** | não (formato v1) | Protocolo seguido manualmente, com cronômetro |
| 2 | `session2.csv` | **ligado** | sim | Gravação guiada, mesma posição da sessão 1 |
| 3 | `session3.csv` | desligado | sim | Posição: **(preencher)**. RSSI inicial -44 dBm |
| 4 | `session4.csv` | desligado | sim | Corpo **em cima da linha** Mac-roteador nas fases de movimento |
| 5 | `session5.csv` | desligado | sim | Pulando em **outro quarto**, fora da linha direta |
| 6 | (não gravada) | desligado | sim | Planejada: mesma posição da sessão 4, para teste cego |

RSSI médio por sessão: sessões 1 e 2 em -42 a -45 dBm. Sessão 4: -44,2 dBm.
Sessões 3 e 5: **(preencher com `head -5`)**; a sessão 3 começa em -44 dBm.

### Sessão 1: o primeiro sinal de alerta

Com variância, janela 25 e limiar 1,0:

- O detector marcou `MOVIMENTO` com o usuário **parado** (por volta de 5-7 s, 15,8-19,4 s, 27,6-31,1 s e 80,9-85 s). O usuário confirmou que estava imóvel.
- Nas fases de caminhada (30 a 60 s), a variância ficou em 0,1 a 0,5, igual ao repouso.
- O RSSI muda em **degraus de ~3 dB** (-42 para -45 e de volta). A variância máxima se repete em 2,2/2,3, que é o teto matemático de um degrau de 3 dB numa janela de 25 amostras (3² × 0,5 × 0,5 = 2,25). O detector estava medindo degraus, não movimento.

Hipótese inicial: ajuste de driver ou roteador. Hipótese melhor, depois de saber do ventilador: **o ventilador** perturbando o ambiente.

### Sessão 2: variância com ventilador ligado

Nenhuma linha boa. Recall e falso alarme sobem juntos:

| Janela | Limiar | Recall | Falso alarme |
|---|---|---|---|
| 40 | 0,3 | 48% | 71% |
| 40 | 1,0 | 38% | 57% |
| 25 | 0,5 | 29% | 48% |
| 25 | 2,0 | 12% | 21% |

Um detector que sorteasse teria recall ≈ falso alarme. Estes resultados estão no mesmo patamar, ou pior.

### Sessões 3 a 5: ventilador desligado, variância

Falso alarme **0% em todas as linhas**: sem ventilador, o repouso fica limpo.

| Sessão | Melhor recall (falso alarme 0%) | Linha |
|---|---|---|
| 3 | 13% | janela 25, limiar 0,3 |
| 4 (na linha direta) | **30%** | janela 40, limiar 0,3 |
| 5 (outro quarto) | 11% | janela 40, limiar 0,3 |

Padrão esperado pela física: quanto mais longe da linha direta, menos o corpo afeta o sinal. Mas a diferença entre 3 e 5 é pequena demais para concluir qualquer coisa.

### Sessão 3: RSSI quase congelado

`awk` contando leituras iguais à anterior: **503 de 579 (87%)**.
Isso tem duas explicações possíveis que o comando não separa: o driver atualiza raramente, ou o sinal está realmente estável e, sendo inteiro, repete.

### Sessão 4: distribuição dos valores

579 amostras, só 4 valores distintos:

| RSSI (dBm) | Leituras | em `still` | em `motion` |
|---|---|---|---|
| -43 | 18 | 0 | 18 |
| -44 | 406 | 218 | 188 |
| -45 | 153 | 71 | 82 |
| -46 | 2 | 0 | 2 |

- Média em `still`: -44,25. Média em `motion`: -44,23. **O movimento não desloca o nível médio.**
- Variância global: ~0,19 em `still` e ~0,32 em `motion`.
- Só em `motion` aparecem -43 e -46 (20 amostras, 7% da fase).
- Dentro de uma janela de 5 s o sinal é quase sempre constante, então a variância é quase sempre 0. O limite está na **resolução do dado**, não no limiar.

## Capítulo 4a: outras características além da variância

Mesmas sessões, três características da janela: `variance`, `range` (máximo menos mínimo) e `changes` (número de trocas de valor).

### Sessão 4 (ventilador desligado)

| Característica | Janela | Limiar | Recall | Falso alarme |
|---|---|---|---|---|
| variance | 40 | 0,3 | 30% | 0% |
| range | 25 | 1,0 | 51% | 0% |
| range | 40 | 1,0 | 58% | 6% |
| changes | 10 | 1,0 | 58% | 7% |
| changes | 25 | 2,0 | 90% | 15% |
| changes | 25 | 4,0 | 44% | 7% |
| changes | 40 | 4,0 | 89% | 25% |

`range` e `changes` são bem mais sensíveis que a variância quando o sinal quase não varia.

### Sessão 2 (ventilador ligado): teste de estresse

| Característica | Janela | Limiar | Recall | Falso alarme |
|---|---|---|---|---|
| changes | 25 | 2,0 | 83% | 38% |
| changes | 10 | 2,0 | 21% | 10% |
| range | 25 | 1,0 | 30% | 49% |

Nenhuma linha chega a 50% de recall com falso alarme abaixo de 15%. O ventilador é movimento real na sala, e nenhuma dessas medidas o separa do movimento humano.

`changes` com limiar 0 dá recall 100% e falso alarme 35% (janela 25, sessão 4): mesmo parado, o RSSI troca de valor de vez em quando. O limiar precisa ficar acima dessa deriva normal, e é isso que a calibração (capítulo 4b) faz.

## Limitações conhecidas

1. **Os parâmetros foram escolhidos nos mesmos dados em que foram avaliados.** O desempenho da sessão 4 está superestimado. A validação honesta é calibrar numa sessão e testar noutra (`--cross`).
2. **A avaliação penaliza janelas longas.** A guarda é de 3 s, mas a janela 25 cobre 5 s e a janela 40 cobre 8 s. Logo após uma troca de fase, a janela ainda contém a fase anterior, e o detector dispara por movimento que de fato aconteceu. Isso é contado como falso alarme. Será corrigido no capítulo 4c.
3. **O gabarito tem ruído.** Nas fases `motion` pode haver segundos de imobilidade, contados como falso negativo mesmo que o detector acerte.
4. **Uma gravação de ~2 minutos por cenário**, com ~246 amostras de movimento. Os percentuais têm margem de erro grande.
5. **A hipótese de que o driver suaviza o RSSI não foi medida.** É uma explicação plausível para o sinal quase constante, mas não está testada.
6. **As conclusões valem para este Mac, esta sala, esta distância.** Não são uma afirmação sobre RSSI em geral.

## Erros e correções ao longo do caminho

Registrar isso faz parte do método.

- O limiar de 1,0 foi escolhido olhando uma gravação curta (capítulo 3c). Os dados posteriores mostraram que ele dispara com um único degrau de 3 dB.
- A sessão 3 foi chamada de "Mac longe" antes de se ver o RSSI. Ela ficou em -44 dBm, o mesmo nível das sessões 1 e 2.
- A explicação inicial para os degraus (ajuste do driver) foi revista quando se soube que o ventilador estava ligado.
- A estimativa de 1 a 3 s por leitura do `system_profiler` estava errada (~10 s).

## Pendências

- [ ] Preencher a posição da sessão 3 e o RSSI médio das sessões 3 e 5.
- [ ] Gravar a **sessão 6** (ventilador desligado, mesma posição da sessão 4) como teste cego.
- [ ] Rodar `--cross` e registrar os resultados (capítulo 4b).
- [ ] Corrigir a avaliação para respeitar o atraso da janela (capítulo 4c).
- [ ] Testar RSSI com o Mac a uma distância maior do roteador, se for possível, ou com um ESP32 (CSI).

## Como reproduzir

```bash
cargo run -- --guided data/sessionN.csv      # grava com protocolo e rótulos
cargo run -- --sweep data/sessionN.csv       # tabela de características, janelas e limiares
cargo run -- --eval data/sessionN.csv 25 2 changes
cargo run -- --calibrate data/session4.csv 25 changes 0
cargo run -- --cross 0 data/session4.csv data/session6.csv data/session5.csv
```

## Capítulo 4b: calibração e validação cruzada

Calibração: limiar = maior score observado em janelas inteiramente em repouso
(fora da faixa de guarda) na sessão 4. Resultado para `changes`, janela 25: limiar 6,0
(198 janelas de repouso). Teste em sessões que não participaram da calibração.

**Session6** (ventilador desligado, mesma posição da sessão 4). O ventilador
estava ligado nos primeiros segundos da gravação **(preencher: quantos?)**.

| Configuração | Sessão 4 (controle) | Sessão 6 (cega) | Sessão 5 | Sessão 2 (ventilador) |
|---|---|---|---|---|
| range, janela 25 | 51% / 0% | 15% / 0% | 32% / 0% | 30% / 49% |
| range, janela 40 | 58% / 6% | 21% / 0% | 47% / 0% | 48% / 72% |
| changes, janela 25 | 14% / 0% | 8% / 0% | 5% / 0% | 10% / 5% |
| changes, janela 40 | 35% / 0% | 29% / 0% | 6% / 0% | 28% / 17% |
| variance, janela 40 | 33% / 0% | 18% / 0% | 15% / 0% | 48% / 71% |

(recall / falso alarme)

Achados:
- Falso alarme 0% em todas as linhas das sessões 5 e 6: a calibração generaliza nesse aspecto.
- O recall em dados novos fica em 15% a 30%, bem abaixo das melhores linhas do `--sweep` (que escolhiam parâmetros nos próprios dados).
- A comparação entre geometrias (sessões 3, 4 e 5) não se sustenta: o `range` janela 40 pegou 47% na sessão 5 (outro quarto, pulando) e 21% na sessão 6 (na linha direta). A variação entre gravações é do tamanho do efeito medido.
- Na sessão 4, o `range` janela 40 teve 13 falsos alarmes mesmo calibrado nela: são janelas logo após uma fase de movimento (atraso da janela), contadas como erro pela avaliação atual.
- Com ventilador (sessão 2), `changes` janela 25 manteve 5% de falso alarme; `variance` e `range` ficaram entre 49% e 72%. Hipótese: um degrau de 3 dB conta como uma troca, mas dispara variância e `range` por inteiro. Não testada.