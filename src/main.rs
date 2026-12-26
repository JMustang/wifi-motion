use std::thread;
use std::time::Duration;

use wifi_motion::calibrate::calibrate;
use wifi_motion::corewlan::CoreWlanSource;
use wifi_motion::csv::{CsvRecorder, ReplaySource, load_labeled};
use wifi_motion::detector::{Feature, MotionDetector};
use wifi_motion::eval::{Evaluation, evaluate};
use wifi_motion::mac::MacWifiSource;
use wifi_motion::protocol::Protocol;
use wifi_motion::signal::{LabeledSample, SignalSource, SourceError};
use wifi_motion::sim::SimulatedSource;

/// Amostras a menos de 3 s de uma troca de fase não entram na avaliação.
const GUARD: Duration = Duration::from_secs(3);

/// Tamanhos de janela testados no sweep e na validação cruzada.
const WINDOWS: [usize; 3] = [10, 25, 40];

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
            Some(d) if d.moving => format!("MOVIMENTO (score {:.1})", d.score),
            Some(d) => format!("parado (score {:.1})", d.score),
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

/// Gravação conduzida pelo programa: avisa cada fase e escreve o gabarito no CSV.
fn record_guided(path: &str) -> Result<(), SourceError> {
    let protocol = Protocol::standard();
    let mut recorder = CsvRecorder::create(path)?;

    println!(
        "Gravação guiada de {} s. Posicione-se e prepare-se. Começa em:",
        protocol.total_duration().as_secs()
    );
    for n in (1..=5).rev() {
        println!("  {n}...");
        thread::sleep(Duration::from_secs(1));
    }

    // A fonte é criada só agora: o relógio dela começa junto com o protocolo.
    let mut source = CoreWlanSource::new(Duration::from_millis(200));
    let mut current_phase = None;

    while let Some(sample) = source.next_sample()? {
        let Some(index) = protocol.phase_index_at(sample.timestamp) else {
            break;
        };
        let phase = protocol.phases()[index];

        if current_phase != Some(index) {
            current_phase = Some(index);
            // \x07 faz o terminal apitar.
            println!(
                "\x07\n>>> [{}/{}] {} ({} s)",
                index + 1,
                protocol.phases().len(),
                phase.instruction,
                phase.duration.as_secs()
            );
        }

        recorder.write_labeled(&sample, phase.label)?;
    }

    println!("\nPronto! Dados salvos em {path}");
    Ok(())
}

/// Carrega o CSV e avisa se não houver rótulos.
fn load_with_labels(path: &str) -> Result<Option<Vec<LabeledSample>>, SourceError> {
    let data = load_labeled(path)?;
    if data.iter().all(|row| row.label.is_none()) {
        println!("Nenhuma amostra rotulada em {path}. Grave com --guided.");
        return Ok(None);
    }
    Ok(Some(data))
}

fn print_table_header() {
    println!(
        "{:>9} {:>7} {:>7} | {:>5} {:>5} {:>5} {:>5} | {:>7} {:>12}",
        "feature", "janela", "limiar", "TP", "FP", "TN", "FN", "recall", "falso alarme"
    );
}

fn print_table_row(feature: Feature, window: usize, threshold: f64, e: &Evaluation) {
    println!(
        "{:>9} {:>7} {:>7.2} | {:>5} {:>5} {:>5} {:>5} | {:>6.0}% {:>11.0}%",
        feature.name(),
        window,
        threshold,
        e.true_positives,
        e.false_positives,
        e.true_negatives,
        e.false_negatives,
        e.recall() * 100.0,
        e.false_alarm_rate() * 100.0
    );
}

fn eval_command(
    path: &str,
    window: usize,
    threshold: f64,
    feature: Feature,
) -> Result<(), SourceError> {
    let Some(data) = load_with_labels(path)? else {
        return Ok(());
    };

    let detector = MotionDetector::with_feature(window, threshold, feature);
    let result = evaluate(&data, detector, GUARD);
    print_table_header();
    print_table_row(feature, window, threshold, &result);
    println!("(amostras ignoradas: {})", result.skipped);
    Ok(())
}

/// Limiares que fazem sentido para a escala de cada característica.
fn thresholds_for(feature: Feature) -> &'static [f64] {
    match feature {
        Feature::Variance => &[0.3, 0.5, 1.0, 2.0],
        Feature::Range => &[0.0, 1.0, 2.0],
        Feature::Changes => &[0.0, 1.0, 2.0, 4.0],
    }
}

