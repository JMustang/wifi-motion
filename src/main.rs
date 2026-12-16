use std::time::Duration;

use wifi_motion::corewlan::CoreWlanSource;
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
    let arg = std::env::args().nth(1);

    match arg.as_deref() {
        Some("--live") => {
            // 5 leituras por segundo; janela de 25 amostras (~5 s).
            let source = CoreWlanSource::new(Duration::from_millis(200));
            run(source, MotionDetector::new(25, 2.5))
        }
        Some("--profiler") => run(MacWifiSource::new(), MotionDetector::new(10, 2.5)),
        _ => {
            let source = SimulatedSource::new(42)
                .with_motion(Duration::from_secs(20)..Duration::from_secs(40));
            run(source, MotionDetector::new(20, 2.5))
        }
    }
}
