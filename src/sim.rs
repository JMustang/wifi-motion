use std::ops::Range;
use std::time::Duration;

use crate::signal::{Sample, SignalSource, SourceError};

/// Gerador pseudoaleatório xorshift64: pequeno, rápido e determinístico.
struct XorShift64(u64);

impl XorShift64 {
    fn new(seed: u64) -> Self {
        // O estado não pode ser zero, senão o gerador trava em zero.
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// Número uniforme em [0, 1).
    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Aproximação de uma normal (média 0, desvio 1):
    /// a soma de 12 uniformes menos 6 (teorema central do limite).
    fn next_gaussian(&mut self) -> f64 {
        (0..12).map(|_| self.next_f64()).sum::<f64>() - 6.0
    }
}

/// Fonte de sinal simulada: ruído baixo em repouso, ruído alto em movimento.
pub struct SimulatedSource {
    rng: XorShift64,
    tick: u32,
    total_ticks: u32,
    interval: Duration,
    baseline_dbm: f64,
    quiet_std: f64,
    motion_std: f64,
    motion_periods: Vec<Range<Duration>>,
}

impl SimulatedSource {
    /// Cria uma fonte com valores padrão: 600 amostras, 10 Hz, base de -55 dBm.
    pub fn new(seed: u64) -> Self {
        Self {
            rng: XorShift64::new(seed),
            tick: 0,
            total_ticks: 600,
            interval: Duration::from_millis(100),
            baseline_dbm: -55.0,
            quiet_std: 0.8,
            motion_std: 4.0,
            motion_periods: Vec::new(),
        }
    }

    /// Adiciona um intervalo de tempo em que há "movimento".
    pub fn with_motion(mut self, period: Range<Duration>) -> Self {
        self.motion_periods.push(period);
        self
    }

    pub fn with_total_samples(mut self, total: u32) -> Self {
        self.total_ticks = total;
        self
    }

    /// Verdade absoluta: havia movimento neste instante?
    /// Será útil para avaliar o detector nos próximos capítulos.
    pub fn is_moving_at(&self, t: Duration) -> bool {
        self.motion_periods.iter().any(|p| p.contains(&t))
    }
}

impl SignalSource for SimulatedSource {
    fn next_sample(&mut self) -> Result<Option<Sample>, SourceError> {
        if self.tick >= self.total_ticks {
            return Ok(None);
        }

        let timestamp = self.interval * self.tick;
        self.tick += 1;

        let std = if self.is_moving_at(timestamp) {
            self.motion_std
        } else {
            self.quiet_std
        };

        // O RSSI real é inteiro em dBm, então arredondamos para ser realista.
        let rssi_dbm = (self.baseline_dbm + self.rng.next_gaussian() * std).round();

        Ok(Some(Sample {
            timestamp,
            rssi_dbm,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect_all(src: &mut impl SignalSource) -> Vec<Sample> {
        std::iter::from_fn(|| src.next_sample().unwrap()).collect()
    }

    fn variance(xs: &[f64]) -> f64 {
        let n = xs.len() as f64;
        let mean = xs.iter().sum::<f64>() / n;
        xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n
    }

    #[test]
    fn same_seed_gives_same_samples() {
        let a = collect_all(&mut SimulatedSource::new(7));
        let b = collect_all(&mut SimulatedSource::new(7));
        assert_eq!(a, b);
    }

    #[test]
    fn source_ends_after_total_samples() {
        let mut src = SimulatedSource::new(1).with_total_samples(5);
        assert_eq!(collect_all(&mut src).len(), 5);
        assert!(src.next_sample().unwrap().is_none());
    }

    #[test]
    fn motion_increases_variance() {
        let mut src =
            SimulatedSource::new(42).with_motion(Duration::from_secs(20)..Duration::from_secs(40));
        let samples = collect_all(&mut src);

        let (moving, still): (Vec<&Sample>, Vec<&Sample>) = samples
            .iter()
            .partition(|s| (20.0..40.0).contains(&s.timestamp.as_secs_f64()));

        let moving: Vec<f64> = moving.iter().map(|s| s.rssi_dbm).collect();
        let still: Vec<f64> = still.iter().map(|s| s.rssi_dbm).collect();

        assert!(variance(&moving) > 4.0 * variance(&still));
    }
}
