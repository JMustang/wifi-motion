use std::io;
use std::time::Duration;

use thiserror::Error;

/// Uma medição de sinal em um instante.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// Tempo decorrido desde o início da captura.
    pub timestamp: Duration,
    /// Potência do sinal recebido, em dBm (ex.: -55.0).
    pub rssi_dbm: f64,
}

/// Tudo que pode dar errado ao obter uma amostra.
#[derive(Debug, Error)]
pub enum SourceError {
    #[error("falha ao executar `{command}`: {source}")]
    Command {
        command: &'static str,
        #[source]
        source: io::Error,
    },

    #[error("o comando terminou com erro ({0})")]
    CommandFailed(String),

    #[error("nenhuma interface WiFi encontrada")]
    NoInterface,

    #[error("erro de I/O: {0}")]
    Io(#[from] io::Error),

    #[error("linha {line} do CSV inválida: {reason}")]
    InvalidCsv { line: usize, reason: String },

    #[error("RSSI não encontrado na saída (o WiFi está conectado?)")]
    RssiNotFound,

    #[error("valor de RSSI inválido: {0:?}")]
    InvalidRssi(String),
}

/// Qualquer coisa que produza amostras de sinal:
/// simulador, placa WiFi real, ESP32...
pub trait SignalSource {
    /// - `Ok(Some(s))`: veio uma amostra.
    /// - `Ok(None)`: a fonte terminou normalmente.
    /// - `Err(e)`: algo deu errado.
    fn next_sample(&mut self) -> Result<Option<Sample>, SourceError>;
}
