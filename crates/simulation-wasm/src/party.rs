use serde::{Deserialize, Serialize};
use simulation_core::{
    simulate_party, Action, ActionKind, CharacterId, CharacterKey, CoverageStatus, DamageElement,
    DirectHitError, DirectHitWarning, ElementalRatios, EngineError, EntityRef, EventKind,
    EventReference, Frame, InputValidationReason, KnowledgeStatus, PartyMemberInput,
    PartyMemberStats, PartySimulationError, PartySimulationInput, PartySimulationResult,
    PartyTargetInput, PartyWarning, Rotation, Team, FRAMES_PER_SECOND,
};
use wasm_bindgen::prelude::*;

const SCHEMA_VERSION: u16 = 1;
const MODE: &str = "partyRotation";

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PartyRequest {
    schema_version: u16,
    initial_active_slot: u16,
    measurement_end_frame: u32,
    members: Vec<MemberRequest>,
    target: TargetRequest,
    rotation: Vec<RotationStepRequest>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MemberRequest {
    character_key: CharacterKeyRequest,
    attacker_level: u16,
    constellation: u8,
    talent_level: u8,
    total_attack: f64,
    max_health: f64,
    applicable_damage_bonus_percent: f64,
    crit_rate_percent: f64,
    crit_damage_percent: f64,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum CharacterKeyRequest {
    Fischl,
    Bennett,
    Xiangling,
    Sucrose,
    Xingqiu,
    Nahida,
    Zhongli,
}

impl From<CharacterKeyRequest> for CharacterKey {
    fn from(value: CharacterKeyRequest) -> Self {
        match value {
            CharacterKeyRequest::Fischl => Self::Fischl,
            CharacterKeyRequest::Bennett => Self::Bennett,
            CharacterKeyRequest::Xiangling => Self::Xiangling,
            CharacterKeyRequest::Sucrose => Self::Sucrose,
            CharacterKeyRequest::Xingqiu => Self::Xingqiu,
            CharacterKeyRequest::Nahida => Self::Nahida,
            CharacterKeyRequest::Zhongli => Self::Zhongli,
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TargetRequest {
    enemy_level: u16,
    target_damage_reduction_percent: f64,
    defense_reduction_percent: f64,
    defense_ignore_percent: f64,
    resistances: ResistanceMapRequest,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ResistanceMapRequest {
    physical: ResistancePairRequest,
    pyro: ResistancePairRequest,
    hydro: ResistancePairRequest,
    electro: ResistancePairRequest,
    cryo: ResistancePairRequest,
    anemo: ResistancePairRequest,
    geo: ResistancePairRequest,
    dendro: ResistancePairRequest,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ResistancePairRequest {
    base_resistance_percent: f64,
    resistance_reduction_percent: f64,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RotationStepRequest {
    actor_slot: u16,
    kind: RotationKindRequest,
    #[serde(default)]
    variant: Option<u16>,
    #[serde(default)]
    to_slot: Option<u16>,
    #[serde(default)]
    frames: Option<u32>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum RotationKindRequest {
    Skill,
    Burst,
    Swap,
    Wait,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct PartyResponse {
    schema_version: u16,
    engine_version: &'static str,
    mode: &'static str,
    result: PartyResultResponse,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct PartyResultResponse {
    scenario_key: &'static str,
    input_hash: String,
    summary: SummaryResponse,
    characters: Vec<CharacterSummaryResponse>,
    damage_sources: Vec<DamageSourceResponse>,
    hits: Vec<OwnedHitResponse>,
    rotation_records: Vec<RotationRecordResponse>,
    timeline: Vec<TimelineEntryResponse>,
    warnings: Vec<WarningResponse>,
    coverage: CoverageResponse,
    versions: VersionsResponse,
    provenance: ProvenanceBundleResponse,
    ordering: OrderingResponse,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct SummaryResponse {
    total_damage: f64,
    system_damage: f64,
    dps: f64,
    max_hit: f64,
    duration_frames: u32,
    duration_seconds: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct CharacterSummaryResponse {
    slot: u16,
    character_key: &'static str,
    name: &'static str,
    hit_count: usize,
    total_damage: f64,
    share_percent: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct DamageSourceResponse {
    owner_slot: u16,
    character_key: &'static str,
    source_key: &'static str,
    element: &'static str,
    hit_count: usize,
    total_damage: f64,
    share_percent: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct OwnedHitResponse {
    event_id: String,
    owner_slot: u16,
    character_key: &'static str,
    action_index: usize,
    frame: u32,
    time_seconds: f64,
    source_key: &'static str,
    element: &'static str,
    multiplier_percent: f64,
    expected_damage: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct RotationRecordResponse {
    action_index: usize,
    actor_slot: u16,
    character_key: &'static str,
    kind: &'static str,
    variant: Option<u16>,
    to_slot: Option<u16>,
    wait_frames: Option<u32>,
    start_frame: u32,
    end_frame: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct TimelineEntryResponse {
    event_id: String,
    frame: u32,
    kind: &'static str,
    owner_slot: Option<u16>,
    reference_type: &'static str,
    reference_id: Option<u32>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct WarningResponse {
    code: &'static str,
    owner_slot: Option<u16>,
    field: Option<&'static str>,
    requested_percent: Option<f64>,
    effective_percent: Option<f64>,
    message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct CoverageResponse {
    status: &'static str,
    implemented: Vec<&'static str>,
    unsupported: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct VersionsResponse {
    game_version: &'static str,
    engine_version: &'static str,
    character_data: Vec<CharacterVersionResponse>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct CharacterVersionResponse {
    character_key: &'static str,
    data_version: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct ProvenanceResponse {
    character_key: &'static str,
    status: &'static str,
    source_urls: Vec<&'static str>,
    accessed_date: &'static str,
    note: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct ProvenanceBundleResponse {
    status: &'static str,
    source_urls: Vec<&'static str>,
    accessed_date: String,
    note: String,
    characters: Vec<ProvenanceResponse>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct OrderingResponse {
    primary_key: &'static str,
    secondary_key: &'static str,
    tertiary_key: &'static str,
    default_priority: u16,
    status: &'static str,
    note: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct ErrorResponse {
    code: &'static str,
    field: Option<&'static str>,
    action_index: Option<usize>,
    member_index: Option<usize>,
    message: String,
}

impl ErrorResponse {
    fn new(code: &'static str, field: Option<&'static str>, message: impl Into<String>) -> Self {
        Self {
            code,
            field,
            action_index: None,
            member_index: None,
            message: message.into(),
        }
    }

    fn with_action_index(mut self, action_index: usize) -> Self {
        self.action_index = Some(action_index);
        self
    }

    fn with_member_index(mut self, member_index: usize) -> Self {
        self.member_index = Some(member_index);
        self
    }
}

#[wasm_bindgen(js_name = simulatePartyRotation)]
pub fn simulate_party_rotation_wasm(request: JsValue) -> Result<JsValue, JsValue> {
    let request = serde_wasm_bindgen::from_value(request).map_err(|error| {
        error_to_js(&ErrorResponse::new(
            "INVALID_REQUEST",
            None,
            format!("request does not match party schema version 1: {error}"),
        ))
    })?;
    let response = simulate_party_request(request).map_err(|error| error_to_js(&error))?;
    serde_wasm_bindgen::to_value(&response).map_err(|error| {
        error_to_js(&ErrorResponse::new(
            "RESPONSE_SERIALIZATION_FAILED",
            None,
            error.to_string(),
        ))
    })
}

fn simulate_party_request(request: PartyRequest) -> Result<PartyResponse, ErrorResponse> {
    if request.schema_version != SCHEMA_VERSION {
        return Err(ErrorResponse::new(
            "UNSUPPORTED_SCHEMA_VERSION",
            Some("schemaVersion"),
            format!(
                "schemaVersion {} is unsupported; expected {SCHEMA_VERSION}",
                request.schema_version
            ),
        ));
    }
    if request.members.len() != 4 {
        return Err(ErrorResponse::new(
            "PARTY_REQUIRES_FOUR_MEMBERS",
            Some("members"),
            format!(
                "party requires exactly 4 members; received {}",
                request.members.len()
            ),
        ));
    }

    let members = request
        .members
        .into_iter()
        .map(member_from_request)
        .collect::<Vec<_>>()
        .try_into()
        .expect("member length was checked immediately above");
    let rotation = request
        .rotation
        .into_iter()
        .enumerate()
        .map(|(index, step)| action_from_request(index, step))
        .collect::<Result<Vec<_>, _>>()?;
    let target = target_from_request(request.target);
    let input = PartySimulationInput {
        team: Team { members },
        rotation: Rotation::new(rotation),
        target,
        initial_active: CharacterId::new(request.initial_active_slot),
        measurement_end_frame: Frame::new(request.measurement_end_frame),
    };

    let result = simulate_party(&input).map_err(error_from_core)?;
    Ok(response_from_core(result))
}

fn member_from_request(request: MemberRequest) -> PartyMemberInput {
    PartyMemberInput {
        character: request.character_key.into(),
        constellation: request.constellation,
        talent_level: request.talent_level,
        stats: PartyMemberStats {
            attacker_level: request.attacker_level,
            total_attack: request.total_attack,
            max_health: request.max_health,
            applicable_damage_bonus: percent_to_ratio(request.applicable_damage_bonus_percent),
            crit_rate: percent_to_ratio(request.crit_rate_percent),
            crit_damage: percent_to_ratio(request.crit_damage_percent),
        },
    }
}

fn target_from_request(request: TargetRequest) -> PartyTargetInput {
    let map = request.resistances;
    PartyTargetInput {
        enemy_level: request.enemy_level,
        target_damage_reduction: percent_to_ratio(request.target_damage_reduction_percent),
        defense_reduction: percent_to_ratio(request.defense_reduction_percent),
        defense_ignore: percent_to_ratio(request.defense_ignore_percent),
        resistances: ElementalRatios {
            physical: percent_to_ratio(map.physical.base_resistance_percent),
            pyro: percent_to_ratio(map.pyro.base_resistance_percent),
            hydro: percent_to_ratio(map.hydro.base_resistance_percent),
            electro: percent_to_ratio(map.electro.base_resistance_percent),
            cryo: percent_to_ratio(map.cryo.base_resistance_percent),
            anemo: percent_to_ratio(map.anemo.base_resistance_percent),
            geo: percent_to_ratio(map.geo.base_resistance_percent),
            dendro: percent_to_ratio(map.dendro.base_resistance_percent),
        },
        resistance_reductions: ElementalRatios {
            physical: percent_to_ratio(map.physical.resistance_reduction_percent),
            pyro: percent_to_ratio(map.pyro.resistance_reduction_percent),
            hydro: percent_to_ratio(map.hydro.resistance_reduction_percent),
            electro: percent_to_ratio(map.electro.resistance_reduction_percent),
            cryo: percent_to_ratio(map.cryo.resistance_reduction_percent),
            anemo: percent_to_ratio(map.anemo.resistance_reduction_percent),
            geo: percent_to_ratio(map.geo.resistance_reduction_percent),
            dendro: percent_to_ratio(map.dendro.resistance_reduction_percent),
        },
    }
}

fn action_from_request(
    action_index: usize,
    request: RotationStepRequest,
) -> Result<Action, ErrorResponse> {
    let actor = CharacterId::new(request.actor_slot);
    let kind = match request.kind {
        RotationKindRequest::Skill => ActionKind::Skill {
            variant: request.variant.unwrap_or(0),
        },
        RotationKindRequest::Burst => ActionKind::Burst,
        RotationKindRequest::Swap => ActionKind::Swap {
            to: CharacterId::new(request.to_slot.ok_or_else(|| {
                ErrorResponse::new(
                    "MISSING_ROTATION_FIELD",
                    Some("rotation.toSlot"),
                    "swap action requires toSlot",
                )
                .with_action_index(action_index)
            })?),
        },
        RotationKindRequest::Wait => ActionKind::Wait {
            frames: Frame::new(request.frames.ok_or_else(|| {
                ErrorResponse::new(
                    "MISSING_ROTATION_FIELD",
                    Some("rotation.frames"),
                    "wait action requires frames",
                )
                .with_action_index(action_index)
            })?),
        },
    };
    Ok(Action::new(actor, kind))
}

fn response_from_core(result: PartySimulationResult) -> PartyResponse {
    let hit_counts = result
        .character_summaries
        .iter()
        .map(|summary| {
            result
                .damage_records
                .iter()
                .filter(|hit| hit.owner == summary.owner)
                .count()
        })
        .collect::<Vec<_>>();
    let characters = result
        .character_summaries
        .iter()
        .zip(hit_counts)
        .map(|(summary, hit_count)| CharacterSummaryResponse {
            slot: summary.owner.value(),
            character_key: character_key_name(summary.character),
            name: character_display_name(summary.character),
            hit_count,
            total_damage: summary.total_damage,
            share_percent: ratio_to_percent(summary.share),
        })
        .collect();
    let damage_sources = result
        .source_summaries
        .iter()
        .map(|source| DamageSourceResponse {
            owner_slot: source.owner.value(),
            character_key: character_key_name(source.character),
            source_key: source.source_key,
            element: damage_element_name(source.element),
            hit_count: source.hit_count,
            total_damage: source.total_damage,
            share_percent: ratio_to_percent(source.share),
        })
        .collect();
    let hits = result
        .damage_records
        .iter()
        .map(|owned| OwnedHitResponse {
            event_id: owned.record.event_id.value().to_string(),
            owner_slot: owned.owner.value(),
            character_key: character_key_name(owned.character),
            action_index: owned.action_index,
            frame: owned.record.frame.value(),
            time_seconds: f64::from(owned.record.frame.value()) / f64::from(FRAMES_PER_SECOND),
            source_key: owned.record.source_key,
            element: damage_element_name(owned.record.element),
            multiplier_percent: ratio_to_percent(owned.record.multiplier),
            expected_damage: owned.record.expected_damage,
        })
        .collect();
    let rotation_records = result
        .rotation_records
        .iter()
        .map(|record| {
            let (kind, variant, to_slot, wait_frames) = action_kind_parts(record.kind);
            RotationRecordResponse {
                action_index: record.action_index,
                actor_slot: record.actor.value(),
                character_key: character_key_name(
                    result.character_summaries[usize::from(record.actor.value())].character,
                ),
                kind,
                variant,
                to_slot,
                wait_frames,
                start_frame: record.start_frame.value(),
                end_frame: record.end_frame.value(),
            }
        })
        .collect();
    let timeline = result
        .timeline
        .iter()
        .map(|entry| {
            let (reference_type, reference_id) = event_reference_parts(entry.reference);
            TimelineEntryResponse {
                event_id: entry.event_id.value().to_string(),
                frame: entry.frame.value(),
                kind: event_kind_name(entry.kind),
                owner_slot: match entry.source {
                    Some(EntityRef::Character(owner)) => Some(owner.value()),
                    _ => None,
                },
                reference_type,
                reference_id,
            }
        })
        .collect();
    let warnings = result.warnings.iter().map(warning_from_core).collect();
    let versions = VersionsResponse {
        game_version: result.versions.game_version,
        engine_version: env!("CARGO_PKG_VERSION"),
        character_data: result
            .versions
            .character_data
            .iter()
            .map(|item| CharacterVersionResponse {
                character_key: character_key_name(item.character),
                data_version: item.data_version,
            })
            .collect(),
    };
    let character_provenance = result
        .provenance
        .iter()
        .map(|item| ProvenanceResponse {
            character_key: character_key_name(item.character),
            status: knowledge_status_name(item.status),
            source_urls: item.source_urls.clone(),
            accessed_date: item.accessed_date,
            note: item.note,
        })
        .collect::<Vec<_>>();
    let mut source_urls = Vec::new();
    for item in &character_provenance {
        for source_url in &item.source_urls {
            if !source_urls.contains(source_url) {
                source_urls.push(*source_url);
            }
        }
    }
    let provenance = ProvenanceBundleResponse {
        status: aggregate_knowledge_status(
            result
                .provenance
                .iter()
                .map(|item| item.status)
                .chain(core::iter::once(result.ordering.status)),
        ),
        source_urls,
        accessed_date: result
            .provenance
            .first()
            .map_or_else(|| "—".to_owned(), |item| item.accessed_date.to_owned()),
        note: character_provenance
            .iter()
            .map(|item| format!("{}: {}", item.character_key, item.note))
            .collect::<Vec<_>>()
            .join(" | "),
        characters: character_provenance,
    };

    PartyResponse {
        schema_version: SCHEMA_VERSION,
        engine_version: env!("CARGO_PKG_VERSION"),
        mode: MODE,
        result: PartyResultResponse {
            scenario_key: result.scenario_key,
            input_hash: format!("fnv1a64:{:016x}", result.input_hash),
            summary: SummaryResponse {
                total_damage: result.total_damage,
                system_damage: result.system_damage,
                dps: result.dps,
                max_hit: result.max_hit,
                duration_frames: result.duration_frames.value(),
                duration_seconds: f64::from(result.duration_frames.value())
                    / f64::from(FRAMES_PER_SECOND),
            },
            characters,
            damage_sources,
            hits,
            rotation_records,
            timeline,
            warnings,
            coverage: CoverageResponse {
                status: coverage_status_name(result.coverage.status),
                implemented: result.coverage.implemented,
                unsupported: result.coverage.unsupported,
            },
            versions,
            provenance,
            ordering: OrderingResponse {
                primary_key: result.ordering.primary_key,
                secondary_key: result.ordering.secondary_key,
                tertiary_key: result.ordering.tertiary_key,
                default_priority: result.ordering.default_priority,
                status: knowledge_status_name(result.ordering.status),
                note: result.ordering.note,
            },
        },
    }
}

fn warning_from_core(warning: &PartyWarning) -> WarningResponse {
    match warning {
        PartyWarning::DirectHit { owner, warning } => match warning {
            DirectHitWarning::CritRateClamped {
                requested,
                effective,
            } => WarningResponse {
                code: "CRIT_RATE_CLAMPED",
                owner_slot: Some(owner.value()),
                field: Some("members.critRatePercent"),
                requested_percent: Some(ratio_to_percent(*requested)),
                effective_percent: Some(ratio_to_percent(*effective)),
                message: format!(
                    "critRatePercent was clamped from {} to {}",
                    ratio_to_percent(*requested),
                    ratio_to_percent(*effective)
                ),
            },
            DirectHitWarning::DefenseReductionCapped {
                requested,
                effective,
            } => WarningResponse {
                code: "DEFENSE_REDUCTION_CAPPED",
                owner_slot: Some(owner.value()),
                field: Some("target.defenseReductionPercent"),
                requested_percent: Some(ratio_to_percent(*requested)),
                effective_percent: Some(ratio_to_percent(*effective)),
                message: format!(
                    "defenseReductionPercent was capped from {} to {}",
                    ratio_to_percent(*requested),
                    ratio_to_percent(*effective)
                ),
            },
        },
        PartyWarning::Assumption { code, message } => WarningResponse {
            code,
            owner_slot: None,
            field: None,
            requested_percent: None,
            effective_percent: None,
            message: (*message).to_owned(),
        },
        PartyWarning::TodoResearch { code, message } => WarningResponse {
            code,
            owner_slot: None,
            field: None,
            requested_percent: None,
            effective_percent: None,
            message: (*message).to_owned(),
        },
    }
}

fn error_from_core(error: PartySimulationError) -> ErrorResponse {
    let message = error.to_string();
    match error {
        PartySimulationError::DuplicateCharacter { .. } => {
            ErrorResponse::new("DUPLICATE_CHARACTER", Some("members"), message)
        }
        PartySimulationError::InvalidInitialActive { .. } => {
            ErrorResponse::new("INVALID_INITIAL_ACTIVE", Some("initialActiveSlot"), message)
        }
        PartySimulationError::EmptyRotation => {
            ErrorResponse::new("EMPTY_ROTATION", Some("rotation"), message)
        }
        PartySimulationError::InvalidActor { action_index, .. } => {
            ErrorResponse::new("INVALID_ACTOR", Some("rotation.actorSlot"), message)
                .with_action_index(action_index)
        }
        PartySimulationError::InactiveActor { action_index, .. } => {
            ErrorResponse::new("INACTIVE_ACTOR", Some("rotation.actorSlot"), message)
                .with_action_index(action_index)
        }
        PartySimulationError::InvalidSwapTarget { action_index, .. } => {
            ErrorResponse::new("INVALID_SWAP_TARGET", Some("rotation.toSlot"), message)
                .with_action_index(action_index)
        }
        PartySimulationError::SwapToActive { action_index, .. } => {
            ErrorResponse::new("SWAP_TO_ACTIVE", Some("rotation.toSlot"), message)
                .with_action_index(action_index)
        }
        PartySimulationError::UnsupportedAction { action_index, .. } => {
            ErrorResponse::new("UNSUPPORTED_ACTION", Some("rotation.kind"), message)
                .with_action_index(action_index)
        }
        PartySimulationError::RepeatedCharacterAction { action_index, .. } => ErrorResponse::new(
            "REPEATED_CHARACTER_ACTION",
            Some("rotation.actorSlot"),
            message,
        )
        .with_action_index(action_index),
        PartySimulationError::UnsupportedConstellation { member_index, .. } => ErrorResponse::new(
            "UNSUPPORTED_CONSTELLATION",
            Some("members.constellation"),
            message,
        )
        .with_member_index(member_index),
        PartySimulationError::TalentLevelOutOfRange { member_index, .. } => ErrorResponse::new(
            "TALENT_LEVEL_OUT_OF_RANGE",
            Some("members.talentLevel"),
            message,
        )
        .with_member_index(member_index),
        PartySimulationError::InvalidMemberField {
            member_index,
            field,
            reason,
            ..
        } => ErrorResponse::new(
            input_validation_code(reason),
            Some(member_field_name(field)),
            message,
        )
        .with_member_index(member_index),
        PartySimulationError::InvalidTargetField { field, reason } => ErrorResponse::new(
            input_validation_code(reason),
            Some(target_field_name(field)),
            message,
        ),
        PartySimulationError::AscensionPassiveUnavailable { member_index, .. } => {
            ErrorResponse::new(
                "ASCENSION_PASSIVE_UNAVAILABLE",
                Some("members.attackerLevel"),
                message,
            )
            .with_member_index(member_index)
        }
        PartySimulationError::MeasurementEndIsZero => ErrorResponse::new(
            "MEASUREMENT_END_IS_ZERO",
            Some("measurementEndFrame"),
            message,
        ),
        PartySimulationError::RotationBeyondMeasurement { action_index, .. } => ErrorResponse::new(
            "ROTATION_BEYOND_MEASUREMENT",
            Some("measurementEndFrame"),
            message,
        )
        .with_action_index(action_index),
        PartySimulationError::EventBeyondMeasurement { action_index, .. } => ErrorResponse::new(
            "EVENT_BEYOND_MEASUREMENT",
            Some("measurementEndFrame"),
            message,
        )
        .with_action_index(action_index),
        PartySimulationError::FrameOverflow { action_index } => {
            ErrorResponse::new("FRAME_OVERFLOW", Some("rotation"), message)
                .with_action_index(action_index)
        }
        PartySimulationError::IdentifierExhausted { .. } => {
            ErrorResponse::new("IDENTIFIER_EXHAUSTED", None, message)
        }
        PartySimulationError::Damage {
            action_index,
            error,
        } => direct_hit_error(error, message).with_action_index(action_index),
        PartySimulationError::Engine(error) => engine_error(error, message),
    }
}

fn direct_hit_error(error: DirectHitError, message: String) -> ErrorResponse {
    match error {
        DirectHitError::EmptyBaseTerms => ErrorResponse::new("EMPTY_BASE_TERMS", None, message),
        DirectHitError::ZeroLevel { field } => {
            ErrorResponse::new("ZERO_LEVEL", Some(party_field_name(field)), message)
        }
        DirectHitError::NonFinite { field } => {
            ErrorResponse::new("NON_FINITE_INPUT", Some(party_field_name(field)), message)
        }
        DirectHitError::Negative { field, .. } => {
            ErrorResponse::new("NEGATIVE_INPUT", Some(party_field_name(field)), message)
        }
        DirectHitError::NegativeDamageMultiplier { .. } => ErrorResponse::new(
            "NEGATIVE_DAMAGE_MULTIPLIER",
            Some("target.targetDamageReductionPercent"),
            message,
        ),
        DirectHitError::InvalidDefenseDenominator { .. } => ErrorResponse::new(
            "INVALID_DEFENSE_DENOMINATOR",
            Some("target.defenseIgnorePercent"),
            message,
        ),
        DirectHitError::NonFiniteResult { .. } => {
            ErrorResponse::new("NON_FINITE_RESULT", None, message)
        }
    }
}

fn engine_error(error: EngineError, message: String) -> ErrorResponse {
    match error {
        EngineError::CannotScheduleInPast { .. } => {
            ErrorResponse::new("ENGINE_SCHEDULE_IN_PAST", None, message)
        }
        EngineError::CannotRunBackward { .. } => {
            ErrorResponse::new("ENGINE_RUN_BACKWARD", None, message)
        }
        EngineError::RetrogradeSameFramePriority { .. } => {
            ErrorResponse::new("ENGINE_RETROGRADE_SAME_FRAME_PRIORITY", None, message)
        }
        EngineError::EventIdExhausted => {
            ErrorResponse::new("ENGINE_EVENT_ID_EXHAUSTED", None, message)
        }
    }
}

fn party_field_name(field: &'static str) -> &'static str {
    match field {
        "attacker_level" => "members.attackerLevel",
        "enemy_level" => "target.enemyLevel",
        "base_terms.stat_value" => "members.totalAttack",
        "base_terms.multiplier" | "base_terms.base_damage_multiplier" => "members.talentLevel",
        "additive_base_damage" => "members.maxHealth",
        "damage_bonus" => "members.applicableDamageBonusPercent",
        "target_damage_reduction" => "target.targetDamageReductionPercent",
        "crit_rate" => "members.critRatePercent",
        "crit_damage" => "members.critDamagePercent",
        "defense_reduction" => "target.defenseReductionPercent",
        "defense_ignore" => "target.defenseIgnorePercent",
        "base_resistance" => "target.resistances",
        "resistance_reduction" => "target.resistances",
        _ => field,
    }
}

fn input_validation_code(reason: InputValidationReason) -> &'static str {
    match reason {
        InputValidationReason::Zero => "ZERO_INPUT",
        InputValidationReason::NonFinite => "NON_FINITE_INPUT",
        InputValidationReason::Negative => "NEGATIVE_INPUT",
        InputValidationReason::NegativeDamageMultiplier => "NEGATIVE_DAMAGE_MULTIPLIER",
    }
}

fn member_field_name(field: &'static str) -> &'static str {
    match field {
        "attacker_level" => "members.attackerLevel",
        "total_attack" => "members.totalAttack",
        "max_health" => "members.maxHealth",
        "applicable_damage_bonus" => "members.applicableDamageBonusPercent",
        "crit_rate" => "members.critRatePercent",
        "crit_damage" => "members.critDamagePercent",
        _ => field,
    }
}

fn target_field_name(field: &'static str) -> &'static str {
    match field {
        "enemy_level" => "target.enemyLevel",
        "target_damage_reduction" => "target.targetDamageReductionPercent",
        "defense_reduction" => "target.defenseReductionPercent",
        "defense_ignore" => "target.defenseIgnorePercent",
        "resistances.physical" => "target.resistances.physical.baseResistancePercent",
        "resistances.pyro" => "target.resistances.pyro.baseResistancePercent",
        "resistances.hydro" => "target.resistances.hydro.baseResistancePercent",
        "resistances.electro" => "target.resistances.electro.baseResistancePercent",
        "resistances.cryo" => "target.resistances.cryo.baseResistancePercent",
        "resistances.anemo" => "target.resistances.anemo.baseResistancePercent",
        "resistances.geo" => "target.resistances.geo.baseResistancePercent",
        "resistances.dendro" => "target.resistances.dendro.baseResistancePercent",
        "resistance_reductions.physical" => {
            "target.resistances.physical.resistanceReductionPercent"
        }
        "resistance_reductions.pyro" => "target.resistances.pyro.resistanceReductionPercent",
        "resistance_reductions.hydro" => "target.resistances.hydro.resistanceReductionPercent",
        "resistance_reductions.electro" => "target.resistances.electro.resistanceReductionPercent",
        "resistance_reductions.cryo" => "target.resistances.cryo.resistanceReductionPercent",
        "resistance_reductions.anemo" => "target.resistances.anemo.resistanceReductionPercent",
        "resistance_reductions.geo" => "target.resistances.geo.resistanceReductionPercent",
        "resistance_reductions.dendro" => "target.resistances.dendro.resistanceReductionPercent",
        _ => field,
    }
}

fn action_kind_parts(kind: ActionKind) -> (&'static str, Option<u16>, Option<u16>, Option<u32>) {
    match kind {
        ActionKind::Skill { variant } => ("skill", Some(variant), None, None),
        ActionKind::Burst => ("burst", None, None, None),
        ActionKind::Normal { hit } => ("normal", Some(u16::from(hit)), None, None),
        ActionKind::Charged { variant } => ("charged", Some(variant), None, None),
        ActionKind::Plunge { variant } => ("plunge", Some(variant), None, None),
        ActionKind::Swap { to } => ("swap", None, Some(to.value()), None),
        ActionKind::Wait { frames } => ("wait", None, None, Some(frames.value())),
        ActionKind::Special { .. } => ("special", None, None, None),
    }
}

fn character_key_name(key: CharacterKey) -> &'static str {
    match key {
        CharacterKey::Fischl => "fischl",
        CharacterKey::Bennett => "bennett",
        CharacterKey::Xiangling => "xiangling",
        CharacterKey::Sucrose => "sucrose",
        CharacterKey::Xingqiu => "xingqiu",
        CharacterKey::Nahida => "nahida",
        CharacterKey::Zhongli => "zhongli",
    }
}

fn character_display_name(key: CharacterKey) -> &'static str {
    match key {
        CharacterKey::Fischl => "Fischl",
        CharacterKey::Bennett => "Bennett",
        CharacterKey::Xiangling => "Xiangling",
        CharacterKey::Sucrose => "Sucrose",
        CharacterKey::Xingqiu => "Xingqiu",
        CharacterKey::Nahida => "Nahida",
        CharacterKey::Zhongli => "Zhongli",
    }
}

fn damage_element_name(element: DamageElement) -> &'static str {
    match element {
        DamageElement::Physical => "physical",
        DamageElement::Pyro => "pyro",
        DamageElement::Hydro => "hydro",
        DamageElement::Electro => "electro",
        DamageElement::Cryo => "cryo",
        DamageElement::Anemo => "anemo",
        DamageElement::Geo => "geo",
        DamageElement::Dendro => "dendro",
    }
}

fn event_kind_name(kind: EventKind) -> &'static str {
    match kind {
        EventKind::ActionStart => "actionStart",
        EventKind::ActionEnd => "actionEnd",
        EventKind::AttackHit => "attackHit",
        EventKind::ElementApplication => "elementApplication",
        EventKind::Reaction => "reaction",
        EventKind::Damage => "damage",
        EventKind::ParticleSpawn => "particleSpawn",
        EventKind::ParticleReceive => "particleReceive",
        EventKind::EnergyGain => "energyGain",
        EventKind::BuffApply => "buffApply",
        EventKind::BuffExpire => "buffExpire",
        EventKind::DebuffApply => "debuffApply",
        EventKind::DebuffExpire => "debuffExpire",
        EventKind::CooldownStart => "cooldownStart",
        EventKind::CooldownReady => "cooldownReady",
        EventKind::CharacterSwap => "characterSwap",
        EventKind::SummonTick => "summonTick",
        EventKind::OffFieldAttack => "offFieldAttack",
        EventKind::HpChange => "hpChange",
        EventKind::ShieldChange => "shieldChange",
        EventKind::StatusApply => "statusApply",
        EventKind::StatusExpire => "statusExpire",
        EventKind::Marker => "marker",
    }
}

fn event_reference_parts(reference: EventReference) -> (&'static str, Option<u32>) {
    match reference {
        EventReference::None => ("none", None),
        EventReference::Action(id) => ("action", Some(id.value())),
        EventReference::Attack(id) => ("attack", Some(id.value())),
        EventReference::Buff(id) => ("buff", Some(id.value())),
        EventReference::Status(id) => ("status", Some(id.value())),
        EventReference::Particle(id) => ("particle", Some(id.value())),
        EventReference::Marker(value) => ("marker", Some(value)),
    }
}

fn coverage_status_name(status: CoverageStatus) -> &'static str {
    match status {
        CoverageStatus::Partial => "PARTIAL",
        CoverageStatus::Complete => "COMPLETE",
    }
}

fn knowledge_status_name(status: KnowledgeStatus) -> &'static str {
    match status {
        KnowledgeStatus::Known => "KNOWN",
        KnowledgeStatus::Assumption => "ASSUMPTION",
        KnowledgeStatus::TodoResearch => "TODO_RESEARCH",
        KnowledgeStatus::Unsupported => "UNSUPPORTED",
    }
}

fn aggregate_knowledge_status(statuses: impl IntoIterator<Item = KnowledgeStatus>) -> &'static str {
    let mut rank = 0_u8;
    for status in statuses {
        rank = rank.max(match status {
            KnowledgeStatus::Known => 0,
            KnowledgeStatus::Assumption => 1,
            KnowledgeStatus::TodoResearch => 2,
            KnowledgeStatus::Unsupported => 3,
        });
    }
    match rank {
        0 => "KNOWN",
        1 => "ASSUMPTION",
        2 => "TODO_RESEARCH",
        _ => "UNSUPPORTED",
    }
}

fn percent_to_ratio(value: f64) -> f64 {
    value / 100.0
}

fn ratio_to_percent(value: f64) -> f64 {
    value * 100.0
}

fn error_to_js(error: &ErrorResponse) -> JsValue {
    serde_wasm_bindgen::to_value(error)
        .unwrap_or_else(|_| JsValue::from_str("party simulation error serialization failed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f64 = 1.0e-9;

    fn member(character_key: CharacterKeyRequest) -> MemberRequest {
        MemberRequest {
            character_key,
            attacker_level: 90,
            constellation: 0,
            talent_level: 10,
            total_attack: 1_000.0,
            max_health: 10_000.0,
            applicable_damage_bonus_percent: 0.0,
            crit_rate_percent: 0.0,
            crit_damage_percent: 0.0,
        }
    }

    const fn resistance() -> ResistancePairRequest {
        ResistancePairRequest {
            base_resistance_percent: 0.0,
            resistance_reduction_percent: 0.0,
        }
    }

    fn target() -> TargetRequest {
        TargetRequest {
            enemy_level: 90,
            target_damage_reduction_percent: 0.0,
            defense_reduction_percent: 0.0,
            defense_ignore_percent: 0.0,
            resistances: ResistanceMapRequest {
                physical: resistance(),
                pyro: resistance(),
                hydro: resistance(),
                electro: resistance(),
                cryo: resistance(),
                anemo: resistance(),
                geo: resistance(),
                dendro: resistance(),
            },
        }
    }

    const fn step(
        actor_slot: u16,
        kind: RotationKindRequest,
        to_slot: Option<u16>,
    ) -> RotationStepRequest {
        RotationStepRequest {
            actor_slot,
            kind,
            variant: None,
            to_slot,
            frames: None,
        }
    }

    fn request() -> PartyRequest {
        PartyRequest {
            schema_version: 1,
            initial_active_slot: 0,
            measurement_end_frame: 700,
            members: vec![
                member(CharacterKeyRequest::Fischl),
                member(CharacterKeyRequest::Bennett),
                member(CharacterKeyRequest::Xingqiu),
                member(CharacterKeyRequest::Sucrose),
            ],
            target: target(),
            rotation: vec![
                step(0, RotationKindRequest::Skill, None),
                step(0, RotationKindRequest::Swap, Some(1)),
                step(1, RotationKindRequest::Burst, None),
                step(1, RotationKindRequest::Swap, Some(2)),
                step(2, RotationKindRequest::Skill, None),
                step(2, RotationKindRequest::Swap, Some(3)),
                step(3, RotationKindRequest::Skill, None),
            ],
        }
    }

    #[test]
    fn sample_party_response_preserves_core_aggregates_and_evidence() {
        let response = simulate_party_request(request()).unwrap();
        let result = response.result;

        assert_eq!(response.schema_version, 1);
        assert_eq!(response.mode, "partyRotation");
        assert_eq!(result.hits.len(), 15);
        assert!((result.summary.total_damage - 16_259.76).abs() <= TOLERANCE);
        assert!((result.summary.dps - 16_259.76 * 60.0 / 700.0).abs() <= TOLERANCE);
        assert_eq!(result.characters.len(), 4);
        assert_eq!(result.rotation_records[0].variant, Some(0));
        assert_eq!(result.rotation_records[1].kind, "swap");
        assert_eq!(result.rotation_records[1].to_slot, Some(1));
        assert_eq!(
            result
                .characters
                .iter()
                .map(|character| character.character_key)
                .collect::<Vec<_>>(),
            ["fischl", "bennett", "xingqiu", "sucrose"]
        );
        assert_eq!(result.coverage.status, "PARTIAL");
        assert_eq!(result.provenance.status, "ASSUMPTION");
        assert_eq!(result.provenance.characters.len(), 4);
        assert!(result.provenance.source_urls.len() >= 8);
        assert_eq!(result.ordering.tertiary_key, "eventId");
        assert!(result.input_hash.starts_with("fnv1a64:"));
    }

    #[test]
    fn schema_and_exact_party_size_fail_before_core_execution() {
        let mut wrong_schema = request();
        wrong_schema.schema_version = 2;
        assert_eq!(
            simulate_party_request(wrong_schema).unwrap_err().code,
            "UNSUPPORTED_SCHEMA_VERSION"
        );

        let mut short_party = request();
        short_party.members.pop();
        assert_eq!(
            simulate_party_request(short_party).unwrap_err().code,
            "PARTY_REQUIRES_FOUR_MEMBERS"
        );
    }

    #[test]
    fn every_character_key_maps_to_the_core_enum() {
        let cases = [
            (CharacterKeyRequest::Fischl, CharacterKey::Fischl),
            (CharacterKeyRequest::Bennett, CharacterKey::Bennett),
            (CharacterKeyRequest::Xiangling, CharacterKey::Xiangling),
            (CharacterKeyRequest::Sucrose, CharacterKey::Sucrose),
            (CharacterKeyRequest::Xingqiu, CharacterKey::Xingqiu),
            (CharacterKeyRequest::Nahida, CharacterKey::Nahida),
            (CharacterKeyRequest::Zhongli, CharacterKey::Zhongli),
        ];
        for (request_key, core_key) in cases {
            assert_eq!(CharacterKey::from(request_key), core_key);
        }
    }

    #[test]
    fn zhongli_a4_level_error_maps_to_the_member_level_field() {
        let error = error_from_core(PartySimulationError::AscensionPassiveUnavailable {
            member_index: 2,
            character: CharacterKey::Zhongli,
            attacker_level: 69,
            required_level: 70,
        });
        assert_eq!(error.code, "ASCENSION_PASSIVE_UNAVAILABLE");
        assert_eq!(error.field, Some("members.attackerLevel"));
        assert_eq!(error.member_index, Some(2));

        let repeated = error_from_core(PartySimulationError::RepeatedCharacterAction {
            action_index: 5,
            character: CharacterKey::Fischl,
        });
        assert_eq!(repeated.code, "REPEATED_CHARACTER_ACTION");
        assert_eq!(repeated.field, Some("rotation.actorSlot"));
        assert_eq!(repeated.action_index, Some(5));

        let member_input = error_from_core(PartySimulationError::InvalidMemberField {
            member_index: 1,
            character: CharacterKey::Bennett,
            field: "total_attack",
            reason: InputValidationReason::NonFinite,
        });
        assert_eq!(member_input.code, "NON_FINITE_INPUT");
        assert_eq!(member_input.field, Some("members.totalAttack"));
        assert_eq!(member_input.member_index, Some(1));

        let target_input = error_from_core(PartySimulationError::InvalidTargetField {
            field: "resistances.cryo",
            reason: InputValidationReason::NonFinite,
        });
        assert_eq!(target_input.code, "NON_FINITE_INPUT");
        assert_eq!(
            target_input.field,
            Some("target.resistances.cryo.baseResistancePercent")
        );
    }
}
