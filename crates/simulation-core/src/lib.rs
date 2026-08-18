//! Deterministic, UI-independent foundations for the combat simulator.
//!
//! Phase 1 establishes the frame clock, typed identifiers, event queue,
//! timeline, and structured rotation model. The Phase 2 direct-hit module adds
//! only source-backed, user-input expected-damage factors; it does not infer
//! character data, reactions, or action timing.

pub mod characters;
pub mod damage;
pub mod engine;
pub mod event;
pub mod frame;
pub mod id;
pub mod party;
pub mod queue;
pub mod rotation;
pub mod simulation;
pub mod timeline;

pub use characters::fischl::{
    oz_damage_frames as fischl_oz_damage_frames, simulate_fischl_oz,
    skill_multipliers as fischl_skill_multipliers, FischlOzError, FischlOzInput,
};
pub use damage::{
    calculate_direct_expected_damage, BaseDamageTerm, CritBreakdown, DefenseBreakdown,
    DirectHitError, DirectHitInput, DirectHitResult, DirectHitWarning, FormulaBreakdown,
    ResistanceBranch, ResistanceBreakdown, ResolvedBaseTerm, ScalingStat,
    DIRECT_HIT_FORMULA_SOURCE_CHECKED_AT, DIRECT_HIT_FORMULA_SOURCE_URL,
};
pub use engine::{EngineError, EventEngine, RunSummary};
pub use event::{DomainEvent, EntityRef, EventKind, EventPriority, EventReference};
pub use frame::{Frame, FRAMES_PER_SECOND};
pub use id::{
    ActionId, AttackId, BuffId, BuildId, CharacterId, EnemyId, EventId, IcdGroupId, IcdTagId,
    ParticleId, StatusId,
};
pub use party::{
    simulate_party, CharacterDamageSummary, CharacterDataVersion, CharacterKey, ElementalRatios,
    InputValidationReason, OwnedDamageRecord, PartyDamageSourceSummary, PartyMemberInput,
    PartyMemberStats, PartyProvenance, PartySimulationError, PartySimulationInput,
    PartySimulationResult, PartyTargetInput, PartyVersions, PartyWarning, RotationActionRecord,
    SameFrameOrdering, Team, PARTY_DATA_ACCESSED_AT, PARTY_DATA_VERSION, PARTY_GAME_VERSION,
    PARTY_SCENARIO_KEY,
};
pub use rotation::{Action, ActionKind, Rotation};
pub use simulation::{
    CoverageStatus, DamageElement, DamageRecord, DamageSourceSummary, KnowledgeStatus,
    MechanicsCoverage, SimulationProvenance, SimulationResult, SimulationVersions,
};
pub use timeline::{Timeline, TimelineEntry, TraceMode};
