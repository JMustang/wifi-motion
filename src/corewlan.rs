use std::thread;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2_core_wlan::CWWiFiClient;

use crate::signal::{Sample, SignalSource, SourceError};

/// Lê o RSSI da interface WiFi via CoreWLAN (API nativa da Apple).
pub struct CoreWlanSource {
    client: Retained<CWWiFiClient>,
    start: Instant,
    interval: Duration,
}

impl CoreWlanSource {
    /// `interval`: pausa entre leituras.
    pub fn new(interval: Duration) -> Self {
        Self {
            client: unsafe { CWWiFiClient::sharedWiFiClient() },
            start: Instant::now(),
            interval,
        }
    }
}

impl SignalSource for CoreWlanSource {
    fn next_sample(&mut self) -> Result<Option<Sample>, SourceError> {
        thread::sleep(self.interval);

        let interface = unsafe { self.client.interface() }.ok_or(SourceError::NoInterface)?;
        let rssi = unsafe { interface.rssiValue() };

        // 0 dBm é o que o sistema devolve quando não há associação WiFi.
        if rssi == 0 {
            return Err(SourceError::RssiNotFound);
        }

        Ok(Some(Sample {
            timestamp: self.start.elapsed(),
            rssi_dbm: rssi as f64,
        }))
    }
}
