use core::fmt;

use crate::damage::{
    calculate_direct_expected_damage, BaseDamageTerm, DirectHitError, DirectHitInput,
    DirectHitResult, DirectHitWarning, ScalingStat, DIRECT_HIT_FORMULA_SOURCE_URL,
};
use crate::engine::{EngineError, EventEngine};
use crate::event::{DomainEvent, EntityRef, EventKind, EventPriority, EventReference};
use crate::frame::{Frame, FRAMES_PER_SECOND};
use crate::id::{ActionId, AttackId, CharacterId, EnemyId, StatusId};
use crate::simulation::{
    CoverageStatus, DamageElement, DamageRecord, DamageSourceSummary, KnowledgeStatus,
    MechanicsCoverage, SimulationProvenance, SimulationResult, SimulationVersions,
};
use crate::timeline::TraceMode;

use super::{
    CharacterActionPlan, CharacterMetadata, CharacterProvenanceMetadata, CharacterWarningKind,
    CharacterWarningMetadata, PlannedEvent, PlannedHit,
};

pub const CHARACTER_KEY: &str = "fischl";
pub const SCENARIO_KEY: &str = "fischl-c0-oz-field-default-travel";
pub const GAME_VERSION: &str = "7.0";
pub const DATA_VERSION: &str = "gcsim-v2.44.2@3647a07a7cc3004bc1e79d9bb5f7444de20dceaa";
pub const DATA_ACCESSED_AT: &str = "2026-08-18";
pub const SKILL_SOURCE_URL: &str =
    "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/fischl/skill.go";
pub const TALENT_SOURCE_URL: &str =
    "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/fischl/zz_fischl.dm.go";

pub const OZ_SPAWN_FRAME: u32 = 18;
pub const SUMMON_DAMAGE_FRAME: u32 = 38;
pub const SKILL_ANIMATION_END_FRAME: u32 = 43;
pub const OZ_FIRST_FIRE_DELAY: u32 = 64;
/// `ASSUMPTION`: gcsim describes the observed tick rate as consistently 59f.
pub const OZ_FIRE_INTERVAL: u32 = 59;
/// `ASSUMPTION`: gcsim's configurable Oz travel parameter defaults to 10f.
pub const OZ_PROJECTILE_TRAVEL: u32 = 10;
pub const OZ_DURATION: u32 = 600;

const CHARACTER_ID: CharacterId = CharacterId::new(0);
const ENEMY_ID: EnemyId = EnemyId::new(0);
const SKILL_ACTION_ID: ActionId = ActionId::new(1);
const OZ_STATUS_ID: StatusId = StatusId::new(1);
const SUMMON_SOURCE_KEY: &str = "fischl.skill.summon";
const OZ_SOURCE_KEY: &str = "fischl.skill.ozAttack";
const PARTY_SOURCE_URLS: &[&str] = &[
    TALENT_SOURCE_URL,
    SKILL_SOURCE_URL,
    DIRECT_HIT_FORMULA_SOURCE_URL,
];

pub(crate) const PARTY_METADATA: CharacterMetadata = CharacterMetadata {
    provenance: CharacterProvenanceMetadata {
        status: KnowledgeStatus::Assumption,
        source_urls: PARTY_SOURCE_URLS,
        note: "KNOWN talent multipliers and most frames are pinned to gcsim. ASSUMPTION: Oz has a constant 59f cadence and the configured projectile travel is 10f. Dynamic buffs, reactions, energy, and equipment resolution are excluded.",
    },
    warning: Some(CharacterWarningMetadata {
        kind: CharacterWarningKind::Assumption,
        code: "fischl-oz-cadence-and-travel",
        message: "Oz uses gcsim's stated 59-frame cadence assumption and its configurable 10-frame default projectile travel.",
    }),
};

const OZ_ATTACK_MULTIPLIERS: [f64; 15] = [
    0.888, 0.9546, 1.0212, 1.11, 1.1766, 1.2432, 1.332, 1.4208, 1.5096, 1.5984, 1.6872, 1.776,
    1.887, 1.998, 2.109,
];

const SUMMON_MULTIPLIERS: [f64; 15] = [
    1.1544, 1.24098, 1.32756, 1.443, 1.52958, 1.61616, 1.7316, 1.84704, 1.96248, 2.07792, 2.19336,
    2.3088, 2.4531, 2.5974, 2.7417,
];

