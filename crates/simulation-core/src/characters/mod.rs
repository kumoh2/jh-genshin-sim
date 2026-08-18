pub(crate) mod bennett;
pub mod fischl;
pub(crate) mod nahida;
pub(crate) mod sucrose;
pub(crate) mod xiangling;
pub(crate) mod xingqiu;
pub(crate) mod zhongli;

use crate::event::EventKind;
use crate::simulation::{DamageElement, KnowledgeStatus};

/// One source-pinned hit relative to the start of a character action.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlannedHit {
    pub(crate) offset: u32,
    pub(crate) source_key: &'static str,
    pub(crate) element: DamageElement,
    pub(crate) multiplier: f64,
    pub(crate) additive_health_ratio: f64,
}

impl PlannedHit {
    pub(crate) const fn new(
        offset: u32,
        source_key: &'static str,
        element: DamageElement,
        multiplier: f64,
    ) -> Self {
        Self {
            offset,
            source_key,
            element,
            multiplier,
            additive_health_ratio: 0.0,
        }
    }

    pub(crate) const fn with_additive_health_ratio(mut self, ratio: f64) -> Self {
        self.additive_health_ratio = ratio;
        self
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum PlannedReference {
    Attack(usize),
    Status,
}

/// A non-damage domain event relative to the start of a character action.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlannedEvent {
    pub(crate) offset: u32,
    pub(crate) kind: EventKind,
    pub(crate) reference: PlannedReference,
}

impl PlannedEvent {
    pub(crate) const fn for_attack(
        offset: u32,
        kind: EventKind,
        hit_index: usize,
    ) -> Self {
        Self {
            offset,
            kind,
            reference: PlannedReference::Attack(hit_index),
        }
    }

    pub(crate) const fn for_status(offset: u32, kind: EventKind) -> Self {
        Self {
            offset,
            kind,
            reference: PlannedReference::Status,
        }
    }
}

/// Source-pinned action data before party-owned identifiers and absolute frames
/// are assigned by the orchestrator.
#[derive(Debug, Clone)]
pub(crate) struct CharacterActionPlan {
    pub(crate) lockout_frames: u32,
    pub(crate) hits: Vec<PlannedHit>,
    pub(crate) events: Vec<PlannedEvent>,
}

impl CharacterActionPlan {
    pub(crate) const fn new(
        lockout_frames: u32,
        hits: Vec<PlannedHit>,
        events: Vec<PlannedEvent>,
    ) -> Self {
        Self {
            lockout_frames,
            hits,
            events,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum CharacterWarningKind {
    Assumption,
    TodoResearch,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CharacterWarningMetadata {
    pub(crate) kind: CharacterWarningKind,
    pub(crate) code: &'static str,
    pub(crate) message: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CharacterProvenanceMetadata {
    pub(crate) status: KnowledgeStatus,
    pub(crate) source_urls: &'static [&'static str],
    pub(crate) note: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CharacterMetadata {
    pub(crate) provenance: CharacterProvenanceMetadata,
    pub(crate) warning: Option<CharacterWarningMetadata>,
}

pub(crate) fn talent_value(values: &[f64; 10], talent_level: u8) -> f64 {
    values[usize::from(talent_level - 1)]
}
