use crate::damage::{DirectHitWarning, FormulaBreakdown};
use crate::frame::Frame;
use crate::id::EventId;
use crate::timeline::TimelineEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnowledgeStatus {
    Known,
    Assumption,
    TodoResearch,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageStatus {
    Partial,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageElement {
    Physical,
    Pyro,
    Hydro,
    Electro,
    Cryo,
    Anemo,
    Geo,
    Dendro,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DamageRecord {
    pub event_id: EventId,
    pub frame: Frame,
    pub source_key: &'static str,
    pub element: DamageElement,
    pub multiplier: f64,
    pub expected_damage: f64,
    pub formula: FormulaBreakdown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DamageSourceSummary {
    pub source_key: &'static str,
    pub element: DamageElement,
    pub hit_count: usize,
    pub total_damage: f64,
    pub share: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MechanicsCoverage {
    pub status: CoverageStatus,
    pub implemented: Vec<&'static str>,
    pub unsupported: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulationVersions {
    pub game_version: &'static str,
    pub data_version: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulationProvenance {
    pub status: KnowledgeStatus,
    pub source_urls: Vec<&'static str>,
    pub accessed_date: &'static str,
    pub note: &'static str,
}

/// Canonical result returned by implemented character simulations.
///
/// DPS and every visible aggregate are derived from `damage_records`; callers
/// must not replace them with a benchmark or compatibility score.
#[derive(Debug, Clone, PartialEq)]
pub struct SimulationResult {
    pub character_key: &'static str,
    pub scenario_key: &'static str,
    pub input_hash: u64,
    pub duration_frames: Frame,
    pub total_damage: f64,
    pub system_damage: f64,
    pub dps: f64,
    pub max_hit: f64,
    pub damage_records: Vec<DamageRecord>,
    pub damage_sources: Vec<DamageSourceSummary>,
    pub timeline: Vec<TimelineEntry>,
    pub warnings: Vec<DirectHitWarning>,
    pub coverage: MechanicsCoverage,
    pub versions: SimulationVersions,
    pub provenance: SimulationProvenance,
}
