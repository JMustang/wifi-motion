use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;
use std::time::Duration;

use crate::signal::{Label, LabeledSample, Sample, SignalSource, SourceError};

/// Formato atual (v2): com rótulo.
const HEADER: &str = "timestamp_s,rssi_dbm,label";
/// Formato antigo (v1): ainda aceito na leitura.
const LEGACY_HEADER: &str = "timestamp_s,rssi_dbm";

/// Grava amostras num arquivo CSV.
pub struct CsvRecorder {
    writer: BufWriter<File>,
}

impl CsvRecorder {
    pub fn create(path: impl AsRef<Path>) -> Result<Self, SourceError> {
        let mut writer = BufWriter::new(File::create(path)?);
        writeln!(writer, "{HEADER}")?;
        Ok(Self { writer })
    }

    /// Grava uma amostra sem rótulo.
    pub fn write(&mut self, sample: &Sample) -> Result<(), SourceError> {
        self.write_row(sample, None)
    }

    /// Grava uma amostra junto com o gabarito.
    pub fn write_labeled(&mut self, sample: &Sample, label: Label) -> Result<(), SourceError> {
        self.write_row(sample, Some(label))
    }

    fn write_row(&mut self, sample: &Sample, label: Option<Label>) -> Result<(), SourceError> {
        writeln!(
            self.writer,
            "{:.3},{},{}",
            sample.timestamp.as_secs_f64(),
            sample.rssi_dbm,
            label.map_or("", Label::as_str)
        )?;
        // Descarrega a cada amostra: se você der Ctrl+C, nada se perde.
        self.writer.flush()?;
        Ok(())
    }
}

/// Lê todas as linhas de um CSV (v1 ou v2).
pub fn read_labeled(reader: impl BufRead) -> Result<Vec<LabeledSample>, SourceError> {
    let mut rows = Vec::new();

    for (index, line) in reader.lines().enumerate() {
        let line = line?;
        let line_number = index + 1;
        let trimmed = line.trim();

        if trimmed.is_empty() {
            continue;
        }
        if index == 0 && (trimmed == HEADER || trimmed == LEGACY_HEADER) {
            continue;
        }

        rows.push(parse_line(trimmed, line_number)?);
    }

    Ok(rows)
}

/// Carrega um arquivo CSV com os rótulos (quando existirem).
pub fn load_labeled(path: impl AsRef<Path>) -> Result<Vec<LabeledSample>, SourceError> {
    read_labeled(BufReader::new(File::open(path)?))
}

fn parse_line(line: &str, line_number: usize) -> Result<LabeledSample, SourceError> {
    let invalid = |reason: &str| SourceError::InvalidCsv {
        line: line_number,
        reason: reason.to_string(),
    };

    let mut fields = line.split(',');
    let timestamp_field = fields.next().unwrap_or("");
    let rssi_field = fields
        .next()
        .ok_or_else(|| invalid("esperava pelo menos duas colunas separadas por vírgula"))?;
    let label_field = fields.next().map(str::trim).unwrap_or("");

    if fields.next().is_some() {
        return Err(invalid("colunas demais"));
    }

    let seconds: f64 = timestamp_field
        .trim()
        .parse()
        .map_err(|_| invalid("timestamp não é um número"))?;
    let rssi_dbm: f64 = rssi_field
        .trim()
        .parse()
        .map_err(|_| invalid("rssi não é um número"))?;

    if !seconds.is_finite() || seconds < 0.0 {
        return Err(invalid("timestamp deve ser um número não negativo"));
    }

    let label = if label_field.is_empty() {
        None
    } else {
        Some(
            Label::parse(label_field)
                .ok_or_else(|| invalid("label deve ser `still` ou `motion`"))?,
        )
    };

    Ok(LabeledSample {
        sample: Sample {
            timestamp: Duration::from_secs_f64(seconds),
            rssi_dbm,
        },
        label,
    })
}

/// Reproduz amostras gravadas em CSV (ignora os rótulos).
pub struct ReplaySource {
    rows: std::vec::IntoIter<LabeledSample>,
}

impl ReplaySource {
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, SourceError> {
        let file = File::open(path)?;
        Self::from_reader(BufReader::new(file))
    }

