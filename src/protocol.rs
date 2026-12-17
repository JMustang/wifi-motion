use std::time::Duration;

use crate::signal::Label;

/// Uma etapa da gravação guiada.
#[derive(Debug, Clone, Copy)]
pub struct Phase {
    pub label: Label,
    pub duration: Duration,
    pub instruction: &'static str,
}

/// Sequência de fases que define o gabarito de uma gravação.
pub struct Protocol {
    phases: Vec<Phase>,
}

impl Protocol {
    pub fn new(phases: Vec<Phase>) -> Self {
        Self { phases }
    }

    /// 30 s parado, 30 s andando, 30 s parado, 30 s andando.
    pub fn standard() -> Self {
        let still = Phase {
            label: Label::Still,
            duration: Duration::from_secs(30),
            instruction: "PARADO: fique imóvel, sem mexer o corpo",
        };
        let motion = Phase {
            label: Label::Motion,
            duration: Duration::from_secs(30),
            instruction: "ANDE AGORA: passe entre o Mac e o roteador, balance os braços",
        };
        Self::new(vec![still, motion, still, motion])
    }

    pub fn phases(&self) -> &[Phase] {
        &self.phases
    }

    pub fn total_duration(&self) -> Duration {
        self.phases.iter().map(|p| p.duration).sum()
    }

    /// Índice da fase em andamento no instante `elapsed`
    /// (`None` se o protocolo já terminou).
    pub fn phase_index_at(&self, elapsed: Duration) -> Option<usize> {
        let mut start = Duration::ZERO;
        for (index, phase) in self.phases.iter().enumerate() {
            let end = start + phase.duration;
            if elapsed < end {
                return Some(index);
            }
            start = end;
        }
        None
    }

    pub fn label_at(&self, elapsed: Duration) -> Option<Label> {
        self.phase_index_at(elapsed)
            .map(|index| self.phases[index].label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_protocol_lasts_two_minutes() {
        assert_eq!(
            Protocol::standard().total_duration(),
            Duration::from_secs(120)
        );
    }

    #[test]
    fn labels_follow_the_phases() {
        let p = Protocol::standard();
        assert_eq!(p.label_at(Duration::ZERO), Some(Label::Still));
        assert_eq!(
            p.label_at(Duration::from_millis(29_900)),
            Some(Label::Still)
        );
        assert_eq!(p.label_at(Duration::from_secs(30)), Some(Label::Motion));
        assert_eq!(p.label_at(Duration::from_secs(75)), Some(Label::Still));
        assert_eq!(p.label_at(Duration::from_secs(119)), Some(Label::Motion));
    }

    #[test]
    fn protocol_ends_after_last_phase() {
        let p = Protocol::standard();
        assert_eq!(p.label_at(Duration::from_secs(120)), None);
        assert_eq!(p.phase_index_at(Duration::from_secs(500)), None);
    }
}
