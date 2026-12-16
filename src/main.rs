use std::time::Duration;

use wifi_motion::corewlan::CoreWlanSource;
use wifi_motion::csv::{CsvRecorder, ReplaySource};
use wifi_motion::detector::MotionDetector;
use wifi_motion::mac::MacWifiSource;
use wifi_motion::signal::{SignalSource, SourceError};
use wifi_motion::sim::SimulatedSource;

fn run(
    mut source: impl SignalSource,
    mut detector: MotionDetector,
    mut recorder: Option<CsvRecorder>,
) -> Result<(), SourceError> {
    while let Some(sample) = source.next_sample()? {
        if let Some(rec) = recorder.as_mut() {
            rec.write(&sample)?;
        }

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

fn live_detector() -> MotionDetector {
    // 5 leituras por segundo; janela de 25 amostras (~5 s); limiar provisório.
    MotionDetector::new(25, 1.0)
}

fn main() -> Result<(), SourceError> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    match args.first().map(String::as_str) {
        Some("--live") => {
            let source = CoreWlanSource::new(Duration::from_millis(200));
            run(source, live_detector(), None)
        }
        Some("--record") => {
            let path = args.get(1).map(String::as_str).unwrap_or("capture.csv");
            let recorder = CsvRecorder::create(path)?;
            let source = CoreWlanSource::new(Duration::from_millis(200));
            run(source, live_detector(), Some(recorder))
        }
        Some("--replay") => {
            let path = args.get(1).map(String::as_str).unwrap_or("capture.csv");
            let source = ReplaySource::from_path(path)?;
            run(source, live_detector(), None)
        }
        Some("--profiler") => run(MacWifiSource::new(), MotionDetector::new(10, 2.5), None),
        _ => {
            let source = SimulatedSource::new(42)
                .with_motion(Duration::from_secs(20)..Duration::from_secs(40));
            run(source, MotionDetector::new(20, 2.5), None)
        }
    }
}
