use std::time::Duration;

use crate::detector::MotionDetector;
use crate::signal::{Label, LabeledSample};

/// Contagens da matriz de confusão.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Evaluation {
    pub true_positives: u32,
    pub false_positives: u32,
    pub true_negatives: u32,
    pub false_negatives: u32,
    /// Amostras fora da conta: sem rótulo, aquecimento ou perto de uma troca de fase.
    pub skipped: u32,
}

impl Evaluation {
    /// Dos movimentos reais, quantos o detector pegou.
    pub fn recall(&self) -> f64 {
        ratio(
            self.true_positives,
            self.true_positives + self.false_negatives,
        )
    }

    /// Dos alarmes dados, quantos eram verdadeiros.
    pub fn precision(&self) -> f64 {
        ratio(
            self.true_positives,
            self.true_positives + self.false_positives,
        )
    }

    /// Dos momentos parados, em quantos o detector disparou sem motivo.
    pub fn false_alarm_rate(&self) -> f64 {
        ratio(
            self.false_positives,
            self.false_positives + self.true_negatives,
        )
    }
}

fn ratio(numerator: u32, denominator: u32) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}

/// Instantes em que o rótulo muda de um valor para outro.
pub fn transitions(data: &[LabeledSample]) -> Vec<Duration> {
    data.windows(2)
        .filter_map(|pair| match (pair[0].label, pair[1].label) {
            (Some(a), Some(b)) if a != b => Some(pair[1].sample.timestamp),
            _ => None,
        })
        .collect()
}

/// Roda o detector sobre dados rotulados e conta acertos e erros.
///
/// `guard`: amostras a menos que esse tempo de uma troca de fase são ignoradas,
/// porque nelas o gabarito é incerto (o humano demora a reagir ao aviso).
pub fn evaluate(
    data: &[LabeledSample],
    mut detector: MotionDetector,
    guard: Duration,
) -> Evaluation {
    let transitions = transitions(data);
    let mut result = Evaluation::default();

    for item in data {
        // O detector sempre recebe a amostra, mesmo que ela fique fora da conta.
        let detection = detector.push(&item.sample);

        let (Some(label), Some(detection)) = (item.label, detection) else {
            result.skipped += 1;
            continue;
        };

        let timestamp = item.sample.timestamp;
        if transitions.iter().any(|t| timestamp.abs_diff(*t) < guard) {
            result.skipped += 1;
            continue;
        }

        match (label, detection.moving) {
            (Label::Motion, true) => result.true_positives += 1,
            (Label::Motion, false) => result.false_negatives += 1,
            (Label::Still, true) => result.false_positives += 1,
            (Label::Still, false) => result.true_negatives += 1,
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::SignalSource;
    use crate::sim::SimulatedSource;

    #[test]
    fn metrics_are_computed_from_counts() {
        let e = Evaluation {
            true_positives: 8,
            false_positives: 2,
            true_negatives: 18,
            false_negatives: 2,
            skipped: 0,
        };
        assert!((e.recall() - 0.8).abs() < 1e-12);
        assert!((e.precision() - 0.8).abs() < 1e-12);
        assert!((e.false_alarm_rate() - 0.1).abs() < 1e-12);
    }

    #[test]
    fn empty_evaluation_does_not_divide_by_zero() {
        let e = Evaluation::default();
        assert_eq!(e.recall(), 0.0);
        assert_eq!(e.precision(), 0.0);
        assert_eq!(e.false_alarm_rate(), 0.0);
    }

    #[test]
    fn detector_is_perfect_on_simulated_data() {
        let motion = Duration::from_secs(20)..Duration::from_secs(40);
        let mut src = SimulatedSource::new(42).with_motion(motion);

        let mut data = Vec::new();
        while let Some(sample) = src.next_sample().unwrap() {
            let label = if src.is_moving_at(sample.timestamp) {
                Label::Motion
            } else {
                Label::Still
            };
            data.push(LabeledSample {
                sample,
                label: Some(label),
            });
        }

        let result = evaluate(&data, MotionDetector::new(20, 2.5), Duration::from_secs(3));

        assert!(result.true_positives > 0);
        assert_eq!(result.false_positives, 0);
        assert_eq!(result.false_negatives, 0);
        assert!(
            result.skipped > 0,
            "a faixa de guarda deveria ignorar amostras"
        );
    }

    #[test]
    fn unlabeled_data_is_all_skipped() {
        let data: Vec<LabeledSample> = (0..10)
            .map(|i| LabeledSample {
                sample: crate::signal::Sample {
                    timestamp: Duration::from_millis(i * 100),
                    rssi_dbm: -50.0,
                },
                label: None,
            })
            .collect();

        let result = evaluate(&data, MotionDetector::new(3, 1.0), Duration::from_secs(1));
        assert_eq!(result.skipped, 10);
        assert_eq!(result.true_positives + result.true_negatives, 0);
    }
}
