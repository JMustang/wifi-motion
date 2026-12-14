use std::time::Duration;

/// Uma medição de sinal em um instante.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// Tempo decorrido desde o início da captura.
    pub timestamp: Duration,
    /// Potência do sinal recebido, em dBm (ex.: -55.0).
    pub rssi_dbm: f64,
}

/// Qualquer coisa que produza amostras de sinal:
/// simulador, placa WiFi real, ESP32...
pub trait SignalSource {
    /// Devolve a próxima amostra, ou `None` se a fonte terminou.
    fn next_sample(&mut self) -> Option<Sample>;
}
