//! Deterministic, UI-independent foundations for the combat simulator.
//!
//! Phase 1 intentionally contains no guessed combat constants or formulas. It
//! establishes the frame clock, typed identifiers, event queue, timeline, and
//! structured rotation model that later combat-rule modules will use.

pub mod engine;
pub mod event;
pub mod frame;
pub mod id;
pub mod queue;
pub mod rotation;
pub mod timeline;

pub use engine::{EngineError, EventEngine, RunSummary};
pub use event::{DomainEvent, EntityRef, EventKind, EventPriority, EventReference};
pub use frame::{Frame, FRAMES_PER_SECOND};
pub use id::{
    ActionId, AttackId, BuffId, BuildId, CharacterId, EnemyId, EventId, IcdGroupId, IcdTagId,
    ParticleId, StatusId,
};
pub use rotation::{Action, ActionKind, Rotation};
pub use timeline::{Timeline, TimelineEntry, TraceMode};
