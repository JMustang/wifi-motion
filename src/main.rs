use std::time::Duration;

use wifi_motion::detector::MotionDetector;
use wifi_motion::mac::MacWifiSource;
use wifi_motion::signal::{SignalSource, SourceError};
use wifi_motion::sim::SimulatedSource;

fn run(mut source: impl SignalSource, mut detector: MotionDetector) -> Result<(), SourceError> {
    while let Some(sample) = source.next_sample()? {
        let status = match detector.push(&sample) {
            None => "aquecendo...".to_string(),
            Some(d) if d.moving => format!("MOVIMENTO (var {:.1})", d.variance),
            Some(d) => format!("parado (var {:.1})", d.variance),
        };
        println!(
            "{:>6.1}s  {:>5.0} dBm  {}",
            sample.timestamp.as_secs_f64(),
            sample.rssi_dbm,
            status
        );
    }
    Ok(())
}

fn main() -> Result<(), SourceError> {
    if std::env::args().any(|a| a == "--live") {
        // Janela menor: a leitura real é bem mais lenta que os 10 Hz simulados.
        run(MacWifiSource::new(), MotionDetector::new(10, 2.5))
    } else {
        let source =
            SimulatedSource::new(42).with_motion(Duration::from_secs(20)..Duration::from_secs(40));
        run(source, MotionDetector::new(20, 2.5))
    }
}
