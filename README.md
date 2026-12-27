# wifi-motion

![wifimotion](wifi-Motion.png)

Detecção de movimentos usando variações no sinal Wi-Fi (RSSI).

Este projeto é uma prova de conceito escrita em Rust. Ele coleta o RSSI da
rede Wi-Fi, mantém uma janela deslizante de amostras e classifica o estado
como parado ou em movimento com base em características desse sinal.

> Status: em desenvolvimento.

## Funcionalidades

- Leitura do RSSI em tempo real pelo CoreWLAN do macOS.
- Alternativa baseada em `system_profiler` para o modo profiler.
- Simulação local para experimentar sem hardware ou conexão Wi-Fi.
- Reprodução de capturas gravadas em CSV.
- Gravação simples e gravação guiada com rótulos.
- Detecção por variância, amplitude (range) ou mudanças consecutivas.
- Avaliação de parâmetros e varredura de combinações sobre dados rotulados.

## Como funciona

O fluxo básico é:

1. Uma fonte produz amostras com timestamp e RSSI em dBm.
2. O detector mantém uma janela com o número configurado de amostras.
3. Uma característica é calculada sobre a janela:
   - `variance`: variância populacional;
   - `range`: diferença entre o maior e o menor RSSI;
   - `changes`: quantidade de mudanças entre amostras consecutivas.
4. Se o valor calculado ultrapassar o limiar configurado, a amostra atual é
   apresentada como movimento.

No modo `--live`, o detector usa uma janela de 25 amostras com limiar 1,0 para
variância. A simulação padrão usa uma janela de 20 amostras e limiar 2,5.
Os padrões dos outros modos podem variar; consulte `src/main.rs`.

## Requisitos

- macOS para os modos que usam APIs ou ferramentas nativas do sistema.
- Rust e Cargo instalados.
- Uma conexão Wi-Fi ativa para os modos `--live` e `--record`.
- Permissões necessárias do macOS para que o aplicativo possa acessar as
  informações da interface Wi-Fi.

Os modos de simulação e replay não dependem do CoreWLAN.

## Instalação e execução

Na raiz do projeto:

```sh
cargo build
```

Execute a simulação padrão:

```sh
cargo run
```

A simulação usa uma semente fixa e gera movimento entre 20 e 40 segundos.

### Monitoramento ao vivo

```sh
cargo run -- --live
```

Faz leituras do CoreWLAN a cada 200 ms e imprime o RSSI e o estado detectado.

### Gravação simples

```sh
cargo run -- --record data/captura.csv
```

O arquivo CSV começa com `timestamp_s,rssi_dbm,label` e recebe amostras sem
rótulo. Interrompa com `Ctrl+C`.

### Gravação guiada

```sh
cargo run -- --guided data/captura_rotulada.csv
```

O protocolo padrão dura 120 segundos e alterna quatro fases de 30 segundos:

1. parado;
2. andando;
3. parado;
4. andando.

O terminal mostra a instrução de cada fase e grava os rótulos no CSV.

### Replay

```sh
cargo run -- --replay data/session1.csv
```

O replay usa os timestamps do CSV e executa a detecção sobre as amostras.

### Avaliação de uma configuração

```sh
cargo run -- --eval data/session1.csv [janela] [limiar] [feature]
```

Exemplo:

```sh
cargo run -- --eval data/session1.csv 25 1.0 variance
```

Os valores padrão são janela `25`, limiar `1.0` e feature `variance`. As
features aceitas são `variance`, `range` e `changes`.

A avaliação mostra verdadeiros positivos, falsos positivos, verdadeiros
negativos, falsos negativos, recall e taxa de falsos alarmes. Amostras a menos
de 3 segundos de uma troca de fase são ignoradas pela proteção de avaliação.

### Varredura de parâmetros

```sh
cargo run -- --sweep data/session1.csv
```

Testa combinações de características, janelas e limiares para ajudar a
comparar configurações.

### Profiler

```sh
cargo run -- --profiler
```

Neste modo o RSSI é obtido por `system_profiler` e analisado com uma janela de
10 amostras e limiar 2,5.

## Formato CSV

O formato atual é:

```text
timestamp_s,rssi_dbm,label
0.200,-55,motion
```

Os rótulos esperados pela avaliação são definidos pelo projeto:

- `still`: parado;
- `motion`: movimento;
- campo vazio: sem rótulo.

O leitor também aceita o formato legado sem coluna de rótulo.

O diretório `data/` contém sessões de exemplo.

## Estrutura do projeto

- `src/main.rs`: interface de linha de comando e modos de execução.
- `src/corewlan.rs`: fonte de RSSI pelo CoreWLAN.
- `src/mac.rs`: fonte de RSSI por `system_profiler`.
- `src/sim.rs`: fonte simulada.
- `src/signal.rs`: amostras, fontes e tipos de rótulo.
- `src/detector.rs`: janela deslizante e características.
- `src/csv.rs`: gravação, leitura e replay de CSV.
- `src/eval.rs`: métricas de avaliação.
- `src/protocol.rs`: protocolo de gravação guiada.

## Limitações

O RSSI é um sinal variável e pode ser afetado por distância, obstáculos,
interferência, qualidade da rede e movimento do próprio dispositivo. Os
limiares e resultados deste projeto são experimentais e não devem ser tratados
como uma solução robusta de presença ou detecção de movimento.

No macOS, o RSSI pode ser indisponível quando não há uma rede associada ou
quando a interface não pode ser acessada.

## Testes

Execute a suíte disponível com:

```sh
cargo test
```
