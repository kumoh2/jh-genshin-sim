//! Browser transport boundary for implemented `simulation-core` operations.
//!
//! The adapter owns schema validation, JavaScript serialization, and the UI's
//! percentage-to-ratio conversion. Damage formulas remain in
//! `simulation-core`.

use serde::{Deserialize, Serialize};
use simulation_core::{
    calculate_direct_expected_damage, BaseDamageTerm, DirectHitError, DirectHitInput,
    DirectHitResult, DirectHitWarning, ResistanceBranch, ScalingStat,
    DIRECT_HIT_FORMULA_SOURCE_CHECKED_AT, DIRECT_HIT_FORMULA_SOURCE_URL,
};
use wasm_bindgen::prelude::*;

const SCHEMA_VERSION: u16 = 1;
const MODE: &str = "directExpectedHit";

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

const fn transport_field_name(field: &'static str) -> &'static str {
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
        calculate_request, BaseTermRequest, DirectHitRequest, ErrorResponse, ScalingStatRequest,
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
}