/// Testa várias combinações de característica, janela e limiar de uma vez.
fn sweep_command(path: &str) -> Result<(), SourceError> {
    let Some(data) = load_with_labels(path)? else {
        return Ok(());
    };

    print_table_header();
    for feature in Feature::ALL {
        for window in WINDOWS {
            for &threshold in thresholds_for(feature) {
                let detector = MotionDetector::with_feature(window, threshold, feature);
                let result = evaluate(&data, detector, GUARD);
                print_table_row(feature, window, threshold, &result);
            }
        }
    }
    Ok(())
}

/// Mostra o limiar que a calibração escolhe para um arquivo.
fn calibrate_command(
    path: &str,
    window: usize,
    feature: Feature,
    margin: f64,
) -> Result<(), SourceError> {
    let Some(data) = load_with_labels(path)? else {
        return Ok(());
    };

    match calibrate(&data, window, feature, margin, GUARD) {
        Some(cal) => {
            println!("Característica:       {}", cal.feature.name());
            println!("Janela:               {} amostras", cal.window);
            println!("Janelas de repouso:   {}", cal.windows_used);
            println!("Maior score no repouso: {:.3}", cal.max_still_score);
            println!("Margem:               {margin:+.3}");
            println!("Limiar calibrado:     {:.3}", cal.threshold);
        }
        None => println!("Poucos dados de repouso rotulados para calibrar com janela {window}."),
    }
    Ok(())
}

/// Calibra num arquivo e avalia em outros, que o limiar nunca viu.
fn cross_command(margin: f64, cal_path: &str, test_paths: &[String]) -> Result<(), SourceError> {
    let Some(cal_data) = load_with_labels(cal_path)? else {
        return Ok(());
    };

    for test_path in test_paths {
        let Some(test_data) = load_with_labels(test_path)? else {
            continue;
        };

        println!("\n=== calibrado em {cal_path} (margem {margin:+.2}), testado em {test_path} ===");
        print_table_header();

        for feature in Feature::ALL {
            for window in WINDOWS {
                let Some(cal) = calibrate(&cal_data, window, feature, margin, GUARD) else {
                    println!(
                        "{:>9} {:>7}   (poucos dados de repouso para calibrar)",
                        feature.name(),
                        window
                    );
                    continue;
                };
                let result = evaluate(&test_data, cal.detector(), GUARD);
                print_table_row(feature, window, cal.threshold, &result);
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), SourceError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args.get(1).map(String::as_str).unwrap_or("capture.csv");

    match args.first().map(String::as_str) {
        Some("--live") => {
            let source = CoreWlanSource::new(Duration::from_millis(200));
            run(source, live_detector(), None)
        }
        Some("--record") => {
            let recorder = CsvRecorder::create(path)?;
            let source = CoreWlanSource::new(Duration::from_millis(200));
            run(source, live_detector(), Some(recorder))
        }
        Some("--guided") => record_guided(path),
        Some("--replay") => {
            let source = ReplaySource::from_path(path)?;
            run(source, live_detector(), None)
        }
        Some("--eval") => {
            let window = args
                .get(2)
                .and_then(|s| s.parse().ok())
                .unwrap_or(25usize)
                .max(2);
            let threshold = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1.0f64);
            let feature = args
                .get(4)
                .map(String::as_str)
                .and_then(Feature::parse)
                .unwrap_or(Feature::Variance);
            eval_command(path, window, threshold, feature)
        }
        Some("--sweep") => sweep_command(path),
        Some("--calibrate") => {
            let window = args
                .get(2)
                .and_then(|s| s.parse().ok())
                .unwrap_or(25usize)
                .max(2);
            let feature = args
                .get(3)
                .map(String::as_str)
                .and_then(Feature::parse)
                .unwrap_or(Feature::Changes);
            let margin = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0.0f64);
            calibrate_command(path, window, feature, margin)
        }
        Some("--cross") => {
            let margin = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0.0f64);
            let Some(cal_path) = args.get(2) else {
                println!("uso: --cross <margem> <arquivo_calibracao> <arquivo_teste>...");
                return Ok(());
            };
            cross_command(margin, cal_path, &args[3..])
        }
        Some("--profiler") => run(MacWifiSource::new(), MotionDetector::new(10, 2.5), None),
        _ => {
            let source = SimulatedSource::new(42)
                .with_motion(Duration::from_secs(20)..Duration::from_secs(40));
            run(source, MotionDetector::new(20, 2.5), None)
        }
    }
}
