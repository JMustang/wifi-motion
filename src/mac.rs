use std::process::Command;
use std::time::Instant;

use crate::signal::{Sample, SignalSource, SourceError};

/// Lê o RSSI da conexão WiFi atual no macOS via `system_profiler`.
pub struct MacWifiSource {
    start: Instant,
}

impl MacWifiSource {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Default for MacWifiSource {
    fn default() -> Self {
        Self::new()
    }
}

impl SignalSource for MacWifiSource {
    fn next_sample(&mut self) -> Result<Option<Sample>, SourceError> {
        let output = Command::new("system_profiler")
            .arg("SPAirPortDataType")
            .output()
            .map_err(|source| SourceError::Command {
                command: "system_profiler",
                source,
            })?;

        if !output.status.success() {
            return Err(SourceError::CommandFailed(output.status.to_string()));
        }

        let text = String::from_utf8_lossy(&output.stdout);
        let rssi_dbm = parse_rssi(&text)?;

        Ok(Some(Sample {
            timestamp: self.start.elapsed(),
            rssi_dbm,
        }))
    }
}

/// Extrai o RSSI (em dBm) da rede atual a partir da saída do `system_profiler`.
///
/// Procura a primeira linha `Signal / Noise: -45 dBm / -87 dBm`
/// depois de `Current Network Information`.
pub fn parse_rssi(output: &str) -> Result<f64, SourceError> {
    let line = output
        .lines()
        .skip_while(|l| !l.contains("Current Network Information"))
        .find(|l| l.contains("Signal / Noise:"))
        .ok_or(SourceError::RssiNotFound)?;

    let (_, rest) = line
        .split_once("Signal / Noise:")
        .ok_or(SourceError::RssiNotFound)?;

    // rest = " -45 dBm / -87 dBm": o sinal vem antes da barra.
    let signal = rest.split('/').next().unwrap_or("").trim();
    let number = signal.trim_end_matches("dBm").trim();

    number
        .parse::<f64>()
        .map_err(|_| SourceError::InvalidRssi(signal.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_OUTPUT: &str = "\
Wi-Fi:
      Interfaces:
        en1:
          Status: Connected
          Current Network Information:
            MinhaRede:
              PHY Mode: 802.11ac
              Channel: 149 (5GHz, 80MHz)
              Signal / Noise: -45 dBm / -87 dBm
          Other Local Wi-Fi Networks:
            Vizinha:
              PHY Mode: 802.11n
              Signal / Noise: -80 dBm / -90 dBm
";

    #[test]
    fn parses_current_network_not_neighbours() {
        assert_eq!(parse_rssi(SAMPLE_OUTPUT).unwrap(), -45.0);
    }

    #[test]
    fn missing_signal_line_is_an_error() {
        let out = "Wi-Fi:\n  Status: Off\n";
        assert!(matches!(parse_rssi(out), Err(SourceError::RssiNotFound)));
    }

    #[test]
    fn garbage_value_is_an_error() {
        let out = "Current Network Information:\n  Signal / Noise: abc dBm / -87 dBm\n";
        assert!(matches!(parse_rssi(out), Err(SourceError::InvalidRssi(_))));
    }
}