#[derive(Debug, Clone, PartialEq)]
pub struct FischlOzInput {
    pub attacker_level: u16,
    pub constellation: u8,
    pub skill_talent_level: u8,
    pub total_attack: f64,
    /// Sum of every damage bonus that applies to both summon and Oz hits.
    /// Elemental, skill, equipment, and other sources are resolved by caller.
    pub applicable_damage_bonus: f64,
    pub target_damage_reduction: f64,
    pub crit_rate: f64,
    pub crit_damage: f64,
    pub defense_reduction: f64,
    pub defense_ignore: f64,
    pub enemy_level: u16,
    pub electro_resistance: f64,
    pub resistance_reduction: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FischlOzError {
    UnsupportedConstellation { requested: u8 },
    TalentLevelOutOfRange { requested: u8 },
    UnsupportedTalentLevelForC0 { requested: u8 },
    Damage(DirectHitError),
    Engine(EngineError),
}

impl fmt::Display for FischlOzError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedConstellation { requested } => write!(
                formatter,
                "Fischl constellation {requested} is unsupported; this slice implements C0 only"
            ),
            Self::TalentLevelOutOfRange { requested } => write!(
                formatter,
                "skill talent level must be between 1 and 15 (received {requested})"
            ),
            Self::UnsupportedTalentLevelForC0 { requested } => write!(
                formatter,
                "skill talent level {requested} is not reachable at Fischl C0; this slice supports levels 1 through 10"
            ),
            Self::Damage(error) => error.fmt(formatter),
            Self::Engine(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for FischlOzError {}

impl From<DirectHitError> for FischlOzError {
    fn from(error: DirectHitError) -> Self {
        Self::Damage(error)
    }
}

impl From<EngineError> for FischlOzError {
    fn from(error: EngineError) -> Self {
        Self::Engine(error)
    }
}

#[derive(Debug, Clone, Copy)]
struct HitDefinition {
    attack_id: AttackId,
    frame: Frame,
    source_key: &'static str,
    multiplier: f64,
}

#[must_use]
pub fn oz_damage_frames() -> Vec<Frame> {
    let expires_at = OZ_SPAWN_FRAME + OZ_DURATION;
    let mut fire_frame = OZ_SPAWN_FRAME + OZ_FIRST_FIRE_DELAY;
    let mut frames = Vec::new();

    while fire_frame < expires_at {
        frames.push(Frame::new(fire_frame + OZ_PROJECTILE_TRAVEL));
        fire_frame += OZ_FIRE_INTERVAL;
    }

    frames
}

pub fn skill_multipliers(talent_level: u8) -> Result<(f64, f64), FischlOzError> {
    let index = talent_level
        .checked_sub(1)
        .filter(|index| usize::from(*index) < SUMMON_MULTIPLIERS.len())
        .ok_or(FischlOzError::TalentLevelOutOfRange {
            requested: talent_level,
        })?;

    Ok((
        SUMMON_MULTIPLIERS[usize::from(index)],
        OZ_ATTACK_MULTIPLIERS[usize::from(index)],
    ))
}

pub(crate) fn party_action_plan(talent_level: u8) -> CharacterActionPlan {
    let (summon_multiplier, oz_multiplier) = skill_multipliers(talent_level)
        .expect("party validation limits Fischl talent to 1..=10");
    let mut hits = vec![PlannedHit::new(
        SUMMON_DAMAGE_FRAME,
        SUMMON_SOURCE_KEY,
        DamageElement::Electro,
        summon_multiplier,
    )];
    hits.extend(oz_damage_frames().into_iter().map(|frame| {
        PlannedHit::new(
            frame.value(),
            OZ_SOURCE_KEY,
            DamageElement::Electro,
            oz_multiplier,
        )
    }));

    let mut events = vec![
        PlannedEvent::for_status(OZ_SPAWN_FRAME, EventKind::StatusApply),
        PlannedEvent::for_status(OZ_SPAWN_FRAME + OZ_DURATION, EventKind::StatusExpire),
    ];
    events.extend(hits.iter().enumerate().skip(1).map(|(hit_index, planned)| {
        PlannedEvent::for_attack(
            planned.offset - OZ_PROJECTILE_TRAVEL,
            EventKind::SummonTick,
            hit_index,
        )
    }));

    CharacterActionPlan::new(SKILL_ANIMATION_END_FRAME, hits, events)
}

/// Simulates Fischl C0 casting Nightrider and observes the static snapshot
/// until the final C0 Oz projectile resolves.
///
/// This is deliberately not a party simulation. Reactions, buffs, particles,
/// energy, constellations, passives, equipment resolution, and multiple
/// targets are outside this slice and are returned in mechanics coverage.
pub fn simulate_fischl_oz(input: &FischlOzInput) -> Result<SimulationResult, FischlOzError> {
    if input.constellation != 0 {
        return Err(FischlOzError::UnsupportedConstellation {
            requested: input.constellation,
        });
    }
    if input.skill_talent_level > 10 {
        return Err(FischlOzError::UnsupportedTalentLevelForC0 {
            requested: input.skill_talent_level,
        });
    }

    let (summon_multiplier, oz_multiplier) = skill_multipliers(input.skill_talent_level)?;
    let summon_result = calculate_hit(input, summon_multiplier)?;
    let oz_result = calculate_hit(input, oz_multiplier)?;

    let mut hit_definitions = vec![HitDefinition {
        attack_id: AttackId::new(1),
        frame: Frame::new(SUMMON_DAMAGE_FRAME),
        source_key: SUMMON_SOURCE_KEY,
        multiplier: summon_multiplier,
    }];
    hit_definitions.extend(
        oz_damage_frames()
            .into_iter()
            .enumerate()
            .map(|(index, frame)| HitDefinition {
                attack_id: AttackId::new(u32::try_from(index + 2).expect("Oz hit count fits u32")),
                frame,
                source_key: OZ_SOURCE_KEY,
                multiplier: oz_multiplier,
            }),
    );

    let duration_frames = hit_definitions
        .last()
        .map_or(Frame::new(SKILL_ANIMATION_END_FRAME), |hit| hit.frame);
    let timeline = build_timeline(&hit_definitions, duration_frames)?;

    let mut damage_records = Vec::with_capacity(hit_definitions.len());
    for definition in &hit_definitions {
        let direct_result = if definition.source_key == SUMMON_SOURCE_KEY {
            &summon_result
        } else {
            &oz_result
        };
        let event_id = timeline
            .iter()
            .find(|entry| {
                entry.kind == EventKind::Damage
                    && entry.reference == EventReference::Attack(definition.attack_id)
            })
            .expect("every scheduled damage event is present in the trace")
            .event_id;
        damage_records.push(DamageRecord {
            event_id,
            frame: definition.frame,
            source_key: definition.source_key,
            element: DamageElement::Electro,
            multiplier: definition.multiplier,
            expected_damage: direct_result.breakdown.final_damage,
            formula: direct_result.breakdown.clone(),
        });
    }

    let total_damage = damage_records
        .iter()
        .map(|record| record.expected_damage)
        .sum::<f64>();
    let max_hit = damage_records
        .iter()
        .map(|record| record.expected_damage)
        .fold(0.0, f64::max);
    let dps = total_damage * f64::from(FRAMES_PER_SECOND) / f64::from(duration_frames.value());
    let damage_sources = summarize_sources(&damage_records, total_damage);
    let warnings = merged_warnings(&summon_result, &oz_result);

    Ok(SimulationResult {
        character_key: CHARACTER_KEY,
        scenario_key: SCENARIO_KEY,
        input_hash: hash_input(input),
        duration_frames,
        total_damage,
        system_damage: 0.0,
        dps,
        max_hit,
        damage_records,
        damage_sources,
        timeline,
        warnings,
        coverage: MechanicsCoverage {
            status: CoverageStatus::Partial,
            implemented: vec![
                "fischl.c0.skill.summon-direct-damage",
                "fischl.c0.skill.oz-static-snapshot",
                "fischl.c0.skill.oz-ten-projectiles",
                "expected-critical-damage",
                "enemy-defense",
                "electro-resistance",
            ],
            unsupported: vec![
                "party-rotation",
                "elemental-reactions",
                "elemental-application-and-icd",
                "particles-and-energy",
                "constellations",
                "ascension-passives-and-hexerei",
                "weapons-artifacts-and-dynamic-buffs",
                "multiple-targets",
            ],
        },
        versions: SimulationVersions {
            game_version: GAME_VERSION,
            data_version: DATA_VERSION,
        },
        provenance: SimulationProvenance {
            status: KnowledgeStatus::Assumption,
            source_urls: vec![
                SKILL_SOURCE_URL,
                TALENT_SOURCE_URL,
                DIRECT_HIT_FORMULA_SOURCE_URL,
            ],
            accessed_date: DATA_ACCESSED_AT,
            note: "KNOWN multipliers and most frames are pinned to gcsim. ASSUMPTION: gcsim treats Oz's tick interval as a consistent 59f and this fixed scenario uses its configurable 10f default projectile travel. Resolved stats come from the request; no benchmark correction factor is applied.",
        },
    })
}

fn calculate_hit(
    input: &FischlOzInput,
    multiplier: f64,
) -> Result<DirectHitResult, DirectHitError> {
    calculate_direct_expected_damage(&DirectHitInput {
        attacker_level: input.attacker_level,
        enemy_level: input.enemy_level,
        base_terms: vec![BaseDamageTerm {
            scaling_stat: ScalingStat::Attack,
            stat_value: input.total_attack,
            multiplier,
            base_damage_multiplier: 1.0,
        }],
        additive_base_damage: 0.0,
        damage_bonus: input.applicable_damage_bonus,
        target_damage_reduction: input.target_damage_reduction,
        crit_rate: input.crit_rate,
        crit_damage: input.crit_damage,
        defense_reduction: input.defense_reduction,
        defense_ignore: input.defense_ignore,
        base_resistance: input.electro_resistance,
        resistance_reduction: input.resistance_reduction,
    })
}

fn build_timeline(
    hit_definitions: &[HitDefinition],
    duration_frames: Frame,
) -> Result<Vec<crate::timeline::TimelineEntry>, EngineError> {
    let mut engine = EventEngine::new(TraceMode::Events);
    let source = EntityRef::Character(CHARACTER_ID);
    let target = EntityRef::Enemy(ENEMY_ID);

    engine.schedule(
        Frame::ZERO,
        EventPriority::DEFAULT,
        DomainEvent::new(EventKind::ActionStart)
            .with_source(source)
            .with_target(target)
            .with_reference(EventReference::Action(SKILL_ACTION_ID)),
    )?;
    engine.schedule(
        Frame::new(OZ_SPAWN_FRAME),
        EventPriority::DEFAULT,
        DomainEvent::new(EventKind::StatusApply)
            .with_source(source)
            .with_reference(EventReference::Status(OZ_STATUS_ID)),
    )?;
    engine.schedule(
        Frame::new(SKILL_ANIMATION_END_FRAME),
        EventPriority::DEFAULT,
        DomainEvent::new(EventKind::ActionEnd)
            .with_source(source)
            .with_reference(EventReference::Action(SKILL_ACTION_ID)),
    )?;

    for definition in hit_definitions {
        if definition.source_key == OZ_SOURCE_KEY {
            engine.schedule(
                Frame::new(definition.frame.value() - OZ_PROJECTILE_TRAVEL),
                EventPriority::DEFAULT,
                DomainEvent::new(EventKind::SummonTick)
                    .with_source(source)
                    .with_target(target)
                    .with_reference(EventReference::Attack(definition.attack_id)),
            )?;
        }
        engine.schedule(
            definition.frame,
            EventPriority::DEFAULT,
            DomainEvent::new(EventKind::Damage)
                .with_source(source)
                .with_target(target)
                .with_reference(EventReference::Attack(definition.attack_id)),
        )?;
    }

    engine.schedule(
        Frame::new(OZ_SPAWN_FRAME + OZ_DURATION),
        EventPriority::DEFAULT,
        DomainEvent::new(EventKind::StatusExpire)
            .with_source(source)
            .with_reference(EventReference::Status(OZ_STATUS_ID)),
    )?;
    engine.run_until(duration_frames, |_, _| Ok(()))?;
    Ok(engine.timeline().entries().to_vec())
}

fn summarize_sources(
    damage_records: &[DamageRecord],
    total_damage: f64,
) -> Vec<DamageSourceSummary> {
    [SUMMON_SOURCE_KEY, OZ_SOURCE_KEY]
        .into_iter()
        .map(|source_key| {
            let matching = damage_records
                .iter()
                .filter(|record| record.source_key == source_key);
            let hit_count = matching.clone().count();
            let source_damage = matching.map(|record| record.expected_damage).sum::<f64>();
            DamageSourceSummary {
                source_key,
                element: DamageElement::Electro,
                hit_count,
                total_damage: source_damage,
                share: if total_damage == 0.0 {
                    0.0
                } else {
                    source_damage / total_damage
                },
            }
        })
        .collect()
}

fn merged_warnings(
    summon_result: &DirectHitResult,
    oz_result: &DirectHitResult,
) -> Vec<DirectHitWarning> {
    let mut warnings = Vec::new();
    for warning in summon_result
        .warnings
        .iter()
        .chain(oz_result.warnings.iter())
    {
        if !warnings.contains(warning) {
            warnings.push(warning.clone());
        }
    }
    warnings
}

fn hash_input(input: &FischlOzInput) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    fn update(mut hash: u64, bytes: &[u8]) -> u64 {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(PRIME);
        }
        hash
    }

