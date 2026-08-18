//! Canonical four-character, structured-rotation simulation.
//!
//! This first party slice composes source-pinned direct-damage actions inside
//! one deterministic [`EventEngine`]. Member stats are already-resolved
//! in-combat inputs. Dynamic buffs, reactions, elemental application/ICD,
//! energy, cooldowns, particles, hitlag, and equipment resolution are not
//! inferred by this module and remain explicit coverage gaps.

use core::fmt;

use crate::characters::{
    self, CharacterActionPlan, CharacterMetadata, CharacterWarningKind, PlannedHit,
    PlannedReference,
};
use crate::damage::{
    calculate_direct_expected_damage, BaseDamageTerm, DirectHitError, DirectHitInput,
    DirectHitWarning, ScalingStat,
};
use crate::engine::{EngineError, EventEngine};
use crate::event::{DomainEvent, EntityRef, EventKind, EventPriority, EventReference};
use crate::frame::{Frame, FRAMES_PER_SECOND};
use crate::id::{ActionId, AttackId, CharacterId, EnemyId, StatusId};
use crate::rotation::{ActionKind, Rotation};
use crate::simulation::{
    CoverageStatus, DamageElement, DamageRecord, KnowledgeStatus, MechanicsCoverage,
};
use crate::timeline::{TimelineEntry, TraceMode};

pub const PARTY_SCENARIO_KEY: &str = "party-structured-rotation-stationary-single-target-v1";
pub const PARTY_GAME_VERSION: &str = "7.0";
pub const PARTY_DATA_VERSION: &str = "gcsim-v2.44.2@3647a07a7cc3004bc1e79d9bb5f7444de20dceaa";
pub const PARTY_DATA_ACCESSED_AT: &str = "2026-08-18";

const ENEMY_ID: EnemyId = EnemyId::new(0);
const PARTY_SIZE: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CharacterKey {
    Fischl,
    Bennett,
    Xiangling,
    Sucrose,
    Xingqiu,
    Nahida,
    Zhongli,
}

impl CharacterKey {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fischl => "fischl",
            Self::Bennett => "bennett",
            Self::Xiangling => "xiangling",
            Self::Sucrose => "sucrose",
            Self::Xingqiu => "xingqiu",
            Self::Nahida => "nahida",
            Self::Zhongli => "zhongli",
        }
    }

    const fn tag(self) -> u8 {
        match self {
            Self::Fischl => 0,
            Self::Bennett => 1,
            Self::Xiangling => 2,
            Self::Sucrose => 3,
            Self::Xingqiu => 4,
            Self::Nahida => 5,
            Self::Zhongli => 6,
        }
    }
}

