use std::collections::VecDeque;

use crate::signal::Sample;

/// O que é calculado sobre a janela de amostras.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// Variância populacional do RSSI.
    Variance,
    /// Maior RSSI menos menor RSSI.
    Range,
    /// Número de vezes que o RSSI mudou de uma amostra para a seguinte.
    Changes,
}

impl Feature {
    pub const ALL: [Feature; 3] = [Feature::Variance, Feature::Range, Feature::Changes];

    pub fn name(self) -> &'static str {
        match self {
            Feature::Variance => "variance",
            Feature::Range => "range",
            Feature::Changes => "changes",
        }
    }

    pub fn parse(text: &str) -> Option<Feature> {
        Feature::ALL.into_iter().find(|f| f.name() == text)
    }

    fn compute(self, values: &VecDeque<f64>) -> f64 {
        match self {
            Feature::Variance => variance(values),
            Feature::Range => {
                let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let min = values.iter().copied().fold(f64::INFINITY, f64::min);
                max - min
            }
            Feature::Changes => values
                .iter()
                .zip(values.iter().skip(1))
                .filter(|(a, b)| a != b)
                .count() as f64,
        }
    }
}

/// Resultado da análise de uma janela cheia de amostras.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detection {
    /// Valor da característica escolhida para a janela atual.
    pub score: f64,
    /// `true` se o valor passou do limiar.
    pub moving: bool,
}

/// Detecta movimento medindo uma característica do RSSI numa janela deslizante.
pub struct MotionDetector {
    window: VecDeque<f64>,
    capacity: usize,
    threshold: f64,
    feature: Feature,
}

impl MotionDetector {
    /// Detector clássico, baseado em variância.
    pub fn new(capacity: usize, threshold: f64) -> Self {
        Self::with_feature(capacity, threshold, Feature::Variance)
    }

    /// `capacity`: quantas amostras cabem na janela (mínimo 2).
    /// `threshold`: valor acima do qual consideramos movimento.
    pub fn with_feature(capacity: usize, threshold: f64, feature: Feature) -> Self {
        assert!(capacity >= 2, "a janela precisa de pelo menos 2 amostras");
        Self {
            window: VecDeque::with_capacity(capacity),
            capacity,
            threshold,
            feature,
        }
    }

    /// Alimenta o detector com uma amostra.
    /// Devolve `None` enquanto a janela ainda não encheu.
    pub fn push(&mut self, sample: &Sample) -> Option<Detection> {
        if self.window.len() == self.capacity {
            self.window.pop_front();
        }
        self.window.push_back(sample.rssi_dbm);

        if self.window.len() < self.capacity {
            return None;
        }

        let score = self.feature.compute(&self.window);
        Some(Detection {
            score,
            moving: score > self.threshold,
        })
    }
}

/// Variância populacional: média dos desvios quadrados em relação à média.
fn variance(values: &VecDeque<f64>) -> f64 {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::SignalSource;
    use crate::sim::SimulatedSource;
    use std::time::Duration;

    fn sample(rssi_dbm: f64) -> Sample {
        Sample {
            timestamp: Duration::ZERO,
            rssi_dbm,
        }
    }

    fn feed(det: &mut MotionDetector, values: &[f64]) -> Option<Detection> {
        let mut last = None;
        for &v in values {
            last = det.push(&sample(v));
        }
        last
    }

    #[test]
    fn returns_none_until_window_is_full() {
        let mut det = MotionDetector::new(3, 1.0);
        assert!(det.push(&sample(-50.0)).is_none());
        assert!(det.push(&sample(-50.0)).is_none());
        assert!(det.push(&sample(-50.0)).is_some());
    }

    #[test]
    fn constant_signal_has_zero_variance() {
        let mut det = MotionDetector::new(4, 1.0);
        let d = feed(&mut det, &[-55.0; 4]).unwrap();
        assert_eq!(d.score, 0.0);
        assert!(!d.moving);
    }

    #[test]
    fn computes_known_variance() {
        // [1, 2, 3, 4]: média 2.5, desvios² = 2.25, 0.25, 0.25, 2.25 -> 5.0 / 4 = 1.25
        let mut det = MotionDetector::new(4, 1.0);
        let d = feed(&mut det, &[1.0, 2.0, 3.0, 4.0]).unwrap();
        assert!((d.score - 1.25).abs() < 1e-12);
        assert!(d.moving); // 1.25 > 1.0
    }

    #[test]
    fn old_samples_leave_the_window() {
        let mut det = MotionDetector::new(3, 1.0);
        feed(&mut det, &[-40.0, -70.0, -40.0]);
        // Depois de 3 amostras iguais, o passado foi esquecido.
        let d = feed(&mut det, &[-55.0; 3]).unwrap();
        assert_eq!(d.score, 0.0);
    }

    #[test]
    fn range_is_max_minus_min() {
        let mut det = MotionDetector::with_feature(3, 1.0, Feature::Range);
        let d = feed(&mut det, &[-44.0, -45.0, -43.0]).unwrap();
        assert_eq!(d.score, 2.0);
        assert!(d.moving);
    }

    #[test]
    fn changes_counts_transitions() {
        // -44 -> -44 (não), -44 -> -45 (sim), -45 -> -44 (sim)
        let mut det = MotionDetector::with_feature(4, 1.0, Feature::Changes);
        let d = feed(&mut det, &[-44.0, -44.0, -45.0, -44.0]).unwrap();
        assert_eq!(d.score, 2.0);
        assert!(d.moving);
    }

    #[test]
    fn feature_names_round_trip() {
        for f in Feature::ALL {
            assert_eq!(Feature::parse(f.name()), Some(f));
        }
        assert_eq!(Feature::parse("banana"), None);
    }

    #[test]
    fn detects_simulated_motion() {
        let window = 20; // 2 s a 10 Hz
        let mut src =
            SimulatedSource::new(42).with_motion(Duration::from_secs(20)..Duration::from_secs(40));
        let mut det = MotionDetector::new(window, 2.5);

        while let Some(s) = src.next_sample().unwrap() {
            let Some(d) = det.push(&s) else { continue };
            let t = s.timestamp.as_secs_f64();

            // Só conferimos janelas inteiramente dentro de um período,
            // porque nas transições a janela mistura os dois regimes.
            if !(20.0..42.0).contains(&t) {
                assert!(!d.moving, "falso positivo em t={t}s (score={:.2})", d.score);
            } else if (22.0..40.0).contains(&t) {
                assert!(
                    d.moving,
                    "movimento perdido em t={t}s (score={:.2})",
                    d.score
                );
            }
        }
    }
}
