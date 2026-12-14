use std::time::Duration;

use wifi_motion::signal::SignalSource;
use wifi_motion::sim::SimulatedSource;

fn main() {
    let mut source =
        SimulatedSource::new(42).with_motion(Duration::from_secs(20)..Duration::from_secs(40));

    while let Some(sample) = source.next_sample() {
        // Barra simples: quanto mais forte o sinal, mais longa.
        let bar_len = (sample.rssi_dbm + 90.0).max(0.0) as usize;
        println!(
            "{:>6.1}s  {:>5.0} dBm  {}",
            sample.timestamp.as_secs_f64(),
            sample.rssi_dbm,
            "█".repeat(bar_len)
        );
    }
}