impl fmt::Display for CharacterKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Already-resolved in-combat offensive values for one member.
#[derive(Debug, Clone, PartialEq)]
pub struct PartyMemberStats {
    pub attacker_level: u16,
    pub total_attack: f64,
    pub max_health: f64,
    pub applicable_damage_bonus: f64,
    pub crit_rate: f64,
    pub crit_damage: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartyMemberInput {
    pub character: CharacterKey,
    pub constellation: u8,
    /// Talent level for the one supported Skill or Burst slice.
    pub talent_level: u8,
    pub stats: PartyMemberStats,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Team {
    pub members: [PartyMemberInput; PARTY_SIZE],
}

/// Resistance or resistance-reduction ratios for every damage element.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ElementalRatios {
    pub physical: f64,
    pub pyro: f64,
    pub hydro: f64,
    pub electro: f64,
    pub cryo: f64,
    pub anemo: f64,
    pub geo: f64,
    pub dendro: f64,
}

impl ElementalRatios {
    #[must_use]
    pub const fn for_element(&self, element: DamageElement) -> f64 {
        match element {
            DamageElement::Physical => self.physical,
            DamageElement::Pyro => self.pyro,
            DamageElement::Hydro => self.hydro,
            DamageElement::Electro => self.electro,
            DamageElement::Cryo => self.cryo,
            DamageElement::Anemo => self.anemo,
            DamageElement::Geo => self.geo,
            DamageElement::Dendro => self.dendro,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartyTargetInput {
    pub enemy_level: u16,
    pub target_damage_reduction: f64,
    pub defense_reduction: f64,
    pub defense_ignore: f64,
    pub resistances: ElementalRatios,
    pub resistance_reductions: ElementalRatios,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartySimulationInput {
    pub team: Team,
    pub rotation: Rotation,
    pub target: PartyTargetInput,
    pub initial_active: CharacterId,
    /// Explicit DPS denominator and trace end. It is never inferred from a
    /// benchmark or silently shortened to the last hit.
    pub measurement_end_frame: Frame,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OwnedDamageRecord {
    pub owner: CharacterId,
    pub character: CharacterKey,
    pub action_index: usize,
    pub record: DamageRecord,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CharacterDamageSummary {
    pub owner: CharacterId,
    pub character: CharacterKey,
    pub total_damage: f64,
    pub share: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartyDamageSourceSummary {
    pub owner: CharacterId,
    pub character: CharacterKey,
    pub source_key: &'static str,
    pub element: DamageElement,
    pub hit_count: usize,
    pub total_damage: f64,
    pub share: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RotationActionRecord {
    pub action_index: usize,
    pub actor: CharacterId,
    pub kind: ActionKind,
    pub start_frame: Frame,
    pub end_frame: Frame,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PartyWarning {
    DirectHit {
        owner: CharacterId,
        warning: DirectHitWarning,
    },
    Assumption {
        code: &'static str,
        message: &'static str,
    },
    TodoResearch {
        code: &'static str,
        message: &'static str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterDataVersion {
    pub character: CharacterKey,
    pub data_version: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyVersions {
    pub game_version: &'static str,
    /// Preserves Team slot order (0 through 3).
    pub character_data: Vec<CharacterDataVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyProvenance {
    pub character: CharacterKey,
    pub status: KnowledgeStatus,
    pub source_urls: Vec<&'static str>,
    pub accessed_date: &'static str,
    pub note: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SameFrameOrdering {
    pub primary_key: &'static str,
    pub secondary_key: &'static str,
    pub tertiary_key: &'static str,
    pub default_priority: u16,
    pub status: KnowledgeStatus,
    pub note: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartySimulationResult {
    pub scenario_key: &'static str,
    pub input_hash: u64,
    pub duration_frames: Frame,
    pub total_damage: f64,
    pub system_damage: f64,
    pub dps: f64,
    pub max_hit: f64,
    pub damage_records: Vec<OwnedDamageRecord>,
    pub character_summaries: Vec<CharacterDamageSummary>,
    pub source_summaries: Vec<PartyDamageSourceSummary>,
    pub rotation_records: Vec<RotationActionRecord>,
    pub timeline: Vec<TimelineEntry>,
    pub warnings: Vec<PartyWarning>,
    pub coverage: MechanicsCoverage,
    pub versions: PartyVersions,
    pub provenance: Vec<PartyProvenance>,
    pub ordering: SameFrameOrdering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputValidationReason {
    Zero,
    NonFinite,
    Negative,
    NegativeDamageMultiplier,
}

impl fmt::Display for InputValidationReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zero => formatter.write_str("must be greater than zero"),
            Self::NonFinite => formatter.write_str("must be finite"),
            Self::Negative => formatter.write_str("must not be negative"),
            Self::NegativeDamageMultiplier => formatter
                .write_str("produces a negative damage multiplier after target damage reduction"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PartySimulationError {
    DuplicateCharacter {
        character: CharacterKey,
    },
    InvalidInitialActive {
        requested: CharacterId,
    },
    EmptyRotation,
    InvalidActor {
        action_index: usize,
        actor: CharacterId,
    },
    InactiveActor {
        action_index: usize,
        actor: CharacterId,
        active: CharacterId,
    },
    InvalidSwapTarget {
        action_index: usize,
        target: CharacterId,
    },
    SwapToActive {
        action_index: usize,
        actor: CharacterId,
    },
    UnsupportedAction {
        action_index: usize,
        character: CharacterKey,
        kind: ActionKind,
    },
    RepeatedCharacterAction {
        action_index: usize,
        character: CharacterKey,
    },
    UnsupportedConstellation {
        member_index: usize,
        character: CharacterKey,
        requested: u8,
    },
    TalentLevelOutOfRange {
        member_index: usize,
        character: CharacterKey,
        requested: u8,
    },
    InvalidMemberField {
        member_index: usize,
        character: CharacterKey,
        field: &'static str,
        reason: InputValidationReason,
    },
    InvalidTargetField {
        field: &'static str,
        reason: InputValidationReason,
    },
    AscensionPassiveUnavailable {
        member_index: usize,
        character: CharacterKey,
        attacker_level: u16,
        required_level: u16,
    },
    MeasurementEndIsZero,
    RotationBeyondMeasurement {
        action_index: usize,
        end_frame: Frame,
        measurement_end_frame: Frame,
    },
    EventBeyondMeasurement {
        action_index: usize,
        event_frame: Frame,
        measurement_end_frame: Frame,
    },
    FrameOverflow {
        action_index: usize,
    },
    IdentifierExhausted {
        kind: &'static str,
    },
    Damage {
        action_index: usize,
        error: DirectHitError,
    },
    Engine(EngineError),
}

impl fmt::Display for PartySimulationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateCharacter { character } => {
                write!(formatter, "duplicate party character: {character}")
            }
            Self::InvalidInitialActive { requested } => write!(
                formatter,
                "initial active character {} is outside party slots 0 through 3",
                requested.value()
            ),
            Self::EmptyRotation => formatter.write_str("party rotation must contain an action"),
            Self::InvalidActor {
                action_index,
                actor,
            } => write!(
                formatter,
                "rotation action {action_index} actor {} is outside party slots 0 through 3",
                actor.value()
            ),
            Self::InactiveActor {
                action_index,
                actor,
                active,
            } => write!(
                formatter,
                "rotation action {action_index} uses actor {} while active slot is {}",
                actor.value(),
                active.value()
            ),
            Self::InvalidSwapTarget {
                action_index,
                target,
            } => write!(
                formatter,
                "rotation action {action_index} swap target {} is outside party slots 0 through 3",
                target.value()
            ),
            Self::SwapToActive {
                action_index,
                actor,
            } => write!(
                formatter,
                "rotation action {action_index} cannot swap slot {} to itself",
                actor.value()
            ),
            Self::UnsupportedAction {
                action_index,
                character,
                kind,
            } => write!(
                formatter,
                "rotation action {action_index} ({kind:?}) is unsupported for {character}"
            ),
            Self::RepeatedCharacterAction {
                action_index,
                character,
            } => write!(
                formatter,
                "rotation action {action_index} repeats {character}'s combat action; each source-pinned character slice may execute once per party run"
            ),
            Self::UnsupportedConstellation {
                member_index,
                character,
                requested,
            } => write!(
                formatter,
                "party member {member_index} {character} constellation {requested} is unsupported; this party slice implements C0 only"
            ),
            Self::TalentLevelOutOfRange {
                member_index,
                character,
                requested,
            } => write!(
                formatter,
                "party member {member_index} {character} talent level must be between 1 and 10 (received {requested})"
            ),
            Self::InvalidMemberField {
                member_index,
                character,
                field,
                reason,
            } => write!(
                formatter,
                "party member {member_index} {character} field {field} {reason}"
            ),
            Self::InvalidTargetField { field, reason } => {
                write!(formatter, "party target field {field} {reason}")
            }
            Self::AscensionPassiveUnavailable {
                member_index,
                character,
                attacker_level,
                required_level,
            } => write!(
                formatter,
                "party member {member_index} {character} level {attacker_level} cannot use this A4 slice; level {required_level} or higher is required because ascension is not a separate input"
            ),
            Self::MeasurementEndIsZero => {
                formatter.write_str("measurement_end_frame must be greater than zero")
            }
            Self::RotationBeyondMeasurement {
                action_index,
                end_frame,
                measurement_end_frame,
            } => write!(
                formatter,
                "rotation action {action_index} ends at {end_frame}, beyond measurement end {measurement_end_frame}"
            ),
            Self::EventBeyondMeasurement {
                action_index,
                event_frame,
                measurement_end_frame,
            } => write!(
                formatter,
                "rotation action {action_index} schedules an event at {event_frame}, beyond measurement end {measurement_end_frame}"
            ),
            Self::FrameOverflow { action_index } => {
                write!(formatter, "rotation action {action_index} overflows the frame range")
            }
            Self::IdentifierExhausted { kind } => {
                write!(formatter, "{kind} identifier space exhausted")
            }
            Self::Damage {
                action_index,
                error,
            } => write!(formatter, "rotation action {action_index} damage error: {error}"),
            Self::Engine(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for PartySimulationError {}

impl From<EngineError> for PartySimulationError {
    fn from(error: EngineError) -> Self {
        Self::Engine(error)
    }
}

#[derive(Debug, Clone, Copy)]
struct PlannedHit {
    offset: u32,
    source_key: &'static str,
    element: DamageElement,
    multiplier: f64,
    additive_health_ratio: f64,
}

#[derive(Debug, Clone, Copy)]
enum PlannedReference {
    Attack(usize),
    Status,
}

#[derive(Debug, Clone, Copy)]
struct PlannedEvent {
    offset: u32,
    kind: EventKind,
    reference: PlannedReference,
}

#[derive(Debug, Clone)]
struct CharacterActionPlan {
    lockout_frames: u32,
    hits: Vec<PlannedHit>,
    events: Vec<PlannedEvent>,
}

#[derive(Debug, Default)]
struct IdAllocator {
    next_action: u32,
    next_attack: u32,
    next_status: u32,
}

impl IdAllocator {
    fn action(&mut self) -> Result<ActionId, PartySimulationError> {
        let id = ActionId::new(self.next_action);
        self.next_action = self
            .next_action
            .checked_add(1)
            .ok_or(PartySimulationError::IdentifierExhausted { kind: "action" })?;
        Ok(id)
    }

    fn attack(&mut self) -> Result<AttackId, PartySimulationError> {
        let id = AttackId::new(self.next_attack);
        self.next_attack = self
            .next_attack
            .checked_add(1)
            .ok_or(PartySimulationError::IdentifierExhausted { kind: "attack" })?;
        Ok(id)
    }

    fn status(&mut self) -> Result<StatusId, PartySimulationError> {
        let id = StatusId::new(self.next_status);
        self.next_status = self
            .next_status
            .checked_add(1)
            .ok_or(PartySimulationError::IdentifierExhausted { kind: "status" })?;
        Ok(id)
    }
}

/// Simulates one explicitly measured, exactly four-member structured rotation.
///
/// Logical actions are never reordered. Every character action is compiled as
/// relative events into one `EventEngine`; therefore event IDs and same-frame
/// ordering are global to the party run rather than local to character slices.
pub fn simulate_party(
    input: &PartySimulationInput,
) -> Result<PartySimulationResult, PartySimulationError> {
    validate_input(input)?;

    let mut engine = EventEngine::new(TraceMode::Events);
    let mut ids = IdAllocator::default();
    let mut active = input.initial_active;
    let mut cursor = Frame::ZERO;
    let mut rotation_records = Vec::with_capacity(input.rotation.len());
    let mut damage_records = Vec::new();
    let mut warnings = initial_warnings(input);
    let mut character_action_used = [false; PARTY_SIZE];

    for (action_index, action) in input.rotation.actions().iter().copied().enumerate() {
        let actor = action.actor();
        validate_slot(actor, action_index)?;
        if actor != active {
            return Err(PartySimulationError::InactiveActor {
                action_index,
                actor,
                active,
            });
        }

        let start_frame = cursor;
        match action.kind() {
            ActionKind::Wait { frames } => {
                cursor = checked_rebase(start_frame, frames.value(), action_index)?;
                ensure_rotation_within_measurement(input, action_index, cursor)?;
            }
            ActionKind::Swap { to } => {
                validate_swap_target(to, action_index)?;
                if to == active {
                    return Err(PartySimulationError::SwapToActive {
                        action_index,
                        actor: active,
                    });
                }
                let action_id = ids.action()?;
                engine.schedule(
                    cursor,
                    EventPriority::DEFAULT,
                    DomainEvent::new(EventKind::CharacterSwap)
                        .with_source(EntityRef::Character(active))
                        .with_target(EntityRef::Character(to))
                        .with_reference(EventReference::Action(action_id)),
                )?;
                active = to;
            }
            kind => {
                let member_index = usize::from(actor.value());
                let member = &input.team.members[member_index];
                if character_action_used[member_index] {
                    return Err(PartySimulationError::RepeatedCharacterAction {
                        action_index,
                        character: member.character,
                    });
                }
                let plan = plan_action(member, kind, action_index)?;
                cursor = compile_action(
                    input,
                    &mut engine,
                    &mut ids,
                    member,
                    actor,
                    action_index,
                    start_frame,
                    &plan,
                    &mut damage_records,
                    &mut warnings,
                )?;
                character_action_used[member_index] = true;
            }
        }

        rotation_records.push(RotationActionRecord {
            action_index,
            actor,
            kind: action.kind(),
            start_frame,
            end_frame: cursor,
        });
    }

    engine.run_until(input.measurement_end_frame, |_, _| Ok(()))?;
    damage_records.sort_by_key(|owned| (owned.record.frame, owned.record.event_id));

    let total_damage = damage_records
        .iter()
        .map(|owned| owned.record.expected_damage)
        .sum::<f64>();
    let system_damage = 0.0;
    let max_hit = damage_records
        .iter()
        .map(|owned| owned.record.expected_damage)
        .fold(0.0, f64::max);
    let dps = total_damage * f64::from(FRAMES_PER_SECOND)
        / f64::from(input.measurement_end_frame.value());

    Ok(PartySimulationResult {
        scenario_key: PARTY_SCENARIO_KEY,
        input_hash: hash_input(input),
        duration_frames: input.measurement_end_frame,
        total_damage,
        system_damage,
        dps,
        max_hit,
        character_summaries: summarize_characters(&input.team, &damage_records, total_damage),
        source_summaries: summarize_sources(&damage_records, total_damage),
        damage_records,
        rotation_records,
        timeline: engine.timeline().entries().to_vec(),
        warnings,
        coverage: party_coverage(),
        versions: PartyVersions {
            game_version: PARTY_GAME_VERSION,
            character_data: input
                .team
                .members
                .iter()
                .map(|member| CharacterDataVersion {
                    character: member.character,
                    data_version: PARTY_DATA_VERSION,
                })
                .collect(),
        },
        provenance: input
            .team
            .members
            .iter()
            .map(|member| provenance_for(member.character))
            .collect(),
        ordering: SameFrameOrdering {
            primary_key: "frame",
            secondary_key: "priority",
            tertiary_key: "eventId",
            default_priority: EventPriority::DEFAULT.value(),
            status: KnowledgeStatus::Assumption,
            note: "All currently implemented party events use priority 1000. Equal-frame events therefore execute by global insertion EventId. Combat-specific priorities remain TODO_RESEARCH.",
        },
    })
}

fn validate_input(input: &PartySimulationInput) -> Result<(), PartySimulationError> {
    if input.measurement_end_frame == Frame::ZERO {
        return Err(PartySimulationError::MeasurementEndIsZero);
    }
    if input.rotation.is_empty() {
        return Err(PartySimulationError::EmptyRotation);
    }
    if usize::from(input.initial_active.value()) >= PARTY_SIZE {
        return Err(PartySimulationError::InvalidInitialActive {
            requested: input.initial_active,
        });
    }
    validate_target(&input.target)?;

    for (member_index, member) in input.team.members.iter().enumerate() {
        if member.constellation != 0 {
            return Err(PartySimulationError::UnsupportedConstellation {
                member_index,
                character: member.character,
                requested: member.constellation,
            });
        }
        if !(1..=10).contains(&member.talent_level) {
            return Err(PartySimulationError::TalentLevelOutOfRange {
                member_index,
                character: member.character,
                requested: member.talent_level,
            });
        }
        if member.character == CharacterKey::Zhongli && member.stats.attacker_level < 70 {
            return Err(PartySimulationError::AscensionPassiveUnavailable {
                member_index,
                character: member.character,
                attacker_level: member.stats.attacker_level,
                required_level: 70,
            });
        }
        validate_member(member_index, member, &input.target)?;
        validate_member_formula(input, member_index, member)?;
        if input.team.members[..member_index]
            .iter()
            .any(|previous| previous.character == member.character)
        {
            return Err(PartySimulationError::DuplicateCharacter {
                character: member.character,
            });
        }
    }
    Ok(())
}

fn validate_member_formula(
    input: &PartySimulationInput,
    member_index: usize,
    member: &PartyMemberInput,
) -> Result<(), PartySimulationError> {
    let plan = match member.character {
        CharacterKey::Fischl => plan_fischl(member.talent_level),
        CharacterKey::Bennett => plan_bennett(member.talent_level),
        CharacterKey::Xiangling => plan_xiangling(member.talent_level),
        CharacterKey::Sucrose => plan_sucrose(member.talent_level),
        CharacterKey::Xingqiu => plan_xingqiu(member.talent_level),
        CharacterKey::Nahida => plan_nahida(member.talent_level),
        CharacterKey::Zhongli => plan_zhongli(member.talent_level),
    };
    for planned in &plan.hits {
        if let Err(error) = calculate_planned_hit(input, member, planned) {
            return Err(member_formula_error(member_index, member, error));
        }
    }
    Ok(())
}

fn member_formula_error(
    member_index: usize,
    member: &PartyMemberInput,
    error: DirectHitError,
) -> PartySimulationError {
    let (field, reason) = match error {
        DirectHitError::EmptyBaseTerms => ("resolved_base_terms", InputValidationReason::Zero),
        DirectHitError::ZeroLevel { field } => (field, InputValidationReason::Zero),
        DirectHitError::NonFinite { field } => (field, InputValidationReason::NonFinite),
        DirectHitError::Negative { field, .. } => (field, InputValidationReason::Negative),
        DirectHitError::NegativeDamageMultiplier { .. } => (
            "resolved_damage_multiplier",
            InputValidationReason::NegativeDamageMultiplier,
        ),
        DirectHitError::InvalidDefenseDenominator { denominator } => {
            let reason = if !denominator.is_finite() {
                InputValidationReason::NonFinite
            } else if denominator < 0.0 {
                InputValidationReason::Negative
            } else {
                InputValidationReason::Zero
            };
            ("resolved_defense_denominator", reason)
        }
        DirectHitError::NonFiniteResult { stage } => {
            let field = match stage {
                "damage multiplier" => "resolved_damage_multiplier",
                "defense denominator" => "resolved_defense_denominator",
                _ => stage,
            };
            (field, InputValidationReason::NonFinite)
        }
    };
    PartySimulationError::InvalidMemberField {
        member_index,
        character: member.character,
        field,
        reason,
    }
}

fn validate_member(
    member_index: usize,
    member: &PartyMemberInput,
    target: &PartyTargetInput,
) -> Result<(), PartySimulationError> {
    if member.stats.attacker_level == 0 {
        return Err(PartySimulationError::InvalidMemberField {
            member_index,
            character: member.character,
            field: "attacker_level",
            reason: InputValidationReason::Zero,
        });
    }
    validate_member_non_negative(
        member_index,
        member,
        "total_attack",
        member.stats.total_attack,
    )?;
    validate_member_non_negative(member_index, member, "max_health", member.stats.max_health)?;
    validate_member_finite(
        member_index,
        member,
        "applicable_damage_bonus",
        member.stats.applicable_damage_bonus,
    )?;
    validate_member_finite(member_index, member, "crit_rate", member.stats.crit_rate)?;
    validate_member_non_negative(
        member_index,
        member,
        "crit_damage",
        member.stats.crit_damage,
    )?;
    if 1.0 + member.stats.applicable_damage_bonus - target.target_damage_reduction < 0.0 {
        return Err(PartySimulationError::InvalidMemberField {
            member_index,
            character: member.character,
            field: "applicable_damage_bonus",
            reason: InputValidationReason::NegativeDamageMultiplier,
        });
    }
    Ok(())
}

fn validate_member_finite(
    member_index: usize,
    member: &PartyMemberInput,
    field: &'static str,
    value: f64,
) -> Result<(), PartySimulationError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(PartySimulationError::InvalidMemberField {
            member_index,
            character: member.character,
            field,
            reason: InputValidationReason::NonFinite,
        })
    }
}

fn validate_member_non_negative(
    member_index: usize,
    member: &PartyMemberInput,
    field: &'static str,
    value: f64,
) -> Result<(), PartySimulationError> {
    validate_member_finite(member_index, member, field, value)?;
    if value < 0.0 {
        Err(PartySimulationError::InvalidMemberField {
            member_index,
            character: member.character,
            field,
            reason: InputValidationReason::Negative,
        })
    } else {
        Ok(())
    }
}

fn validate_target(target: &PartyTargetInput) -> Result<(), PartySimulationError> {
    if target.enemy_level == 0 {
        return Err(PartySimulationError::InvalidTargetField {
            field: "enemy_level",
            reason: InputValidationReason::Zero,
        });
    }
    validate_target_finite("target_damage_reduction", target.target_damage_reduction)?;
    validate_target_non_negative("defense_reduction", target.defense_reduction)?;
    validate_target_non_negative("defense_ignore", target.defense_ignore)?;
    validate_elemental_ratios("resistances", &target.resistances)?;
    validate_elemental_ratios("resistance_reductions", &target.resistance_reductions)
}

fn validate_elemental_ratios(
    prefix: &'static str,
    values: &ElementalRatios,
) -> Result<(), PartySimulationError> {
    let fields = if prefix == "resistances" {
        [
            "resistances.physical",
            "resistances.pyro",
            "resistances.hydro",
            "resistances.electro",
            "resistances.cryo",
            "resistances.anemo",
            "resistances.geo",
            "resistances.dendro",
        ]
    } else {
        [
            "resistance_reductions.physical",
            "resistance_reductions.pyro",
            "resistance_reductions.hydro",
            "resistance_reductions.electro",
            "resistance_reductions.cryo",
            "resistance_reductions.anemo",
            "resistance_reductions.geo",
            "resistance_reductions.dendro",
        ]
    };
    for (field, value) in fields.into_iter().zip([
        values.physical,
        values.pyro,
        values.hydro,
        values.electro,
        values.cryo,
        values.anemo,
        values.geo,
        values.dendro,
    ]) {
        validate_target_finite(field, value)?;
    }
    Ok(())
}

fn validate_target_finite(field: &'static str, value: f64) -> Result<(), PartySimulationError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(PartySimulationError::InvalidTargetField {
            field,
            reason: InputValidationReason::NonFinite,
        })
    }
}

fn validate_target_non_negative(
    field: &'static str,
    value: f64,
) -> Result<(), PartySimulationError> {
    validate_target_finite(field, value)?;
    if value < 0.0 {
        Err(PartySimulationError::InvalidTargetField {
            field,
            reason: InputValidationReason::Negative,
        })
    } else {
        Ok(())
    }
}

fn validate_slot(actor: CharacterId, action_index: usize) -> Result<(), PartySimulationError> {
    if usize::from(actor.value()) < PARTY_SIZE {
        Ok(())
    } else {
        Err(PartySimulationError::InvalidActor {
            action_index,
            actor,
        })
    }
}

fn validate_swap_target(
    target: CharacterId,
    action_index: usize,
) -> Result<(), PartySimulationError> {
    if usize::from(target.value()) < PARTY_SIZE {
        Ok(())
    } else {
        Err(PartySimulationError::InvalidSwapTarget {
            action_index,
            target,
        })
    }
}

fn ensure_rotation_within_measurement(
    input: &PartySimulationInput,
    action_index: usize,
    end_frame: Frame,
) -> Result<(), PartySimulationError> {
    if end_frame <= input.measurement_end_frame {
        Ok(())
    } else {
        Err(PartySimulationError::RotationBeyondMeasurement {
            action_index,
            end_frame,
            measurement_end_frame: input.measurement_end_frame,
        })
    }
}

fn checked_rebase(
    start_frame: Frame,
    offset: u32,
    action_index: usize,
) -> Result<Frame, PartySimulationError> {
    start_frame
        .checked_add(offset)
        .ok_or(PartySimulationError::FrameOverflow { action_index })
}

fn plan_action(
    member: &PartyMemberInput,
    kind: ActionKind,
    action_index: usize,
) -> Result<CharacterActionPlan, PartySimulationError> {
    let plan = match (member.character, kind) {
        (CharacterKey::Fischl, ActionKind::Skill { variant: 0 }) => {
            plan_fischl(member.talent_level)
        }
        (CharacterKey::Bennett, ActionKind::Burst) => plan_bennett(member.talent_level),
        (CharacterKey::Xiangling, ActionKind::Burst) => plan_xiangling(member.talent_level),
        (CharacterKey::Sucrose, ActionKind::Skill { variant: 0 }) => {
            plan_sucrose(member.talent_level)
        }
        (CharacterKey::Xingqiu, ActionKind::Skill { variant: 0 }) => {
            plan_xingqiu(member.talent_level)
        }
        (CharacterKey::Nahida, ActionKind::Skill { variant: 0 }) => {
            plan_nahida(member.talent_level)
        }
        (CharacterKey::Zhongli, ActionKind::Burst) => plan_zhongli(member.talent_level),
        _ => {
            return Err(PartySimulationError::UnsupportedAction {
                action_index,
                character: member.character,
                kind,
            });
        }
    };
    Ok(plan)
}

fn talent_value(values: &[f64; 10], talent_level: u8) -> f64 {
    values[usize::from(talent_level - 1)]
}

fn hit(
    offset: u32,
    source_key: &'static str,
    element: DamageElement,
    multiplier: f64,
) -> PlannedHit {
    PlannedHit {
        offset,
        source_key,
        element,
        multiplier,
        additive_health_ratio: 0.0,
    }
}

fn plan_fischl(talent_level: u8) -> CharacterActionPlan {
    let (summon_multiplier, oz_multiplier) = fischl_skill_multipliers(talent_level)
        .expect("party validation limits Fischl talent to 1..=10");
    let mut hits = vec![hit(
        38,
        "fischl.skill.summon",
        DamageElement::Electro,
        summon_multiplier,
    )];
    hits.extend(fischl_oz_damage_frames().into_iter().map(|frame| {
        hit(
            frame.value(),
            "fischl.skill.ozAttack",
            DamageElement::Electro,
            oz_multiplier,
        )
    }));

    let mut events = vec![
        PlannedEvent {
            offset: OZ_SPAWN_FRAME,
            kind: EventKind::StatusApply,
            reference: PlannedReference::Status,
        },
        PlannedEvent {
            offset: OZ_SPAWN_FRAME + OZ_DURATION,
            kind: EventKind::StatusExpire,
            reference: PlannedReference::Status,
        },
    ];
    events.extend(
        hits.iter()
            .enumerate()
            .skip(1)
            .map(|(hit_index, planned)| PlannedEvent {
                offset: planned.offset - OZ_PROJECTILE_TRAVEL,
                kind: EventKind::SummonTick,
                reference: PlannedReference::Attack(hit_index),
            }),
    );

    CharacterActionPlan {
        lockout_frames: SKILL_ANIMATION_END_FRAME,
        hits,
        events,
    }
}

fn plan_bennett(talent_level: u8) -> CharacterActionPlan {
    CharacterActionPlan {
        lockout_frames: 51,
        hits: vec![hit(
            37,
            "bennett.burst.fantasticVoyage",
            DamageElement::Pyro,
            talent_value(&BENNETT_BURST, talent_level),
        )],
        events: Vec::new(),
    }
}

fn plan_xiangling(talent_level: u8) -> CharacterActionPlan {
    let mut hits = vec![
        hit(
            18,
            "xiangling.burst.initial1",
            DamageElement::Pyro,
            talent_value(&XIANGLING_INITIAL_1, talent_level),
        ),
        hit(
            33,
            "xiangling.burst.initial2",
            DamageElement::Pyro,
            talent_value(&XIANGLING_INITIAL_2, talent_level),
        ),
        hit(
            57,
            "xiangling.burst.initial3",
            DamageElement::Pyro,
            talent_value(&XIANGLING_INITIAL_3, talent_level),
        ),
    ];
    for delay in (0..=600).step_by(73) {
        hits.push(hit(
            56 + delay,
            "xiangling.burst.pyronado",
            DamageElement::Pyro,
            talent_value(&XIANGLING_SPIN, talent_level),
        ));
    }
    let events = (3..hits.len())
        .map(|hit_index| PlannedEvent {
            offset: hits[hit_index].offset,
            kind: EventKind::OffFieldAttack,
            reference: PlannedReference::Attack(hit_index),
        })
        .collect();
    CharacterActionPlan {
        lockout_frames: 79,
        hits,
        events,
    }
}

fn plan_sucrose(talent_level: u8) -> CharacterActionPlan {
    CharacterActionPlan {
        lockout_frames: 56,
        hits: vec![hit(
            42,
            "sucrose.skill.press",
            DamageElement::Anemo,
            talent_value(&SUCROSE_SKILL, talent_level),
        )],
        events: Vec::new(),
    }
}

fn plan_xingqiu(talent_level: u8) -> CharacterActionPlan {
    CharacterActionPlan {
        lockout_frames: 67,
        hits: vec![
            hit(
                12,
                "xingqiu.skill.hit1",
                DamageElement::Hydro,
                talent_value(&XINGQIU_SKILL_1, talent_level),
            ),
            hit(
                31,
                "xingqiu.skill.hit2",
                DamageElement::Hydro,
                talent_value(&XINGQIU_SKILL_2, talent_level),
            ),
        ],
        events: Vec::new(),
    }
}

fn plan_nahida(talent_level: u8) -> CharacterActionPlan {
    CharacterActionPlan {
        lockout_frames: 25,
        hits: vec![hit(
            13,
            "nahida.skill.press",
            DamageElement::Dendro,
            talent_value(&NAHIDA_SKILL_PRESS, talent_level),
        )],
        events: Vec::new(),
    }
}

fn plan_zhongli(talent_level: u8) -> CharacterActionPlan {
    let mut burst = hit(
        101,
        "zhongli.burst.planetBefall",
        DamageElement::Geo,
        talent_value(&ZHONGLI_BURST, talent_level),
    );
    burst.additive_health_ratio = 0.33;
    CharacterActionPlan {
        lockout_frames: 138,
        hits: vec![burst],
        events: Vec::new(),
    }
}

#[allow(clippy::too_many_arguments)]
fn compile_action(
    input: &PartySimulationInput,
    engine: &mut EventEngine,
    ids: &mut IdAllocator,
    member: &PartyMemberInput,
    owner: CharacterId,
    action_index: usize,
    start_frame: Frame,
    plan: &CharacterActionPlan,
    damage_records: &mut Vec<OwnedDamageRecord>,
    warnings: &mut Vec<PartyWarning>,
) -> Result<Frame, PartySimulationError> {
    let end_frame = checked_rebase(start_frame, plan.lockout_frames, action_index)?;
    ensure_rotation_within_measurement(input, action_index, end_frame)?;

    let hit_frames = plan
        .hits
        .iter()
        .map(|planned| checked_rebase(start_frame, planned.offset, action_index))
        .collect::<Result<Vec<_>, _>>()?;
    let event_frames = plan
        .events
        .iter()
        .map(|planned| checked_rebase(start_frame, planned.offset, action_index))
        .collect::<Result<Vec<_>, _>>()?;
    for event_frame in hit_frames.iter().chain(event_frames.iter()).copied() {
        if event_frame > input.measurement_end_frame {
            return Err(PartySimulationError::EventBeyondMeasurement {
                action_index,
                event_frame,
                measurement_end_frame: input.measurement_end_frame,
            });
        }
    }

    let action_id = ids.action()?;
    let attack_ids = plan
        .hits
        .iter()
        .map(|_| ids.attack())
        .collect::<Result<Vec<_>, _>>()?;
    let status_id = if plan
        .events
        .iter()
        .any(|planned| matches!(planned.reference, PlannedReference::Status))
    {
        Some(ids.status()?)
    } else {
        None
    };
    let source = EntityRef::Character(owner);
    let enemy = EntityRef::Enemy(ENEMY_ID);

    engine.schedule(
        start_frame,
        EventPriority::DEFAULT,
        DomainEvent::new(EventKind::ActionStart)
            .with_source(source)
            .with_target(enemy)
            .with_reference(EventReference::Action(action_id)),
    )?;
    engine.schedule(
        end_frame,
        EventPriority::DEFAULT,
        DomainEvent::new(EventKind::ActionEnd)
            .with_source(source)
            .with_reference(EventReference::Action(action_id)),
    )?;

    for (planned, event_frame) in plan.events.iter().zip(event_frames) {
        let reference = match planned.reference {
            PlannedReference::Attack(hit_index) => EventReference::Attack(
                *attack_ids
                    .get(hit_index)
                    .expect("planned attack reference points to an existing hit"),
            ),
            PlannedReference::Status => EventReference::Status(
                status_id.expect("a status identifier is allocated for every status event"),
            ),
        };
        let mut event = DomainEvent::new(planned.kind)
            .with_source(source)
            .with_reference(reference);
        if matches!(
            planned.kind,
            EventKind::SummonTick | EventKind::OffFieldAttack
        ) {
            event = event.with_target(enemy);
        }
        engine.schedule(event_frame, EventPriority::DEFAULT, event)?;
    }

    for ((planned, hit_frame), attack_id) in plan.hits.iter().zip(hit_frames).zip(attack_ids) {
        let direct = calculate_planned_hit(input, member, planned).map_err(|error| {
            PartySimulationError::Damage {
                action_index,
                error,
            }
        })?;
        for warning in direct.warnings {
            let party_warning = PartyWarning::DirectHit { owner, warning };
            if !warnings.contains(&party_warning) {
                warnings.push(party_warning);
            }
        }
        let event_id = engine.schedule(
            hit_frame,
            EventPriority::DEFAULT,
            DomainEvent::new(EventKind::Damage)
                .with_source(source)
                .with_target(enemy)
                .with_reference(EventReference::Attack(attack_id)),
        )?;
        damage_records.push(OwnedDamageRecord {
            owner,
            character: member.character,
            action_index,
            record: DamageRecord {
                event_id,
                frame: hit_frame,
                source_key: planned.source_key,
                element: planned.element,
                multiplier: planned.multiplier,
                expected_damage: direct.breakdown.final_damage,
                formula: direct.breakdown,
            },
        });
    }

    Ok(end_frame)
}

fn calculate_planned_hit(
    input: &PartySimulationInput,
    member: &PartyMemberInput,
    planned: &PlannedHit,
) -> Result<crate::damage::DirectHitResult, DirectHitError> {
    calculate_direct_expected_damage(&DirectHitInput {
        attacker_level: member.stats.attacker_level,
        enemy_level: input.target.enemy_level,
        base_terms: vec![BaseDamageTerm {
            scaling_stat: ScalingStat::Attack,
            stat_value: member.stats.total_attack,
            multiplier: planned.multiplier,
            base_damage_multiplier: 1.0,
        }],
        additive_base_damage: member.stats.max_health * planned.additive_health_ratio,
        damage_bonus: member.stats.applicable_damage_bonus,
        target_damage_reduction: input.target.target_damage_reduction,
        crit_rate: member.stats.crit_rate,
        crit_damage: member.stats.crit_damage,
        defense_reduction: input.target.defense_reduction,
        defense_ignore: input.target.defense_ignore,
        base_resistance: input.target.resistances.for_element(planned.element),
        resistance_reduction: input
            .target
            .resistance_reductions
            .for_element(planned.element),
    })
}

fn summarize_characters(
    team: &Team,
    damage_records: &[OwnedDamageRecord],
    total_damage: f64,
) -> Vec<CharacterDamageSummary> {
    team.members
        .iter()
        .enumerate()
        .map(|(index, member)| {
            let owner = CharacterId::new(u16::try_from(index).expect("party slot fits u16"));
            let character_damage = damage_records
                .iter()
                .filter(|owned| owned.owner == owner)
                .map(|owned| owned.record.expected_damage)
                .sum::<f64>();
            CharacterDamageSummary {
                owner,
                character: member.character,
                total_damage: character_damage,
                share: safe_share(character_damage, total_damage),
            }
        })
        .collect()
}

fn summarize_sources(
    damage_records: &[OwnedDamageRecord],
    total_damage: f64,
) -> Vec<PartyDamageSourceSummary> {
    let mut summaries: Vec<PartyDamageSourceSummary> = Vec::new();
    for owned in damage_records {
        if let Some(summary) = summaries.iter_mut().find(|summary| {
            summary.owner == owned.owner
                && summary.source_key == owned.record.source_key
                && summary.element == owned.record.element
        }) {
            summary.hit_count += 1;
            summary.total_damage += owned.record.expected_damage;
        } else {
            summaries.push(PartyDamageSourceSummary {
                owner: owned.owner,
                character: owned.character,
                source_key: owned.record.source_key,
                element: owned.record.element,
                hit_count: 1,
                total_damage: owned.record.expected_damage,
                share: 0.0,
            });
        }
    }
    for summary in &mut summaries {
        summary.share = safe_share(summary.total_damage, total_damage);
    }
    summaries
}

fn safe_share(part: f64, total: f64) -> f64 {
    if total == 0.0 {
        0.0
    } else {
        part / total
    }
}

fn initial_warnings(input: &PartySimulationInput) -> Vec<PartyWarning> {
    let mut warnings = vec![
        PartyWarning::Assumption {
            code: "same-frame-default-priority",
            message: "All implemented events use priority 1000; equal-frame execution is global insertion EventId order until combat-specific priorities are source-verified.",
        },
        PartyWarning::Assumption {
            code: "stationary-single-target-all-planned-hits-land",
            message: "The scenario has one stationary target and counts every scheduled hit as landed. Position, distance, hitboxes, collision, movement, and misses are unsupported.",
        },
    ];
    if input
        .rotation
        .actions()
        .iter()
        .any(|action| matches!(action.kind(), ActionKind::Swap { .. }))
    {
        warnings.push(PartyWarning::Assumption {
            code: "instant-swap-no-latency",
            message: "Swap changes the active slot at the authored frame with zero added latency. Add an explicit Wait action for any chosen swap delay; swap cooldown and latency remain unsupported.",
        });
    }
    for member in &input.team.members {
        let warning = match member.character {
            CharacterKey::Fischl => Some(PartyWarning::Assumption {
                code: "fischl-oz-cadence-and-travel",
                message: "Oz uses gcsim's stated 59-frame cadence assumption and its configurable 10-frame default projectile travel.",
            }),
            CharacterKey::Xiangling => Some(PartyWarning::Assumption {
                code: "xiangling-pyronado-cadence",
                message: "ASSUMPTION: gcsim labels the 73-frame Pyronado cadence approximate; this stationary-target C0 slice uses nine spins at F56 through F640. Proper collision remains TODO_RESEARCH.",
            }),
            CharacterKey::Sucrose => Some(PartyWarning::TodoResearch {
                code: "sucrose-hexerei-excluded",
                message: "Sucrose Hexerei effects are excluded from this source-pinned direct Skill hit slice.",
            }),
            _ => None,
        };
        if let Some(warning) = warning {
            if !warnings.contains(&warning) {
                warnings.push(warning);
            }
        }
    }
    warnings
}

fn party_coverage() -> MechanicsCoverage {
    MechanicsCoverage {
        status: CoverageStatus::Partial,
        implemented: vec![
            "exactly-four-unique-characters",
            "structured-rotation-order",
            "shared-target-direct-expected-damage",
            "global-event-engine-and-identifiers",
            "explicit-measurement-end-frame",
            "one-source-pinned-action-per-character-per-run",
            "resolved-in-combat-member-stats",
            "fischl-c0-skill-summon-and-oz",
            "bennett-c0-burst-initial-damage",
            "xiangling-c0-burst-initial-and-nine-spins",
            "sucrose-c0-skill-press-damage",
            "xingqiu-c0-skill-two-hit-damage",
            "nahida-c0-skill-press-damage",
            "zhongli-c0-burst-with-a4-max-health-additive",
        ],
        unsupported: vec![
            "dynamic-party-buffs-and-debuffs",
            "bennett-burst-field-buff-and-healing",
            "elemental-reactions",
            "elemental-application-and-icd",
            "auras-and-gauge",
            "energy-and-cooldowns",
            "repeated-character-actions-and-rotation-loops",
            "particles",
            "hitlag",
            "dynamic-snapshot-changes",
            "swap-latency-and-swap-cooldown",
            "weapons-artifacts-and-equipment-resolution",
            "sucrose-hexerei",
            "nahida-tri-karma-purification",
            "multiple-targets",
            "positioning-hitboxes-collision-and-misses",
        ],
    }
}

fn provenance_for(character: CharacterKey) -> PartyProvenance {
    let (status, source_urls, note) = match character {
        CharacterKey::Fischl => (
            KnowledgeStatus::Assumption,
            vec![
                FISCHL_DATA_SOURCE_URL,
                FISCHL_ACTION_SOURCE_URL,
                DIRECT_HIT_FORMULA_SOURCE_URL,
            ],
            "KNOWN talent multipliers and most frames are pinned to gcsim. ASSUMPTION: Oz has a constant 59f cadence and the configured projectile travel is 10f. Dynamic buffs, reactions, energy, and equipment resolution are excluded.",
        ),
        CharacterKey::Bennett => (
            KnowledgeStatus::Known,
            vec![
                BENNETT_DATA_SOURCE_URL,
                BENNETT_ACTION_SOURCE_URL,
                DIRECT_HIT_FORMULA_SOURCE_URL,
            ],
            "C0 Fantastic Voyage direct damage uses the pinned F37 hit and F51 swap lockout. The F34 field buff/healing is not applied; total ATK is the already-resolved request value.",
        ),
        CharacterKey::Xiangling => (
            KnowledgeStatus::Assumption,
            vec![
                XIANGLING_DATA_SOURCE_URL,
                XIANGLING_ACTION_SOURCE_URL,
                DIRECT_HIT_FORMULA_SOURCE_URL,
            ],
            "C0 Pyronado multipliers and initial hitmarks are pinned. ASSUMPTION: the stationary-target model uses gcsim's approximate 73f spin cycle for nine spins from F56 through F640. Proper collision and the source animation-length TODO remain TODO_RESEARCH.",
        ),
        CharacterKey::Sucrose => (
            KnowledgeStatus::Known,
            vec![
                SUCROSE_DATA_SOURCE_URL,
                SUCROSE_ACTION_SOURCE_URL,
                DIRECT_HIT_FORMULA_SOURCE_URL,
            ],
            "C0 Skill press direct damage uses the pinned F42 hit and F56 swap lockout. Swirl, A4, particles, and Hexerei are excluded; stats are already resolved.",
        ),
        CharacterKey::Xingqiu => (
            KnowledgeStatus::Known,
            vec![
                XINGQIU_DATA_SOURCE_URL,
                XINGQIU_ACTION_SOURCE_URL,
                DIRECT_HIT_FORMULA_SOURCE_URL,
            ],
            "C0 Fatal Rainscreen direct damage uses pinned F12/F31 hits and F67 lockout. Orbitals, particles, burst state, and constellation effects are excluded.",
        ),
        CharacterKey::Nahida => (
            KnowledgeStatus::Known,
            vec![
                NAHIDA_DATA_SOURCE_URL,
                NAHIDA_ACTION_SOURCE_URL,
                DIRECT_HIT_FORMULA_SOURCE_URL,
            ],
            "C0 All Schemes to Know press direct damage uses the pinned F13 hit and F25 swap lockout. Marking, Tri-Karma, reactions, particles, and burst effects are excluded.",
        ),
        CharacterKey::Zhongli => (
            KnowledgeStatus::Known,
            vec![
                ZHONGLI_DATA_SOURCE_URL,
                ZHONGLI_ACTION_SOURCE_URL,
                ZHONGLI_A4_SOURCE_URL,
                DIRECT_HIT_FORMULA_SOURCE_URL,
            ],
            "C0 Planet Befall uses the pinned F101 hit, F138 swap lockout, ATK multiplier, and A4 additive 33% Max HP. Level below 70 is rejected because ascension is not a separate input.",
        ),
    };
    PartyProvenance {
        character,
        status,
        source_urls,
        accessed_date: PARTY_DATA_ACCESSED_AT,
        note,
    }
}

fn hash_input(input: &PartySimulationInput) -> u64 {
    let mut hash = StableHasher::new();
    hash.bytes(PARTY_SCENARIO_KEY.as_bytes());
    hash.bytes(PARTY_DATA_VERSION.as_bytes());
    hash.u16(input.initial_active.value());
    hash.u32(input.measurement_end_frame.value());

    for member in &input.team.members {
        hash.u8(member.character.tag());
        hash.u8(member.constellation);
        hash.u8(member.talent_level);
        hash.u16(member.stats.attacker_level);
        for value in [
            member.stats.total_attack,
            member.stats.max_health,
            member.stats.applicable_damage_bonus,
            member.stats.crit_rate,
            member.stats.crit_damage,
        ] {
            hash.f64(value);
        }
    }

    hash.u16(input.target.enemy_level);
    for value in [
        input.target.target_damage_reduction,
        input.target.defense_reduction,
        input.target.defense_ignore,
    ] {
        hash.f64(value);
    }
    hash_elemental_ratios(&mut hash, &input.target.resistances);
    hash_elemental_ratios(&mut hash, &input.target.resistance_reductions);

    hash.u64(u64::try_from(input.rotation.len()).expect("rotation length fits u64"));
    for action in input.rotation.actions() {
        hash.u16(action.actor().value());
        match action.kind() {
            ActionKind::Skill { variant } => {
                hash.u8(0);
                hash.u16(variant);
            }
            ActionKind::Burst => hash.u8(1),
            ActionKind::Normal { hit } => {
                hash.u8(2);
                hash.u8(hit);
            }
            ActionKind::Charged { variant } => {
                hash.u8(3);
                hash.u16(variant);
            }
            ActionKind::Plunge { variant } => {
                hash.u8(4);
                hash.u16(variant);
            }
            ActionKind::Swap { to } => {
                hash.u8(5);
                hash.u16(to.value());
            }
            ActionKind::Wait { frames } => {
                hash.u8(6);
                hash.u32(frames.value());
            }
            ActionKind::Special { id } => {
                hash.u8(7);
                hash.u32(id.value());
            }
        }
    }
    hash.finish()
}

fn hash_elemental_ratios(hash: &mut StableHasher, values: &ElementalRatios) {
    for value in [
        values.physical,
        values.pyro,
        values.hydro,
        values.electro,
        values.cryo,
        values.anemo,
        values.geo,
        values.dendro,
    ] {
        hash.f64(value);
    }
}

struct StableHasher(u64);

impl StableHasher {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    const fn new() -> Self {
        Self(Self::OFFSET)
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(Self::PRIME);
        }
    }

    fn u8(&mut self, value: u8) {
        self.bytes(&[value]);
    }

    fn u16(&mut self, value: u16) {
        self.bytes(&value.to_le_bytes());
    }

    fn u32(&mut self, value: u32) {
        self.bytes(&value.to_le_bytes());
    }

    fn u64(&mut self, value: u64) {
        self.bytes(&value.to_le_bytes());
    }

    fn f64(&mut self, value: f64) {
        self.u64(value.to_bits());
    }

    const fn finish(self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventKind;
    use crate::rotation::Action;

    const TOLERANCE: f64 = 1.0e-9;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= TOLERANCE,
            "expected {expected}, received {actual}"
        );
    }

    fn member(character: CharacterKey) -> PartyMemberInput {
        PartyMemberInput {
            character,
            constellation: 0,
            talent_level: 10,
            stats: PartyMemberStats {
                attacker_level: 90,
                total_attack: 1_000.0,
                max_health: 10_000.0,
                applicable_damage_bonus: 0.0,
                crit_rate: 0.0,
                crit_damage: 0.0,
            },
        }
    }

    fn target() -> PartyTargetInput {
        PartyTargetInput {
            enemy_level: 90,
            target_damage_reduction: 0.0,
            defense_reduction: 0.0,
            defense_ignore: 0.0,
            resistances: ElementalRatios::default(),
            resistance_reductions: ElementalRatios::default(),
        }
    }

    fn standard_team() -> Team {
        Team {
            members: [
                member(CharacterKey::Fischl),
                member(CharacterKey::Bennett),
                member(CharacterKey::Sucrose),
                member(CharacterKey::Xingqiu),
            ],
        }
    }

    fn standard_rotation() -> Rotation {
        let c0 = CharacterId::new(0);
        let c1 = CharacterId::new(1);
        let c2 = CharacterId::new(2);
        let c3 = CharacterId::new(3);
        Rotation::new(vec![
            Action::new(c0, ActionKind::Skill { variant: 0 }),
            Action::new(c0, ActionKind::Swap { to: c1 }),
            Action::new(c1, ActionKind::Burst),
            Action::new(c1, ActionKind::Swap { to: c2 }),
            Action::new(c2, ActionKind::Skill { variant: 0 }),
            Action::new(c2, ActionKind::Swap { to: c3 }),
            Action::new(c3, ActionKind::Skill { variant: 0 }),
        ])
    }

    fn standard_input() -> PartySimulationInput {
        PartySimulationInput {
            team: standard_team(),
            rotation: standard_rotation(),
            target: target(),
            initial_active: CharacterId::new(0),
            measurement_end_frame: Frame::new(700),
        }
    }

    #[test]
    fn fixed_array_and_validation_require_four_unique_characters() {
        let input = standard_input();
        let _: &[PartyMemberInput; 4] = &input.team.members;
        assert!(simulate_party(&input).is_ok());

        let mut duplicate = input;
        duplicate.team.members[3].character = CharacterKey::Fischl;
        assert_eq!(
            simulate_party(&duplicate),
            Err(PartySimulationError::DuplicateCharacter {
                character: CharacterKey::Fischl,
            })
        );
    }

    #[test]
    fn source_pinned_level_ten_plans_have_exact_hits_and_multipliers() {
        let cases = [
            (CharacterKey::Bennett, ActionKind::Burst, 51, 1),
            (CharacterKey::Xiangling, ActionKind::Burst, 79, 12),
            (
                CharacterKey::Sucrose,
                ActionKind::Skill { variant: 0 },
                56,
                1,
            ),
            (
                CharacterKey::Xingqiu,
                ActionKind::Skill { variant: 0 },
                67,
                2,
            ),
            (
                CharacterKey::Nahida,
                ActionKind::Skill { variant: 0 },
                25,
                1,
            ),
            (CharacterKey::Zhongli, ActionKind::Burst, 138, 1),
        ];
        for (character, kind, lockout, hit_count) in cases {
            let plan = plan_action(&member(character), kind, 0).unwrap();
            assert_eq!(plan.lockout_frames, lockout);
            assert_eq!(plan.hits.len(), hit_count);
        }

        let bennett = plan_bennett(10);
        assert_eq!(
            (bennett.hits[0].offset, bennett.hits[0].multiplier),
            (37, 4.1904)
        );

        let xiangling = plan_xiangling(10);
        assert_eq!(
            xiangling
                .hits
                .iter()
                .map(|planned| planned.offset)
                .collect::<Vec<_>>(),
            [18, 33, 57, 56, 129, 202, 275, 348, 421, 494, 567, 640]
        );
        assert_close(
            xiangling
                .hits
                .iter()
                .map(|planned| planned.multiplier)
                .sum(),
            22.9968,
        );
        assert_eq!(
            xiangling
                .hits
                .iter()
                .filter(|planned| planned.source_key == "xiangling.burst.pyronado")
                .count(),
            9
        );

        let sucrose = plan_sucrose(10);
        assert_eq!(
            (sucrose.hits[0].offset, sucrose.hits[0].multiplier),
            (42, 3.8016)
        );
        let xingqiu = plan_xingqiu(10);
        assert_eq!(
            xingqiu
                .hits
                .iter()
                .map(|planned| (planned.offset, planned.multiplier))
                .collect::<Vec<_>>(),
            [(12, 3.024), (31, 3.4416)]
        );
        let nahida = plan_nahida(10);
        assert_eq!(
            (nahida.hits[0].offset, nahida.hits[0].multiplier),
            (13, 1.7712)
        );
        let zhongli = plan_zhongli(10);
        assert_eq!(
            (zhongli.hits[0].offset, zhongli.hits[0].multiplier),
            (101, 8.9972)
        );
        assert_eq!(zhongli.hits[0].additive_health_ratio, 0.33);
    }

    #[test]
    fn party_total_dps_and_owner_summaries_derive_only_from_hits() {
        let result = simulate_party(&standard_input()).unwrap();

        assert_eq!(result.damage_records.len(), 15);
        assert_close(result.total_damage, 16_259.76);
        assert_close(result.dps, 16_259.76 * 60.0 / 700.0);
        assert_close(result.system_damage, 0.0);
        assert_close(
            result
                .character_summaries
                .iter()
                .map(|summary| summary.total_damage)
                .sum(),
            result.total_damage,
        );
        assert_close(
            result
                .character_summaries
                .iter()
                .map(|summary| summary.share)
                .sum(),
            1.0,
        );
        assert_close(
            result
                .source_summaries
                .iter()
                .map(|summary| summary.total_damage)
                .sum(),
            result.total_damage,
        );
        assert_eq!(
            result
                .character_summaries
                .iter()
                .map(|summary| summary.character)
                .collect::<Vec<_>>(),
            [
                CharacterKey::Fischl,
                CharacterKey::Bennett,
                CharacterKey::Sucrose,
                CharacterKey::Xingqiu,
            ]
        );
    }

    #[test]
    fn structured_rotation_order_and_active_swaps_are_preserved() {
        let input = standard_input();
        let expected = input.rotation.actions().to_vec();
        let result = simulate_party(&input).unwrap();

        assert_eq!(result.rotation_records.len(), expected.len());
        for (record, action) in result.rotation_records.iter().zip(expected) {
            assert_eq!(record.actor, action.actor());
            assert_eq!(record.kind, action.kind());
        }

        let at_frame_43 = result
            .timeline
            .iter()
            .filter(|entry| entry.frame == Frame::new(43))
            .map(|entry| entry.kind)
            .collect::<Vec<_>>();
        assert_eq!(
            at_frame_43,
            [
                EventKind::ActionEnd,
                EventKind::CharacterSwap,
                EventKind::ActionStart,
            ]
        );
        assert!(result.timeline.windows(2).all(|pair| (
            pair[0].frame,
            pair[0].priority,
            pair[0].event_id
        ) <= (
            pair[1].frame,
            pair[1].priority,
            pair[1].event_id
        )));
    }

    #[test]
    fn off_field_fischl_hits_rebase_and_keep_their_owner_after_swap() {
        let c0 = CharacterId::new(0);
        let c1 = CharacterId::new(1);
        let input = PartySimulationInput {
            team: standard_team(),
            rotation: Rotation::new(vec![
                Action::new(
                    c0,
                    ActionKind::Wait {
                        frames: Frame::new(120),
                    },
                ),
                Action::new(c0, ActionKind::Skill { variant: 0 }),
                Action::new(c0, ActionKind::Swap { to: c1 }),
            ]),
            target: target(),
            initial_active: c0,
            measurement_end_frame: Frame::new(800),
        };
        let result = simulate_party(&input).unwrap();
        let fischl_frames = result
            .damage_records
            .iter()
            .map(|owned| {
                assert_eq!(owned.owner, c0);
                assert_eq!(owned.character, CharacterKey::Fischl);
                owned.record.frame.value()
            })
            .collect::<Vec<_>>();
        assert_eq!(
            fischl_frames,
            [158, 212, 271, 330, 389, 448, 507, 566, 625, 684, 743]
        );
    }

    #[test]
    fn zhongli_burst_places_a4_health_inside_additive_base_damage() {
        let c0 = CharacterId::new(0);
        let input = PartySimulationInput {
            team: Team {
                members: [
                    member(CharacterKey::Zhongli),
                    member(CharacterKey::Bennett),
                    member(CharacterKey::Sucrose),
                    member(CharacterKey::Xingqiu),
                ],
            },
            rotation: Rotation::new(vec![Action::new(c0, ActionKind::Burst)]),
            target: target(),
            initial_active: c0,
            measurement_end_frame: Frame::new(200),
        };
        let result = simulate_party(&input).unwrap();
        let record = &result.damage_records[0].record;
        assert_close(record.formula.base_damage_sum, 8_997.2);
        assert_close(record.formula.additive_base_damage, 3_300.0);
        assert_close(record.expected_damage, 6_148.6);
    }

    #[test]
    fn xiangling_stationary_target_assumption_is_visible_in_result() {
        let c0 = CharacterId::new(0);
        let input = PartySimulationInput {
            team: Team {
                members: [
                    member(CharacterKey::Xiangling),
                    member(CharacterKey::Bennett),
                    member(CharacterKey::Sucrose),
                    member(CharacterKey::Xingqiu),
                ],
            },
            rotation: Rotation::new(vec![Action::new(c0, ActionKind::Burst)]),
            target: target(),
            initial_active: c0,
            measurement_end_frame: Frame::new(700),
        };
        let result = simulate_party(&input).unwrap();
        assert_eq!(result.damage_records.len(), 12);
        assert_close(result.total_damage, 11_498.4);
        assert!(result.warnings.iter().any(|warning| matches!(
            warning,
            PartyWarning::Assumption {
                code: "xiangling-pyronado-cadence",
                ..
            }
        )));
        assert_eq!(result.provenance[0].status, KnowledgeStatus::Assumption);
    }

    #[test]
    fn invalid_actor_swap_action_and_measurement_fail_with_context() {
        let mut inactive = standard_input();
        inactive.rotation =
            Rotation::new(vec![Action::new(CharacterId::new(1), ActionKind::Burst)]);
        assert_eq!(
            simulate_party(&inactive),
            Err(PartySimulationError::InactiveActor {
                action_index: 0,
                actor: CharacterId::new(1),
                active: CharacterId::new(0),
            })
        );

        let mut invalid_actor = standard_input();
        invalid_actor.rotation =
            Rotation::new(vec![Action::new(CharacterId::new(4), ActionKind::Burst)]);
        assert_eq!(
            simulate_party(&invalid_actor),
            Err(PartySimulationError::InvalidActor {
                action_index: 0,
                actor: CharacterId::new(4),
            })
        );

        let mut bad_swap = standard_input();
        bad_swap.rotation = Rotation::new(vec![Action::new(
            CharacterId::new(0),
            ActionKind::Swap {
                to: CharacterId::new(4),
            },
        )]);
        assert_eq!(
            simulate_party(&bad_swap),
            Err(PartySimulationError::InvalidSwapTarget {
                action_index: 0,
                target: CharacterId::new(4),
            })
        );

        let mut unsupported = standard_input();
        unsupported.initial_active = CharacterId::new(1);
        unsupported.rotation = Rotation::new(vec![Action::new(
            CharacterId::new(1),
            ActionKind::Skill { variant: 0 },
        )]);
        assert_eq!(
            simulate_party(&unsupported),
            Err(PartySimulationError::UnsupportedAction {
                action_index: 0,
                character: CharacterKey::Bennett,
                kind: ActionKind::Skill { variant: 0 },
            })
        );

        let mut beyond = standard_input();
        beyond.rotation = Rotation::new(vec![Action::new(
            CharacterId::new(0),
            ActionKind::Wait {
                frames: Frame::new(701),
            },
        )]);
        assert_eq!(
            simulate_party(&beyond),
            Err(PartySimulationError::RotationBeyondMeasurement {
                action_index: 0,
                end_frame: Frame::new(701),
                measurement_end_frame: Frame::new(700),
            })
        );
    }

    #[test]
    fn wait_only_rotation_eagerly_validates_unused_members_and_all_target_elements() {
        let wait_only = Rotation::new(vec![Action::new(
            CharacterId::new(0),
            ActionKind::Wait {
                frames: Frame::new(10),
            },
        )]);

        let mut invalid_member = standard_input();
        invalid_member.rotation = wait_only.clone();
        invalid_member.team.members[3].stats.total_attack = f64::NAN;
        assert_eq!(
            simulate_party(&invalid_member),
            Err(PartySimulationError::InvalidMemberField {
                member_index: 3,
                character: CharacterKey::Xingqiu,
                field: "total_attack",
                reason: InputValidationReason::NonFinite,
            })
        );

        let mut invalid_unused_element = standard_input();
        invalid_unused_element.rotation = wait_only.clone();
        invalid_unused_element.target.resistances.cryo = f64::INFINITY;
        assert_eq!(
            simulate_party(&invalid_unused_element),
            Err(PartySimulationError::InvalidTargetField {
                field: "resistances.cryo",
                reason: InputValidationReason::NonFinite,
            })
        );

        let mut negative_multiplier = standard_input();
        negative_multiplier.rotation = wait_only.clone();
        negative_multiplier.target.target_damage_reduction = 2.0;
        assert_eq!(
            simulate_party(&negative_multiplier),
            Err(PartySimulationError::InvalidMemberField {
                member_index: 0,
                character: CharacterKey::Fischl,
                field: "applicable_damage_bonus",
                reason: InputValidationReason::NegativeDamageMultiplier,
            })
        );

        let mut invalid_defense_denominator = standard_input();
        invalid_defense_denominator.rotation = wait_only.clone();
        invalid_defense_denominator.target.defense_ignore = 2.0;
        assert_eq!(
            simulate_party(&invalid_defense_denominator),
            Err(PartySimulationError::InvalidMemberField {
                member_index: 0,
                character: CharacterKey::Fischl,
                field: "resolved_defense_denominator",
                reason: InputValidationReason::Zero,
            })
        );

        let mut overflow_multiplier = standard_input();
        overflow_multiplier.rotation = wait_only.clone();
        overflow_multiplier.team.members[0]
            .stats
            .applicable_damage_bonus = f64::MAX;
        overflow_multiplier.target.target_damage_reduction = -f64::MAX;
        assert_eq!(
            simulate_party(&overflow_multiplier),
            Err(PartySimulationError::InvalidMemberField {
                member_index: 0,
                character: CharacterKey::Fischl,
                field: "resolved_damage_multiplier",
                reason: InputValidationReason::NonFinite,
            })
        );

        let mut valid = standard_input();
        valid.rotation = wait_only;
        let result = simulate_party(&valid).unwrap();
        assert_eq!(result.total_damage, 0.0);
        assert_eq!(result.dps, 0.0);
        assert!(result.damage_records.is_empty());
    }

    #[test]
    fn off_field_tail_must_fit_inside_explicit_measurement() {
        let mut input = standard_input();
        input.rotation = Rotation::new(vec![Action::new(
            CharacterId::new(0),
            ActionKind::Skill { variant: 0 },
        )]);
        input.measurement_end_frame = Frame::new(622);
        assert_eq!(
            simulate_party(&input),
            Err(PartySimulationError::EventBeyondMeasurement {
                action_index: 0,
                event_frame: Frame::new(623),
                measurement_end_frame: Frame::new(622),
            })
        );
    }

    #[test]
    fn each_character_action_slice_can_execute_only_once_even_after_wait_and_swap_back() {
        let c0 = CharacterId::new(0);
        let c1 = CharacterId::new(1);
        let mut input = standard_input();
        input.rotation = Rotation::new(vec![
            Action::new(c0, ActionKind::Skill { variant: 0 }),
            Action::new(c0, ActionKind::Swap { to: c1 }),
            Action::new(
                c1,
                ActionKind::Wait {
                    frames: Frame::new(10),
                },
            ),
            Action::new(c1, ActionKind::Swap { to: c0 }),
            Action::new(
                c0,
                ActionKind::Wait {
                    frames: Frame::new(10),
                },
            ),
            Action::new(c0, ActionKind::Skill { variant: 0 }),
        ]);
        assert_eq!(
            simulate_party(&input),
            Err(PartySimulationError::RepeatedCharacterAction {
                action_index: 5,
                character: CharacterKey::Fischl,
            })
        );
    }

    #[test]
    fn zhongli_a4_slice_rejects_level_below_seventy_without_ascension_input() {
        let mut input = standard_input();
        input.team.members[0] = member(CharacterKey::Zhongli);
        input.team.members[0].stats.attacker_level = 69;
        assert_eq!(
            simulate_party(&input),
            Err(PartySimulationError::AscensionPassiveUnavailable {
                member_index: 0,
                character: CharacterKey::Zhongli,
                attacker_level: 69,
                required_level: 70,
            })
        );
    }

    #[test]
    fn identical_inputs_are_deterministic_and_every_semantic_change_updates_hash() {
        let input = standard_input();
        let first = simulate_party(&input).unwrap();
        let second = simulate_party(&input).unwrap();
        assert_eq!(first, second);

        let mut stat_change = input.clone();
        stat_change.team.members[0].stats.total_attack += 1.0;
        assert_ne!(
            first.input_hash,
            simulate_party(&stat_change).unwrap().input_hash
        );

        let mut duration_change = input;
        duration_change.measurement_end_frame = Frame::new(701);
        let changed = simulate_party(&duration_change).unwrap();
        assert_ne!(first.input_hash, changed.input_hash);
        assert_eq!(first.total_damage, changed.total_damage);
        assert_ne!(first.dps, changed.dps);
    }

    #[test]
    fn versions_provenance_warnings_and_coverage_keep_accuracy_boundaries_visible() {
        let result = simulate_party(&standard_input()).unwrap();
        assert_eq!(result.coverage.status, CoverageStatus::Partial);
        assert!(result.coverage.unsupported.contains(&"elemental-reactions"));
        assert!(result
            .coverage
            .unsupported
            .contains(&"dynamic-party-buffs-and-debuffs"));
        assert_eq!(
            result
                .versions
                .character_data
                .iter()
                .map(|version| version.character)
                .collect::<Vec<_>>(),
            [
                CharacterKey::Fischl,
                CharacterKey::Bennett,
                CharacterKey::Sucrose,
                CharacterKey::Xingqiu,
            ]
        );
        assert_eq!(
            result
                .provenance
                .iter()
                .map(|provenance| provenance.character)
                .collect::<Vec<_>>(),
            [
                CharacterKey::Fischl,
                CharacterKey::Bennett,
                CharacterKey::Sucrose,
                CharacterKey::Xingqiu,
            ]
        );
        assert!(result.warnings.iter().any(|warning| matches!(
            warning,
            PartyWarning::TodoResearch {
                code: "sucrose-hexerei-excluded",
                ..
            }
        )));
        assert!(result.warnings.iter().any(|warning| matches!(
            warning,
            PartyWarning::Assumption {
                code: "instant-swap-no-latency",
                ..
            }
        )));
        assert!(result.warnings.iter().any(|warning| matches!(
            warning,
            PartyWarning::Assumption {
                code: "stationary-single-target-all-planned-hits-land",
                ..
            }
        )));
        assert_eq!(
            provenance_for(CharacterKey::Xiangling).status,
            KnowledgeStatus::Assumption
        );
        assert_eq!(result.ordering.primary_key, "frame");
        assert_eq!(result.ordering.secondary_key, "priority");
        assert_eq!(result.ordering.tertiary_key, "eventId");
    }
}
