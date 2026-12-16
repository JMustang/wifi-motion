use std::collections::VecDeque;

use crate::signal::Sample;

/// Resultado da análise de uma janela cheia de amostras.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detection {
    /// Variância do RSSI na janela atual.
    pub variance: f64,
    /// `true` se a variância passou do limiar.
    pub moving: bool,
}

/// Detecta movimento medindo a variância do RSSI numa janela deslizante.
pub struct MotionDetector {
    window: VecDeque<f64>,
    capacity: usize,
    threshold: f64,
}

impl MotionDetector {
    /// `capacity`: quantas amostras cabem na janela (mínimo 2).
    /// `threshold`: variância acima da qual consideramos movimento.
    pub fn new(capacity: usize, threshold: f64) -> Self {
        assert!(capacity >= 2, "a janela precisa de pelo menos 2 amostras");
        Self {
            window: VecDeque::with_capacity(capacity),
            capacity,
            threshold,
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

        let variance = variance(&self.window);
        Some(Detection {
            variance,
            moving: variance > self.threshold,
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
        let mut last = None;
        for _ in 0..4 {
            last = det.push(&sample(-55.0));
        }
        let d = last.unwrap();
        assert_eq!(d.variance, 0.0);
        assert!(!d.moving);
    }

    #[test]
    fn computes_known_variance() {
        // [1, 2, 3, 4]: média 2.5, desvios² = 2.25, 0.25, 0.25, 2.25 -> 5.0 / 4 = 1.25
        let mut det = MotionDetector::new(4, 1.0);
        let mut last = None;
        for v in [1.0, 2.0, 3.0, 4.0] {
            last = det.push(&sample(v));
        }
        let d = last.unwrap();
        assert!((d.variance - 1.25).abs() < 1e-12);
        assert!(d.moving); // 1.25 > 1.0
    }

    #[test]
    fn old_samples_leave_the_window() {
        let mut det = MotionDetector::new(3, 1.0);
        // Começa instável...
        for v in [-40.0, -70.0, -40.0] {
            det.push(&sample(v));
        }
        // ...e estabiliza. Depois de 3 amostras iguais, o passado foi esquecido.
        let mut last = None;
        for _ in 0..3 {
            last = det.push(&sample(-55.0));
        }
        assert_eq!(last.unwrap().variance, 0.0);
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
            if t < 20.0 || t >= 42.0 {
                assert!(
                    !d.moving,
                    "falso positivo em t={t}s (var={:.2})",
                    d.variance
                );
            } else if (22.0..40.0).contains(&t) {
                assert!(
                    d.moving,
                    "movimento perdido em t={t}s (var={:.2})",
                    d.variance
                );
            }
        }
    }
}
