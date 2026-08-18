//! Browser transport boundary for implemented `simulation-core` operations.
//!
//! The adapter owns schema validation, JavaScript serialization, and the UI's
//! percentage-to-ratio conversion. Damage formulas remain in
//! `simulation-core`.

use serde::{Deserialize, Serialize};
use simulation_core::{
    calculate_direct_expected_damage, simulate_fischl_oz, BaseDamageTerm, CoverageStatus,
    DamageElement, DirectHitError, DirectHitInput, DirectHitResult, DirectHitWarning, EngineError,
    EventKind, EventReference, FischlOzError, FischlOzInput, KnowledgeStatus, ResistanceBranch,
    ScalingStat, SimulationResult, DIRECT_HIT_FORMULA_SOURCE_CHECKED_AT,
    DIRECT_HIT_FORMULA_SOURCE_URL, FRAMES_PER_SECOND,
};
use wasm_bindgen::prelude::*;

mod party;
pub use party::simulate_party_rotation_wasm;

const SCHEMA_VERSION: u16 = 1;
const MODE: &str = "directExpectedHit";
const FISCHL_MODE: &str = "fischlOzField";

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DirectHitRequest {
    schema_version: u16,
    attacker_level: u16,
    enemy_level: u16,
    base_terms: Vec<BaseTermRequest>,
    additive_base_damage: f64,
    damage_bonus_percent: f64,
    target_damage_reduction_percent: f64,
    crit_rate_percent: f64,
    crit_damage_percent: f64,
    defense_reduction_percent: f64,
    defense_ignore_percent: f64,
    base_resistance_percent: f64,
    resistance_reduction_percent: f64,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FischlOzRequest {
    schema_version: u16,
    attacker_level: u16,
    constellation: u8,
    skill_talent_level: u8,
    total_attack: f64,
    applicable_damage_bonus_percent: f64,
    target_damage_reduction_percent: f64,
    crit_rate_percent: f64,
    crit_damage_percent: f64,
    defense_reduction_percent: f64,
    defense_ignore_percent: f64,
    enemy_level: u16,
    electro_resistance_percent: f64,
    resistance_reduction_percent: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct FischlOzResponse {
    schema_version: u16,
    engine_version: &'static str,
    mode: &'static str,
    result: FischlOzResultResponse,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct FischlOzResultResponse {
    character: CharacterResponse,
    scenario_key: &'static str,
    input_hash: String,
    summary: SimulationSummaryResponse,
    damage_sources: Vec<DamageSourceResponse>,
    hits: Vec<HitResponse>,
    timeline: Vec<TimelineEntryResponse>,
    warnings: Vec<WarningResponse>,
    coverage: CoverageResponse,
    versions: VersionsResponse,
    provenance: SimulationProvenanceResponse,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct CharacterResponse {
    key: &'static str,
    name: &'static str,
    constellation: u8,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct SimulationSummaryResponse {
    total_damage: f64,
    system_damage: f64,
    dps: f64,
    max_hit: f64,
    duration_frames: u32,
    duration_seconds: f64,
    character_share_percent: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct DamageSourceResponse {
    source_key: &'static str,
    element: &'static str,
    hit_count: usize,
    total_damage: f64,
    share_percent: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct HitResponse {
    event_id: String,
    frame: u32,
    time_seconds: f64,
    source_key: &'static str,
    element: &'static str,
    multiplier_percent: f64,
    expected_damage: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct TimelineEntryResponse {
    event_id: String,
    frame: u32,
    kind: &'static str,
    reference_type: &'static str,
    reference_id: Option<u32>,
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
    data_version: &'static str,
    engine_version: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct SimulationProvenanceResponse {
    status: &'static str,
    source_urls: Vec<&'static str>,
    accessed_date: &'static str,
    note: &'static str,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BaseTermRequest {
    scaling_stat: ScalingStatRequest,
    stat_value: f64,
    multiplier_percent: f64,
    base_damage_multiplier_percent: f64,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum ScalingStatRequest {
    Attack,
    Defense,
    #[serde(rename = "maxHealth", alias = "health", alias = "maxHp")]
    MaxHp,
    #[serde(alias = "em")]
    ElementalMastery,
}

impl From<ScalingStatRequest> for ScalingStat {
    fn from(value: ScalingStatRequest) -> Self {
        match value {
            ScalingStatRequest::Attack => Self::Attack,
            ScalingStatRequest::Defense => Self::Defense,
            ScalingStatRequest::MaxHp => Self::MaxHealth,
            ScalingStatRequest::ElementalMastery => Self::ElementalMastery,
        }
    }
}

impl From<ScalingStat> for ScalingStatRequest {
    fn from(value: ScalingStat) -> Self {
        match value {
            ScalingStat::Attack => Self::Attack,
            ScalingStat::Defense => Self::Defense,
            ScalingStat::MaxHealth => Self::MaxHp,
            ScalingStat::ElementalMastery => Self::ElementalMastery,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct DirectHitResponse {
    schema_version: u16,
    engine_version: &'static str,
    mode: &'static str,
    result: DirectHitResultResponse,
    provenance: ProvenanceResponse,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct DirectHitResultResponse {
    final_damage: f64,
    breakdown: FormulaBreakdownResponse,
    warnings: Vec<WarningResponse>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct FormulaBreakdownResponse {
    base_terms: Vec<ResolvedBaseTermResponse>,
    base_damage_sum: f64,
    additive_base_damage: f64,
    damage_bonus_percent: f64,
    target_damage_reduction_percent: f64,
    damage_multiplier: f64,
    crit: CritBreakdownResponse,
    defense: DefenseBreakdownResponse,
    resistance: ResistanceBreakdownResponse,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct ResolvedBaseTermResponse {
    scaling_stat: ScalingStatRequest,
    stat_value: f64,
    multiplier_percent: f64,
    base_damage_multiplier_percent: f64,
    contribution: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct CritBreakdownResponse {
    requested_rate_percent: f64,
    effective_rate_percent: f64,
    damage_percent: f64,
    factor: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct DefenseBreakdownResponse {
    attacker_level: u16,
    enemy_level: u16,
    requested_reduction_percent: f64,
    effective_reduction_percent: f64,
    ignore_percent: f64,
    factor: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct ResistanceBreakdownResponse {
    base_resistance_percent: f64,
    reduction_percent: f64,
    effective_resistance_percent: f64,
    branch: &'static str,
    factor: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct WarningResponse {
    code: &'static str,
    field: &'static str,
    requested_percent: f64,
    effective_percent: f64,
    message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct ProvenanceResponse {
    formula: FormulaProvenance,
    inputs: InputProvenance,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct FormulaProvenance {
    status: &'static str,
    source_url: &'static str,
    accessed_date: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct InputProvenance {
    status: &'static str,
    note: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct ErrorResponse {
    schema_version: u16,
    code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<&'static str>,
    message: String,
}

impl ErrorResponse {
    fn new(code: &'static str, field: Option<&'static str>, message: impl Into<String>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            code,
            field,
            message: message.into(),
        }
    }
}

/// Calculates one non-reaction expected direct hit using the canonical Rust
/// formula. Ratio inputs at this boundary are expressed as percentages.
#[wasm_bindgen(js_name = calculateDirectHit)]
pub fn calculate_direct_hit(request: JsValue) -> Result<JsValue, JsValue> {
    let request = serde_wasm_bindgen::from_value(request).map_err(|error| {
        error_to_js(&ErrorResponse::new(
            "INVALID_REQUEST",
            None,
            format!("request does not match schema version 1: {error}"),
        ))
    })?;

    let response = calculate_request(request).map_err(|error| error_to_js(&error))?;
    serde_wasm_bindgen::to_value(&response).map_err(|error| {
        error_to_js(&ErrorResponse::new(
            "RESPONSE_SERIALIZATION_FAILED",
            None,
            error.to_string(),
        ))
    })
}

/// Simulates the source-pinned Fischl C0 Nightrider/Oz field slice.
/// Percentage inputs are converted to ratios only at this transport boundary.
#[wasm_bindgen(js_name = simulateFischlOz)]
pub fn simulate_fischl_oz_wasm(request: JsValue) -> Result<JsValue, JsValue> {
    let request = serde_wasm_bindgen::from_value(request).map_err(|error| {
        error_to_js(&ErrorResponse::new(
            "INVALID_REQUEST",
            None,
            format!("request does not match schema version 1: {error}"),
        ))
    })?;

    let response = simulate_fischl_request(request).map_err(|error| error_to_js(&error))?;
    serde_wasm_bindgen::to_value(&response).map_err(|error| {
        error_to_js(&ErrorResponse::new(
            "RESPONSE_SERIALIZATION_FAILED",
            None,
            error.to_string(),
        ))
    })
}

fn simulate_fischl_request(request: FischlOzRequest) -> Result<FischlOzResponse, ErrorResponse> {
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

    let input = FischlOzInput {
        attacker_level: request.attacker_level,
        constellation: request.constellation,
        skill_talent_level: request.skill_talent_level,
        total_attack: request.total_attack,
        applicable_damage_bonus: percent_to_ratio(request.applicable_damage_bonus_percent),
        target_damage_reduction: percent_to_ratio(request.target_damage_reduction_percent),
        crit_rate: percent_to_ratio(request.crit_rate_percent),
        crit_damage: percent_to_ratio(request.crit_damage_percent),
        defense_reduction: percent_to_ratio(request.defense_reduction_percent),
        defense_ignore: percent_to_ratio(request.defense_ignore_percent),
        enemy_level: request.enemy_level,
        electro_resistance: percent_to_ratio(request.electro_resistance_percent),
        resistance_reduction: percent_to_ratio(request.resistance_reduction_percent),
    };

    let result = simulate_fischl_oz(&input).map_err(fischl_error_from_core)?;
    Ok(fischl_response_from_core(request.constellation, result))
}

fn calculate_request(request: DirectHitRequest) -> Result<DirectHitResponse, ErrorResponse> {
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

    let base_terms = request
        .base_terms
        .iter()
        .map(|term| BaseDamageTerm {
            scaling_stat: term.scaling_stat.into(),
            stat_value: term.stat_value,
            multiplier: percent_to_ratio(term.multiplier_percent),
            base_damage_multiplier: percent_to_ratio(term.base_damage_multiplier_percent),
        })
        .collect();

    let input = DirectHitInput {
        attacker_level: request.attacker_level,
        enemy_level: request.enemy_level,
        base_terms,
        additive_base_damage: request.additive_base_damage,
        damage_bonus: percent_to_ratio(request.damage_bonus_percent),
        target_damage_reduction: percent_to_ratio(request.target_damage_reduction_percent),
        crit_rate: percent_to_ratio(request.crit_rate_percent),
        crit_damage: percent_to_ratio(request.crit_damage_percent),
        defense_reduction: percent_to_ratio(request.defense_reduction_percent),
        defense_ignore: percent_to_ratio(request.defense_ignore_percent),
        base_resistance: percent_to_ratio(request.base_resistance_percent),
        resistance_reduction: percent_to_ratio(request.resistance_reduction_percent),
    };

    let result = calculate_direct_expected_damage(&input).map_err(error_from_core)?;

    Ok(response_from_core(request, result))
}

fn response_from_core(request: DirectHitRequest, result: DirectHitResult) -> DirectHitResponse {
    let warnings = result.warnings.into_iter().map(warning_from_core).collect();
    let breakdown = result.breakdown;
    let base_terms = breakdown
        .base_terms
        .into_iter()
        .map(|term| ResolvedBaseTermResponse {
            scaling_stat: term.scaling_stat.into(),
            stat_value: term.stat_value,
            multiplier_percent: ratio_to_percent(term.multiplier),
            base_damage_multiplier_percent: ratio_to_percent(term.base_damage_multiplier),
            contribution: term.contribution,
        })
        .collect();

    DirectHitResponse {
        schema_version: SCHEMA_VERSION,
        engine_version: env!("CARGO_PKG_VERSION"),
        mode: MODE,
        result: DirectHitResultResponse {
            final_damage: breakdown.final_damage,
            breakdown: FormulaBreakdownResponse {
                base_terms,
                base_damage_sum: breakdown.base_damage_sum,
                additive_base_damage: breakdown.additive_base_damage,
                damage_bonus_percent: request.damage_bonus_percent,
                target_damage_reduction_percent: request.target_damage_reduction_percent,
                damage_multiplier: breakdown.damage_multiplier,
                crit: CritBreakdownResponse {
                    requested_rate_percent: ratio_to_percent(breakdown.crit.requested_rate),
                    effective_rate_percent: ratio_to_percent(breakdown.crit.effective_rate),
                    damage_percent: ratio_to_percent(breakdown.crit.damage),
                    factor: breakdown.crit.factor,
                },
                defense: DefenseBreakdownResponse {
                    attacker_level: breakdown.defense.attacker_level,
                    enemy_level: breakdown.defense.enemy_level,
                    requested_reduction_percent: ratio_to_percent(
                        breakdown.defense.requested_reduction,
                    ),
                    effective_reduction_percent: ratio_to_percent(
                        breakdown.defense.effective_reduction,
                    ),
                    ignore_percent: ratio_to_percent(breakdown.defense.ignore),
                    factor: breakdown.defense.factor,
                },
                resistance: ResistanceBreakdownResponse {
                    base_resistance_percent: ratio_to_percent(
                        breakdown.resistance.base_resistance,
                    ),
                    reduction_percent: ratio_to_percent(breakdown.resistance.reduction),
                    effective_resistance_percent: ratio_to_percent(
                        breakdown.resistance.effective_resistance,
                    ),
                    branch: resistance_branch_name(breakdown.resistance.branch),
                    factor: breakdown.resistance.factor,
                },
            },
            warnings,
        },
        provenance: ProvenanceResponse {
            formula: FormulaProvenance {
                status: "KNOWN",
                source_url: DIRECT_HIT_FORMULA_SOURCE_URL,
                accessed_date: DIRECT_HIT_FORMULA_SOURCE_CHECKED_AT,
            },
            inputs: InputProvenance {
                status: "USER_INPUT",
                note: "All numeric combat values came from the request; no character data was inferred.",
            },
        },
    }
}

fn fischl_response_from_core(constellation: u8, result: SimulationResult) -> FischlOzResponse {
    let character_share_percent = if result.total_damage == 0.0 {
        0.0
    } else {
        ratio_to_percent((result.total_damage - result.system_damage) / result.total_damage)
    };
    let damage_sources = result
        .damage_sources
        .into_iter()
        .map(|source| DamageSourceResponse {
            source_key: source.source_key,
            element: damage_element_name(source.element),
            hit_count: source.hit_count,
            total_damage: source.total_damage,
            share_percent: ratio_to_percent(source.share),
        })
        .collect();
    let hits = result
        .damage_records
        .into_iter()
        .map(|hit| HitResponse {
            event_id: hit.event_id.value().to_string(),
            frame: hit.frame.value(),
            time_seconds: f64::from(hit.frame.value()) / f64::from(FRAMES_PER_SECOND),
            source_key: hit.source_key,
            element: damage_element_name(hit.element),
            multiplier_percent: ratio_to_percent(hit.multiplier),
            expected_damage: hit.expected_damage,
        })
        .collect();
    let timeline = result
        .timeline
        .into_iter()
        .map(|entry| {
            let (reference_type, reference_id) = event_reference_parts(entry.reference);
            TimelineEntryResponse {
                event_id: entry.event_id.value().to_string(),
                frame: entry.frame.value(),
                kind: event_kind_name(entry.kind),
                reference_type,
                reference_id,
            }
        })
        .collect();
    let warnings = result.warnings.into_iter().map(warning_from_core).collect();

    FischlOzResponse {
        schema_version: SCHEMA_VERSION,
        engine_version: env!("CARGO_PKG_VERSION"),
        mode: FISCHL_MODE,
        result: FischlOzResultResponse {
            character: CharacterResponse {
                key: result.character_key,
                name: "Fischl",
                constellation,
            },
            scenario_key: result.scenario_key,
            input_hash: format!("fnv1a64:{:016x}", result.input_hash),
            summary: SimulationSummaryResponse {
                total_damage: result.total_damage,
                system_damage: result.system_damage,
                dps: result.dps,
                max_hit: result.max_hit,
                duration_frames: result.duration_frames.value(),
                duration_seconds: f64::from(result.duration_frames.value())
                    / f64::from(FRAMES_PER_SECOND),
                character_share_percent,
            },
            damage_sources,
            hits,
            timeline,
            warnings,
            coverage: CoverageResponse {
                status: coverage_status_name(result.coverage.status),
                implemented: result.coverage.implemented,
                unsupported: result.coverage.unsupported,
            },
            versions: VersionsResponse {
                game_version: result.versions.game_version,
                data_version: result.versions.data_version,
                engine_version: env!("CARGO_PKG_VERSION"),
            },
            provenance: SimulationProvenanceResponse {
                status: knowledge_status_name(result.provenance.status),
                source_urls: result.provenance.source_urls,
                accessed_date: result.provenance.accessed_date,
                note: result.provenance.note,
            },
        },
    }
}

fn warning_from_core(warning: DirectHitWarning) -> WarningResponse {
    match warning {
        DirectHitWarning::CritRateClamped {
            requested,
            effective,
        } => WarningResponse {
            code: "CRIT_RATE_CLAMPED",
            field: "critRatePercent",
            requested_percent: ratio_to_percent(requested),
            effective_percent: ratio_to_percent(effective),
            message: format!(
                "critRatePercent was clamped from {} to {}",
                ratio_to_percent(requested),
                ratio_to_percent(effective)
            ),
        },
        DirectHitWarning::DefenseReductionCapped {
            requested,
            effective,
        } => WarningResponse {
            code: "DEFENSE_REDUCTION_CAPPED",
            field: "defenseReductionPercent",
            requested_percent: ratio_to_percent(requested),
            effective_percent: ratio_to_percent(effective),
            message: format!(
                "defenseReductionPercent was capped from {} to {}",
                ratio_to_percent(requested),
                ratio_to_percent(effective)
            ),
        },
    }
}

fn error_from_core(error: DirectHitError) -> ErrorResponse {
    let message = error.to_string();
    match error {
        DirectHitError::EmptyBaseTerms => {
            ErrorResponse::new("EMPTY_BASE_TERMS", Some("baseTerms"), message)
        }
        DirectHitError::ZeroLevel { field } => {
            ErrorResponse::new("ZERO_LEVEL", Some(transport_field_name(field)), message)
        }
        DirectHitError::NonFinite { field } => ErrorResponse::new(
            "NON_FINITE_INPUT",
            Some(transport_field_name(field)),
            message,
        ),
        DirectHitError::Negative { field, .. } => {
            ErrorResponse::new("NEGATIVE_INPUT", Some(transport_field_name(field)), message)
        }
        DirectHitError::NegativeDamageMultiplier { .. } => ErrorResponse::new(
            "NEGATIVE_DAMAGE_MULTIPLIER",
            Some("targetDamageReductionPercent"),
            message,
        ),
        DirectHitError::InvalidDefenseDenominator { .. } => ErrorResponse::new(
            "INVALID_DEFENSE_DENOMINATOR",
            Some("defenseIgnorePercent"),
            message,
        ),
        DirectHitError::NonFiniteResult { .. } => {
            ErrorResponse::new("NON_FINITE_RESULT", None, message)
        }
    }
}

fn fischl_error_from_core(error: FischlOzError) -> ErrorResponse {
    let message = error.to_string();
    match error {
        FischlOzError::UnsupportedConstellation { .. } => {
            ErrorResponse::new("UNSUPPORTED_CONSTELLATION", Some("constellation"), message)
        }
        FischlOzError::TalentLevelOutOfRange { .. } => ErrorResponse::new(
            "TALENT_LEVEL_OUT_OF_RANGE",
            Some("skillTalentLevel"),
            message,
        ),
        FischlOzError::UnsupportedTalentLevelForC0 { .. } => ErrorResponse::new(
            "UNSUPPORTED_TALENT_LEVEL_FOR_CONSTELLATION",
            Some("skillTalentLevel"),
            message,
        ),
        FischlOzError::Damage(error) => fischl_damage_error_from_core(error),
        FischlOzError::Engine(error) => match error {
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
        },
    }
}

fn fischl_damage_error_from_core(error: DirectHitError) -> ErrorResponse {
    let message = error.to_string();
    match error {
        DirectHitError::EmptyBaseTerms => ErrorResponse::new("EMPTY_BASE_TERMS", None, message),
        DirectHitError::ZeroLevel { field } => ErrorResponse::new(
            "ZERO_LEVEL",
            Some(fischl_transport_field_name(field)),
            message,
        ),
        DirectHitError::NonFinite { field } => ErrorResponse::new(
            "NON_FINITE_INPUT",
            Some(fischl_transport_field_name(field)),
            message,
        ),
        DirectHitError::Negative { field, .. } => ErrorResponse::new(
            "NEGATIVE_INPUT",
            Some(fischl_transport_field_name(field)),
            message,
        ),
        DirectHitError::NegativeDamageMultiplier { .. } => ErrorResponse::new(
            "NEGATIVE_DAMAGE_MULTIPLIER",
            Some("targetDamageReductionPercent"),
            message,
        ),
        DirectHitError::InvalidDefenseDenominator { .. } => ErrorResponse::new(
            "INVALID_DEFENSE_DENOMINATOR",
            Some("defenseIgnorePercent"),
            message,
        ),
        DirectHitError::NonFiniteResult { .. } => {
            ErrorResponse::new("NON_FINITE_RESULT", None, message)
        }
    }
}

fn fischl_transport_field_name(field: &'static str) -> &'static str {
    match field {
        "attacker_level" => "attackerLevel",
        "enemy_level" => "enemyLevel",
        "base_terms.stat_value" => "totalAttack",
        "base_terms.multiplier" | "base_terms.base_damage_multiplier" => "skillTalentLevel",
        "additive_base_damage" => "totalAttack",
        "damage_bonus" => "applicableDamageBonusPercent",
        "target_damage_reduction" => "targetDamageReductionPercent",
        "crit_rate" => "critRatePercent",
        "crit_damage" => "critDamagePercent",
        "defense_reduction" => "defenseReductionPercent",
        "defense_ignore" => "defenseIgnorePercent",
        "base_resistance" => "electroResistancePercent",
        "resistance_reduction" => "resistanceReductionPercent",
        _ => field,
    }
}

fn transport_field_name(field: &'static str) -> &'static str {
    match field {
        "attacker_level" => "attackerLevel",
        "enemy_level" => "enemyLevel",
        "base_terms.stat_value" => "baseTerms[].statValue",
        "base_terms.multiplier" => "baseTerms[].multiplierPercent",
        "base_terms.base_damage_multiplier" => "baseTerms[].baseDamageMultiplierPercent",
        "additive_base_damage" => "additiveBaseDamage",
        "damage_bonus" => "damageBonusPercent",
        "target_damage_reduction" => "targetDamageReductionPercent",
        "crit_rate" => "critRatePercent",
        "crit_damage" => "critDamagePercent",
        "defense_reduction" => "defenseReductionPercent",
        "defense_ignore" => "defenseIgnorePercent",
        "base_resistance" => "baseResistancePercent",
        "resistance_reduction" => "resistanceReductionPercent",
        _ => field,
    }
}

const fn damage_element_name(element: DamageElement) -> &'static str {
    match element {
        DamageElement::Physical => "physical",
        DamageElement::Electro => "electro",
    }
}

const fn coverage_status_name(status: CoverageStatus) -> &'static str {
    match status {
        CoverageStatus::Partial => "PARTIAL",
        CoverageStatus::Complete => "COMPLETE",
    }
}

const fn knowledge_status_name(status: KnowledgeStatus) -> &'static str {
    match status {
        KnowledgeStatus::Known => "KNOWN",
        KnowledgeStatus::Assumption => "ASSUMPTION",
        KnowledgeStatus::TodoResearch => "TODO_RESEARCH",
        KnowledgeStatus::Unsupported => "UNSUPPORTED",
    }
}

const fn event_kind_name(kind: EventKind) -> &'static str {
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

const fn event_reference_parts(reference: EventReference) -> (&'static str, Option<u32>) {
    match reference {
        EventReference::None => ("none", None),
        EventReference::Action(id) => ("action", Some(id.value())),
        EventReference::Attack(id) => ("attack", Some(id.value())),
        EventReference::Buff(id) => ("buff", Some(id.value())),
        EventReference::Status(id) => ("status", Some(id.value())),
        EventReference::Particle(id) => ("particle", Some(id.value())),
        EventReference::Marker(id) => ("marker", Some(id)),
    }
}

const fn resistance_branch_name(branch: ResistanceBranch) -> &'static str {
    match branch {
        ResistanceBranch::Negative => "negative",
        ResistanceBranch::Standard => "standard",
        ResistanceBranch::High => "high",
    }
}

fn error_to_js(error: &ErrorResponse) -> JsValue {
    serde_wasm_bindgen::to_value(error)
        .unwrap_or_else(|_| JsValue::from_str("failed to serialize structured error"))
}

const fn percent_to_ratio(value: f64) -> f64 {
    value / 100.0
}

const fn ratio_to_percent(value: f64) -> f64 {
    value * 100.0
}

#[cfg(test)]
mod tests {
    use super::{
        calculate_request, simulate_fischl_request, BaseTermRequest, DirectHitRequest,
        ErrorResponse, FischlOzRequest, ScalingStatRequest,
    };

    fn fixture_request() -> DirectHitRequest {
        DirectHitRequest {
            schema_version: 1,
            attacker_level: 90,
            enemy_level: 90,
            base_terms: vec![BaseTermRequest {
                scaling_stat: ScalingStatRequest::Attack,
                stat_value: 2_000.0,
                multiplier_percent: 200.0,
                base_damage_multiplier_percent: 100.0,
            }],
            additive_base_damage: 0.0,
            damage_bonus_percent: 50.0,
            target_damage_reduction_percent: 0.0,
            crit_rate_percent: 50.0,
            crit_damage_percent: 100.0,
            defense_reduction_percent: 0.0,
            defense_ignore_percent: 0.0,
            base_resistance_percent: 10.0,
            resistance_reduction_percent: 0.0,
        }
    }

    fn fischl_fixture_request() -> FischlOzRequest {
        FischlOzRequest {
            schema_version: 1,
            attacker_level: 90,
            constellation: 0,
            skill_talent_level: 10,
            total_attack: 1_000.0,
            applicable_damage_bonus_percent: 0.0,
            target_damage_reduction_percent: 0.0,
            crit_rate_percent: 0.0,
            crit_damage_percent: 0.0,
            defense_reduction_percent: 0.0,
            defense_ignore_percent: 0.0,
            enemy_level: 90,
            electro_resistance_percent: 0.0,
            resistance_reduction_percent: 0.0,
        }
    }

    #[test]
    fn percentage_boundary_matches_the_4050_fixture() {
        let response = calculate_request(fixture_request()).unwrap();

        assert!((response.result.final_damage - 4_050.0).abs() < 1.0e-9);
        assert!((response.result.breakdown.damage_multiplier - 1.5).abs() < 1.0e-12);
        assert!((response.result.breakdown.crit.factor - 1.5).abs() < 1.0e-12);
        assert!((response.result.breakdown.defense.factor - 0.5).abs() < 1.0e-12);
        assert!((response.result.breakdown.resistance.factor - 0.9).abs() < 1.0e-12);
    }

    #[test]
    fn rejects_an_unknown_schema_before_calling_core() {
        let mut request = fixture_request();
        request.schema_version = 2;

        assert_eq!(
            calculate_request(request).unwrap_err(),
            ErrorResponse::new(
                "UNSUPPORTED_SCHEMA_VERSION",
                Some("schemaVersion"),
                "schemaVersion 2 is unsupported; expected 1",
            )
        );
    }

    #[test]
    fn maps_every_supported_scaling_stat() {
        let mut request = fixture_request();
        request.base_terms = vec![
            BaseTermRequest {
                scaling_stat: ScalingStatRequest::Attack,
                stat_value: 1_000.0,
                multiplier_percent: 25.0,
                base_damage_multiplier_percent: 100.0,
            },
            BaseTermRequest {
                scaling_stat: ScalingStatRequest::Defense,
                stat_value: 800.0,
                multiplier_percent: 25.0,
                base_damage_multiplier_percent: 100.0,
            },
            BaseTermRequest {
                scaling_stat: ScalingStatRequest::MaxHp,
                stat_value: 20_000.0,
                multiplier_percent: 2.5,
                base_damage_multiplier_percent: 100.0,
            },
            BaseTermRequest {
                scaling_stat: ScalingStatRequest::ElementalMastery,
                stat_value: 500.0,
                multiplier_percent: 10.0,
                base_damage_multiplier_percent: 100.0,
            },
        ];
        request.damage_bonus_percent = 0.0;
        request.crit_rate_percent = 0.0;
        request.base_resistance_percent = 0.0;

        let response = calculate_request(request).unwrap();

        assert_eq!(response.result.breakdown.base_terms.len(), 4);
        assert_eq!(
            response
                .result
                .breakdown
                .base_terms
                .iter()
                .map(|term| term.scaling_stat)
                .collect::<Vec<_>>(),
            vec![
                ScalingStatRequest::Attack,
                ScalingStatRequest::Defense,
                ScalingStatRequest::MaxHp,
                ScalingStatRequest::ElementalMastery,
            ]
        );
        assert!((response.result.breakdown.base_damage_sum - 1_000.0).abs() < 1.0e-9);
    }

    #[test]
    fn fischl_percentage_boundary_matches_the_core_fixture() {
        let response = simulate_fischl_request(fischl_fixture_request()).unwrap();

        assert_eq!(response.mode, "fischlOzField");
        assert_eq!(response.result.character.key, "fischl");
        assert_eq!(response.result.character.name, "Fischl");
        assert_eq!(response.result.character.constellation, 0);
        assert!((response.result.summary.total_damage - 9_030.96).abs() < 1.0e-9);
        assert_eq!(response.result.summary.duration_frames, 623);
        assert_eq!(response.result.hits.len(), 11);
        assert_eq!(response.result.summary.character_share_percent, 100.0);
        assert!(response.result.input_hash.starts_with("fnv1a64:"));
        assert_eq!(response.result.input_hash.len(), "fnv1a64:".len() + 16);
    }

    #[test]
    fn fischl_rejects_schema_constellation_and_talent_errors() {
        let mut schema = fischl_fixture_request();
        schema.schema_version = 2;
        assert_eq!(
            simulate_fischl_request(schema).unwrap_err(),
            ErrorResponse::new(
                "UNSUPPORTED_SCHEMA_VERSION",
                Some("schemaVersion"),
                "schemaVersion 2 is unsupported; expected 1",
            )
        );

        let mut constellation = fischl_fixture_request();
        constellation.constellation = 1;
        assert_eq!(
            simulate_fischl_request(constellation).unwrap_err(),
            ErrorResponse::new(
                "UNSUPPORTED_CONSTELLATION",
                Some("constellation"),
                "Fischl constellation 1 is unsupported; this slice implements C0 only",
            )
        );

        let mut talent = fischl_fixture_request();
        talent.skill_talent_level = 0;
        assert_eq!(
            simulate_fischl_request(talent).unwrap_err(),
            ErrorResponse::new(
                "TALENT_LEVEL_OUT_OF_RANGE",
                Some("skillTalentLevel"),
                "skill talent level must be between 1 and 15 (received 0)",
            )
        );

        let mut impossible_c0_talent = fischl_fixture_request();
        impossible_c0_talent.skill_talent_level = 11;
        assert_eq!(
            simulate_fischl_request(impossible_c0_talent).unwrap_err(),
            ErrorResponse::new(
                "UNSUPPORTED_TALENT_LEVEL_FOR_CONSTELLATION",
                Some("skillTalentLevel"),
                "skill talent level 11 is not reachable at Fischl C0; this slice supports levels 1 through 10",
            )
        );
    }

    #[test]
    fn fischl_response_preserves_source_and_trace_labels() {
        let response = simulate_fischl_request(fischl_fixture_request()).unwrap();

        assert_eq!(response.result.damage_sources.len(), 2);
        assert_eq!(
            response
                .result
                .damage_sources
                .iter()
                .map(|source| (source.source_key, source.element, source.hit_count))
                .collect::<Vec<_>>(),
            vec![
                ("fischl.skill.summon", "electro", 1),
                ("fischl.skill.ozAttack", "electro", 10),
            ]
        );
        assert_eq!(response.result.hits[0].source_key, "fischl.skill.summon");
        assert_eq!(response.result.hits[1].source_key, "fischl.skill.ozAttack");
        assert!(response
            .result
            .timeline
            .iter()
            .any(|entry| entry.kind == "summonTick" && entry.reference_type == "attack"));
        assert_eq!(response.result.coverage.status, "PARTIAL");
        assert_eq!(response.result.provenance.status, "ASSUMPTION");
    }
}