    pub fn from_reader(reader: impl BufRead) -> Result<Self, SourceError> {
        let rows = read_labeled(reader)?;
        Ok(Self {
            rows: rows.into_iter(),
        })
    }
}

impl SignalSource for ReplaySource {
    fn next_sample(&mut self) -> Result<Option<Sample>, SourceError> {
        Ok(self.rows.next().map(|row| row.sample))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn replay(text: &str) -> Result<ReplaySource, SourceError> {
        ReplaySource::from_reader(Cursor::new(text.to_string()))
    }

    fn collect_all(src: &mut ReplaySource) -> Vec<Sample> {
        std::iter::from_fn(|| src.next_sample().unwrap()).collect()
    }

    #[test]
    fn reads_samples_and_skips_header() {
        let mut src = replay("timestamp_s,rssi_dbm\n0.000,-41\n0.200,-42\n").unwrap();
        let samples = collect_all(&mut src);

        assert_eq!(samples.len(), 2);
        assert_eq!(samples[0].rssi_dbm, -41.0);
        assert_eq!(samples[1].timestamp, Duration::from_millis(200));
    }

    #[test]
    fn works_without_header_and_ignores_blank_lines() {
        let mut src = replay("0.0,-50\n\n1.0,-51\n").unwrap();
        assert_eq!(collect_all(&mut src).len(), 2);
    }

    #[test]
    fn reports_line_number_of_bad_row() {
        let err = replay("timestamp_s,rssi_dbm\n0.0,-41\n0.2,abc\n")
            .err()
            .expect("deveria falhar");
        assert!(matches!(err, SourceError::InvalidCsv { line: 3, .. }));
    }

    #[test]
    fn rejects_negative_timestamp() {
        assert!(replay("-1.0,-41\n").is_err());
    }

    #[test]
    fn legacy_format_has_no_labels() {
        let rows = read_labeled(Cursor::new("timestamp_s,rssi_dbm\n0.0,-41\n")).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].label, None);
    }

    #[test]
    fn reads_labels_from_new_format() {
        let text = "timestamp_s,rssi_dbm,label\n0.0,-41,still\n0.2,-44,motion\n0.4,-44,\n";
        let rows = read_labeled(Cursor::new(text)).unwrap();

        assert_eq!(rows[0].label, Some(Label::Still));
        assert_eq!(rows[1].label, Some(Label::Motion));
        assert_eq!(rows[2].label, None);
    }

    #[test]
    fn rejects_unknown_label() {
        let err = read_labeled(Cursor::new("0.0,-41,walking\n")).unwrap_err();
        assert!(matches!(err, SourceError::InvalidCsv { line: 1, .. }));
    }

    #[test]
    fn rejects_too_many_columns() {
        assert!(read_labeled(Cursor::new("0.0,-41,still,extra\n")).is_err());
    }

    #[test]
    fn recorder_output_can_be_replayed() {
        let path = std::env::temp_dir().join("wifi_motion_roundtrip_test.csv");

        let original = [
            Sample {
                timestamp: Duration::from_millis(0),
                rssi_dbm: -41.0,
            },
            Sample {
                timestamp: Duration::from_millis(200),
                rssi_dbm: -44.0,
            },
        ];

        let mut rec = CsvRecorder::create(&path).unwrap();
        for s in &original {
            rec.write(s).unwrap();
        }

        let mut src = ReplaySource::from_path(&path).unwrap();
        assert_eq!(collect_all(&mut src), original);

        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn labeled_round_trip_keeps_labels() {
        let path = std::env::temp_dir().join("wifi_motion_labeled_roundtrip_test.csv");

        let first = Sample {
            timestamp: Duration::from_millis(0),
            rssi_dbm: -41.0,
        };
        let second = Sample {
            timestamp: Duration::from_millis(200),
            rssi_dbm: -44.0,
        };

        let mut rec = CsvRecorder::create(&path).unwrap();
        rec.write_labeled(&first, Label::Still).unwrap();
        rec.write_labeled(&second, Label::Motion).unwrap();

        let rows = load_labeled(&path).unwrap();
        assert_eq!(
            rows,
            vec![
                LabeledSample {
                    sample: first,
                    label: Some(Label::Still)
                },
                LabeledSample {
                    sample: second,
                    label: Some(Label::Motion)
                },
            ]
        );

        std::fs::remove_file(&path).ok();
    }
}