    let mut hash = update(OFFSET, SCENARIO_KEY.as_bytes());
    hash = update(hash, DATA_VERSION.as_bytes());
    hash = update(hash, &input.attacker_level.to_le_bytes());
    hash = update(hash, &[input.constellation]);
    hash = update(hash, &[input.skill_talent_level]);
    for value in [
        input.total_attack,
        input.applicable_damage_bonus,
        input.target_damage_reduction,
        input.crit_rate,
        input.crit_damage,
        input.defense_reduction,
        input.defense_ignore,
    ] {
        hash = update(hash, &value.to_bits().to_le_bytes());
    }
    hash = update(hash, &input.enemy_level.to_le_bytes());
    for value in [input.electro_resistance, input.resistance_reduction] {
        hash = update(hash, &value.to_bits().to_le_bytes());
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f64 = 1e-9;

    fn fixture() -> FischlOzInput {
        FischlOzInput {
            attacker_level: 90,
            constellation: 0,
            skill_talent_level: 10,
            total_attack: 1_000.0,
            applicable_damage_bonus: 0.0,
            target_damage_reduction: 0.0,
            crit_rate: 0.0,
            crit_damage: 0.0,
            defense_reduction: 0.0,
            defense_ignore: 0.0,
            enemy_level: 90,
            electro_resistance: 0.0,
            resistance_reduction: 0.0,
        }
    }

    #[test]
    fn talent_ten_uses_pinned_multipliers() {
        assert_eq!(skill_multipliers(10).unwrap(), (2.07792, 1.5984));
    }

    #[test]
    fn oz_projectiles_resolve_on_pinned_frames() {
        assert_eq!(
            oz_damage_frames(),
            [92, 151, 210, 269, 328, 387, 446, 505, 564, 623]
                .map(Frame::new)
                .to_vec()
        );
    }

    #[test]
    fn fixture_produces_derived_summary_without_tuning() {
        let result = simulate_fischl_oz(&fixture()).unwrap();

        assert!((result.total_damage - 9_030.96).abs() < TOLERANCE);
        assert!((result.max_hit - 1_038.96).abs() < TOLERANCE);
        assert_eq!(result.duration_frames, Frame::new(623));
        assert!((result.dps - 9_030.96 * 60.0 / 623.0).abs() < TOLERANCE);
        assert_eq!(result.damage_records.len(), 11);
        assert_eq!(result.damage_sources[0].hit_count, 1);
        assert_eq!(result.damage_sources[1].hit_count, 10);
        assert!(
            (result
                .damage_sources
                .iter()
                .map(|item| item.share)
                .sum::<f64>()
                - 1.0)
                .abs()
                < TOLERANCE
        );
    }

    #[test]
    fn trace_is_typed_and_finishes_with_the_last_projectile() {
        let result = simulate_fischl_oz(&fixture()).unwrap();
        let damage_frames = result
            .timeline
            .iter()
            .filter(|entry| entry.kind == EventKind::Damage)
            .map(|entry| entry.frame)
            .collect::<Vec<_>>();

        assert_eq!(damage_frames.len(), 11);
        assert_eq!(damage_frames[0], Frame::new(SUMMON_DAMAGE_FRAME));
        assert_eq!(damage_frames[10], Frame::new(623));
        assert_eq!(result.timeline.last().unwrap().kind, EventKind::Damage);
    }

    #[test]
    fn identical_inputs_have_identical_results_and_hashes() {
        let first = simulate_fischl_oz(&fixture()).unwrap();
        let second = simulate_fischl_oz(&fixture()).unwrap();
        assert_eq!(first, second);

        let mut changed = fixture();
        changed.total_attack = 1_001.0;
        assert_ne!(
            first.input_hash,
            simulate_fischl_oz(&changed).unwrap().input_hash
        );
    }

    #[test]
    fn unsupported_scope_fails_explicitly() {
        let mut constellation = fixture();
        constellation.constellation = 1;
        assert_eq!(
            simulate_fischl_oz(&constellation),
            Err(FischlOzError::UnsupportedConstellation { requested: 1 })
        );

        let mut talent = fixture();
        talent.skill_talent_level = 0;
        assert_eq!(
            simulate_fischl_oz(&talent),
            Err(FischlOzError::TalentLevelOutOfRange { requested: 0 })
        );

        talent.skill_talent_level = 11;
        assert_eq!(
            simulate_fischl_oz(&talent),
            Err(FischlOzError::UnsupportedTalentLevelForC0 { requested: 11 })
        );
    }

    #[test]
    fn repeated_direct_hit_warnings_are_deduplicated() {
        let mut input = fixture();
        input.crit_rate = 1.5;
        let result = simulate_fischl_oz(&input).unwrap();
        assert_eq!(result.warnings.len(), 1);
        assert_eq!(
            result.warnings[0],
            DirectHitWarning::CritRateClamped {
                requested: 1.5,
                effective: 1.0,
            }
        );
    }
}
