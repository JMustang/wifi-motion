use std::time::Duration;

use crate::detector::{Feature, MotionDetector};
use crate::eval::transitions;
use crate::signal::{Label, LabeledSample};

/// Resultado de uma calibração: o limiar escolhido e como chegamos nele.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calibration {
    pub feature: Feature,
    pub window: usize,
    /// Maior score observado em janelas inteiramente em repouso.
    pub max_still_score: f64,
    /// `max_still_score + margem`.
    pub threshold: f64,
    /// Quantas janelas de repouso entraram na conta.
    pub windows_used: usize,
}

impl Calibration {
    /// Cria um detector já ajustado com o limiar calibrado.
    pub fn detector(&self) -> MotionDetector {
        MotionDetector::with_feature(self.window, self.threshold, self.feature)
    }
}

/// Calibra o limiar a partir das amostras rotuladas como `Still`.
///
/// - Só entram janelas cujas `window` amostras são todas `Still`
///   e estão a pelo menos `guard` de uma troca de fase.
/// - `margin` é somada ao maior score observado (pode ser negativa).
/// - Devolve `None` se não houver nenhuma janela de repouso completa.
pub fn calibrate(
    data: &[LabeledSample],
    window: usize,
    feature: Feature,
    margin: f64,
    guard: Duration,
) -> Option<Calibration> {
    let transitions = transitions(data);

    // O limiar aqui é irrelevante: só lemos o score.
    let mut detector = MotionDetector::with_feature(window, 0.0, feature);
    let mut clean_run = 0usize;
    let mut max_score: Option<f64> = None;
    let mut windows_used = 0usize;

    for item in data {
        // O detector recebe todas as amostras, para a janela ficar correta.
        let detection = detector.push(&item.sample);

        let timestamp = item.sample.timestamp;
        let clean = item.label == Some(Label::Still)
            && !transitions.iter().any(|t| timestamp.abs_diff(*t) < guard);

        if clean {
            clean_run += 1;
        } else {
            clean_run = 0;
        }

        // Só vale se a janela inteira é repouso limpo.
        if let Some(d) = detection.filter(|_| clean_run >= window) {
            max_score = Some(max_score.map_or(d.score, |m| m.max(d.score)));
            windows_used += 1;
        }
    }

    let max_still_score = max_score?;
    Some(Calibration {
        feature,
        window,
        max_still_score,
        threshold: max_still_score + margin,
        windows_used,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::Sample;

    /// Monta amostras a cada 100 ms a partir de pares (rssi, rótulo).
    fn build(rows: &[(f64, Label)]) -> Vec<LabeledSample> {
        rows.iter()
            .enumerate()
            .map(|(i, &(rssi_dbm, label))| LabeledSample {
                sample: Sample {
                    timestamp: Duration::from_millis(i as u64 * 100),
                    rssi_dbm,
                },
                label: Some(label),
            })
            .collect()
    }

    #[test]
    fn constant_rest_gives_zero_score_and_margin_as_threshold() {
        let data = build(&[(-44.0, Label::Still); 10]);
        let cal = calibrate(&data, 5, Feature::Variance, 0.5, Duration::ZERO).unwrap();

        assert_eq!(cal.max_still_score, 0.0);
        assert_eq!(cal.threshold, 0.5);
        // 10 amostras, janela de 5: 6 janelas completas.
        assert_eq!(cal.windows_used, 6);
    }

    #[test]
    fn threshold_sits_at_the_worst_rest_window() {
        // Uma oscilação isolada de -44 para -45 e de volta.
        let mut rows = vec![(-44.0, Label::Still); 5];
        rows.push((-45.0, Label::Still));
        rows.extend([(-44.0, Label::Still); 5]);

        let cal = calibrate(&build(&rows), 5, Feature::Changes, 0.0, Duration::ZERO).unwrap();
        // A janela com -45 no meio tem 2 trocas (para -45 e de volta).
        assert_eq!(cal.max_still_score, 2.0);
        assert_eq!(cal.threshold, 2.0);
    }

    #[test]
    fn motion_samples_never_enter_the_calibration() {
        let mut rows = vec![(-44.0, Label::Still); 10];
        for i in 0..10 {
            let rssi = if i % 2 == 0 { -40.0 } else { -48.0 };
            rows.push((rssi, Label::Motion));
        }

        let cal = calibrate(&build(&rows), 5, Feature::Variance, 0.0, Duration::ZERO).unwrap();
        assert_eq!(cal.max_still_score, 0.0);
    }

    #[test]
    fn guard_band_skips_the_noisy_start_of_a_still_phase() {
        // 5 amostras de movimento, 3 de repouso ainda agitado, depois repouso calmo.
        let mut rows: Vec<(f64, Label)> = vec![
            (-40.0, Label::Motion),
            (-48.0, Label::Motion),
            (-40.0, Label::Motion),
            (-48.0, Label::Motion),
            (-40.0, Label::Motion),
            (-40.0, Label::Still),
            (-48.0, Label::Still),
            (-40.0, Label::Still),
        ];
        rows.extend([(-44.0, Label::Still); 12]);
        let data = build(&rows);

        // Sem guarda, o início agitado do repouso contamina o limiar...
        let loose = calibrate(&data, 5, Feature::Variance, 0.0, Duration::ZERO).unwrap();
        assert!(loose.max_still_score > 0.0);

        // ...com guarda de 0,5 s, ele é descartado.
        let strict =
            calibrate(&data, 5, Feature::Variance, 0.0, Duration::from_millis(500)).unwrap();
        assert_eq!(strict.max_still_score, 0.0);
    }

    #[test]
    fn not_enough_rest_data_returns_none() {
        let short = build(&[(-44.0, Label::Still); 3]);
        assert!(calibrate(&short, 5, Feature::Variance, 0.0, Duration::ZERO).is_none());

        let only_motion = build(&[(-44.0, Label::Motion); 20]);
        assert!(calibrate(&only_motion, 5, Feature::Variance, 0.0, Duration::ZERO).is_none());
    }

    #[test]
    fn calibrated_detector_uses_the_chosen_threshold() {
        let data = build(&[(-44.0, Label::Still); 10]);
        let cal = calibrate(&data, 5, Feature::Changes, 1.0, Duration::ZERO).unwrap();
        let mut detector = cal.detector();

        let mut last = None;
        for (i, rssi_dbm) in [-44.0, -45.0, -44.0, -45.0, -44.0].into_iter().enumerate() {
            last = detector.push(&Sample {
                timestamp: Duration::from_millis(i as u64 * 100),
                rssi_dbm,
            });
        }
        // 4 trocas > limiar 1.0.
        assert!(last.unwrap().moving);
    }
}
