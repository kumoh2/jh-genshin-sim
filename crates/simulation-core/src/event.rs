use crate::id::{ActionId, AttackId, BuffId, CharacterId, EnemyId, ParticleId, StatusId};

/// Secondary event ordering key. Lower values execute first.
///
/// Combat-specific priorities are deliberately not defined in Phase 1: they
/// must be backed by research and explicit ordering tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventPriority(u16);

impl EventPriority {
    pub const DEFAULT: Self = Self(1_000);

    #[must_use]
    pub const fn new(value: u16) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn value(self) -> u16 {
        self.0
    }
}

impl Default for EventPriority {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// High-level event categories required by the V1 architecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventKind {
    ActionStart,
    ActionEnd,
    AttackHit,
    ElementApplication,
    Reaction,
    Damage,
    ParticleSpawn,
    ParticleReceive,
    EnergyGain,
    BuffApply,
    BuffExpire,
    DebuffApply,
    DebuffExpire,
    CooldownStart,
    CooldownReady,
    CharacterSwap,
    SummonTick,
    OffFieldAttack,
    HpChange,
    ShieldChange,
    StatusApply,
    StatusExpire,
    Marker,
}

/// A stable runtime entity reference without a string lookup in the hot path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntityRef {
    Character(CharacterId),
    Enemy(EnemyId),
    System,
}

/// Typed provenance for the domain object that produced an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventReference {
    None,
    Action(ActionId),
    Attack(AttackId),
    Buff(BuffId),
    Status(StatusId),
    Particle(ParticleId),
    /// Test and development marker. It is not a combat-data identifier.
    Marker(u32),
}

/// Minimal event payload for the Phase 1 engine.
///
/// Later phases may add typed payload stores keyed by `EventReference`; the
/// scheduler does not inspect payload meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DomainEvent {
    kind: EventKind,
    source: Option<EntityRef>,
    target: Option<EntityRef>,
    reference: EventReference,
}

impl DomainEvent {
    #[must_use]
    pub const fn new(kind: EventKind) -> Self {
        Self {
            kind,
            source: None,
            target: None,
            reference: EventReference::None,
        }
    }

    #[must_use]
    pub const fn marker(value: u32) -> Self {
        Self::new(EventKind::Marker).with_reference(EventReference::Marker(value))
    }

    #[must_use]
    pub const fn with_source(mut self, source: EntityRef) -> Self {
        self.source = Some(source);
        self
    }

    #[must_use]
    pub const fn with_target(mut self, target: EntityRef) -> Self {
        self.target = Some(target);
        self
    }

    #[must_use]
    pub const fn with_reference(mut self, reference: EventReference) -> Self {
        self.reference = reference;
        self
    }

    #[must_use]
    pub const fn kind(self) -> EventKind {
        self.kind
    }

    #[must_use]
    pub const fn source(self) -> Option<EntityRef> {
        self.source
    }

    #[must_use]
    pub const fn target(self) -> Option<EntityRef> {
        self.target
    }

    #[must_use]
    pub const fn reference(self) -> EventReference {
        self.reference
    }
}

impl Default for DomainEvent {
    fn default() -> Self {
        Self::new(EventKind::Marker)
    }
}
