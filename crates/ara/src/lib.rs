//! ARA-style host layer, modelled from the public ARA 2 concept only.
//!
//! This crate is our own host-side document model: audio sources, a musical
//! context, time selections and edits that a plug-in exchange would carry.
//! It does not include or link any ARA SDK (that ships under its own licence
//! agreement), and it is not wire-compatible with ARA plug-ins. Within those
//! limits it does the host's job: validate selections against sources, keep
//! the document serialisable, and apply edits to sample buffers.

use serde::{Deserialize, Serialize};

/// One audio source the host knows about.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioSource {
    pub id: String,
    pub channels: u16,
    pub sample_rate: u32,
    pub length_samples: u64,
}

/// The musical context a source is interpreted in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MusicalContext {
    pub tempo: f64,
    pub signature: (u8, u8),
}

impl Default for MusicalContext {
    fn default() -> Self {
        Self {
            tempo: 120.0,
            signature: (4, 4),
        }
    }
}

/// A sample range inside one source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    pub source_id: String,
    pub start_sample: u64,
    pub end_sample: u64,
}

/// One edit, addressed to a selection-sized range of one source.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edit {
    pub source_id: String,
    pub start_sample: u64,
    pub end_sample: u64,
    pub kind: EditKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EditKind {
    /// Scale the range by a gain in decibels.
    GainDb(f32),
    /// Silence the range.
    Mute,
}

/// Errors from document edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AraError {
    UnknownSource(String),
    BadRange,
    OutOfBounds,
    BadContext,
    BadJson(String),
}

impl std::fmt::Display for AraError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownSource(id) => write!(f, "unknown audio source {id}"),
            Self::BadRange => write!(f, "a selection needs start < end"),
            Self::OutOfBounds => write!(f, "selection exceeds the audio source"),
            Self::BadContext => write!(f, "tempo must be between 20 and 999"),
            Self::BadJson(err) => write!(f, "cannot read the ARA document: {err}"),
        }
    }
}

impl std::error::Error for AraError {}

/// The host document: sources, context, selections and edits.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub sources: Vec<AudioSource>,
    pub context: MusicalContext,
    pub selections: Vec<Selection>,
    pub edits: Vec<Edit>,
}

impl Document {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_source(&mut self, source: AudioSource) {
        self.sources.push(source);
    }

    pub fn set_context(&mut self, context: MusicalContext) -> Result<(), AraError> {
        if !(20.0..=999.0).contains(&context.tempo) {
            return Err(AraError::BadContext);
        }
        self.context = context;
        Ok(())
    }

    fn validate_range(
        &self,
        source_id: &str,
        start_sample: u64,
        end_sample: u64,
    ) -> Result<(), AraError> {
        let source = self
            .sources
            .iter()
            .find(|s| s.id == source_id)
            .ok_or_else(|| AraError::UnknownSource(source_id.to_string()))?;
        if end_sample <= start_sample {
            return Err(AraError::BadRange);
        }
        if end_sample > source.length_samples {
            return Err(AraError::OutOfBounds);
        }
        Ok(())
    }

    pub fn add_selection(&mut self, selection: Selection) -> Result<(), AraError> {
        self.validate_range(
            &selection.source_id,
            selection.start_sample,
            selection.end_sample,
        )?;
        self.selections.push(selection);
        Ok(())
    }

    pub fn add_edit(&mut self, edit: Edit) -> Result<(), AraError> {
        self.validate_range(&edit.source_id, edit.start_sample, edit.end_sample)?;
        self.edits.push(edit);
        Ok(())
    }

    /// Apply every edit for `source_id` to mono samples, in document order.
    /// Overlapping edits compound. Ranges outside the buffer are clipped.
    pub fn apply_edits(&self, source_id: &str, samples: &mut [f32]) {
        for edit in self.edits.iter().filter(|e| e.source_id == source_id) {
            let start = (edit.start_sample as usize).min(samples.len());
            let end = (edit.end_sample as usize).min(samples.len());
            match edit.kind {
                EditKind::GainDb(db) => {
                    let gain = 10f32.powf(db / 20.0);
                    for sample in &mut samples[start..end] {
                        *sample *= gain;
                    }
                }
                EditKind::Mute => {
                    samples[start..end].fill(0.0);
                }
            }
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn from_json(text: &str) -> Result<Self, AraError> {
        serde_json::from_str(text).map_err(|e| AraError::BadJson(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Document {
        let mut doc = Document::new();
        doc.add_source(AudioSource {
            id: "take-1".to_string(),
            channels: 1,
            sample_rate: 44_100,
            length_samples: 44_100,
        });
        doc
    }

    #[test]
    fn selections_and_edits_are_validated() {
        let mut d = doc();
        d.add_selection(Selection {
            source_id: "take-1".into(),
            start_sample: 0,
            end_sample: 22050,
        })
        .unwrap();
        assert_eq!(
            d.add_selection(Selection {
                source_id: "take-1".into(),
                start_sample: 100,
                end_sample: 100,
            }),
            Err(AraError::BadRange)
        );
        assert_eq!(
            d.add_selection(Selection {
                source_id: "take-1".into(),
                start_sample: 0,
                end_sample: 44_101,
            }),
            Err(AraError::OutOfBounds)
        );
        assert!(matches!(
            d.add_edit(Edit {
                source_id: "nope".into(),
                start_sample: 0,
                end_sample: 10,
                kind: EditKind::Mute,
            }),
            Err(AraError::UnknownSource(_))
        ));
        assert_eq!(
            d.set_context(MusicalContext {
                tempo: 5.0,
                signature: (4, 4),
            }),
            Err(AraError::BadContext)
        );
    }

    #[test]
    fn gain_and_mute_edits_change_only_their_range() {
        let mut d = doc();
        d.add_edit(Edit {
            source_id: "take-1".into(),
            start_sample: 0,
            end_sample: 4,
            kind: EditKind::GainDb(-6.0206),
        })
        .unwrap();
        d.add_edit(Edit {
            source_id: "take-1".into(),
            start_sample: 6,
            end_sample: 8,
            kind: EditKind::Mute,
        })
        .unwrap();
        let mut samples = vec![0.8f32; 8];
        d.apply_edits("take-1", &mut samples);
        assert!(samples[0] < 0.5 && samples[0] > 0.3, "{}", samples[0]);
        assert_eq!(samples[4], 0.8);
        assert_eq!(samples[6], 0.0);
        assert_eq!(samples[7], 0.0);
        let mut other = vec![0.8f32; 8];
        d.apply_edits("other", &mut other);
        assert_eq!(other, vec![0.8; 8]);
    }

    #[test]
    fn document_json_round_trips() {
        let mut d = doc();
        d.set_context(MusicalContext {
            tempo: 140.0,
            signature: (3, 4),
        })
        .unwrap();
        d.add_selection(Selection {
            source_id: "take-1".into(),
            start_sample: 10,
            end_sample: 20,
        })
        .unwrap();
        let back = Document::from_json(&d.to_json()).unwrap();
        assert_eq!(back, d);
        assert!(Document::from_json("nope").is_err());
    }
}
