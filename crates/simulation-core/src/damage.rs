//! Source-backed, non-reaction direct expected-damage calculation.
//!
//! This module deliberately starts from resolved user-provided stats. It does
//! not select character, talent, enemy, or reaction data and therefore cannot
//! be mistaken for a complete combat simulation.

use std::error::Error;
use std::fmt;

/// Primary reference for the implemented direct-damage factors.
pub const DIRECT_HIT_FORMULA_SOURCE_URL: &str =
    "https://library.keqingmains.com/combat-mechanics/damage/damage-formula";

/// Date on which the formula reference was last checked for this implementation.
pub const DIRECT_HIT_FORMULA_SOURCE_CHECKED_AT: &str = "2026-08-18";

const MAX_DEFENSE_REDUCTION: f64 = 0.9;

/// A resolved stat that contributes to one base-damage term.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScalingStat {
    Attack,
    Defense,
    MaxHealth,
    ElementalMastery,
}

/// One independently resolved contribution to base damage.
#[derive(Clone, Debug, PartialEq)]
pub struct BaseDamageTerm {
    pub scaling_stat: ScalingStat,
    pub stat_value: f64,
    pub multiplier: f64,
    pub base_damage_multiplier: f64,
}

/// A base term together with the value it contributed to the formula.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedBaseTerm {
    pub scaling_stat: ScalingStat,
    pub stat_value: f64,
    pub multiplier: f64,
    pub base_damage_multiplier: f64,
    pub contribution: f64,
}

/// Inputs for one non-reaction direct hit in expected-critical mode.
#[derive(Clone, Debug, PartialEq)]
pub struct DirectHitInput {
    pub attacker_level: u16,
    pub enemy_level: u16,
    pub base_terms: Vec<BaseDamageTerm>,
    pub additive_base_damage: f64,
    pub damage_bonus: f64,
    pub target_damage_reduction: f64,
    pub crit_rate: f64,
    pub crit_damage: f64,
    pub defense_reduction: f64,
    pub defense_ignore: f64,
    pub base_resistance: f64,
    pub resistance_reduction: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CritBreakdown {
    pub requested_rate: f64,
    pub effective_rate: f64,
    pub damage: f64,
    pub factor: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DefenseBreakdown {
    pub attacker_level: u16,
    pub enemy_level: u16,
    pub requested_reduction: f64,
    pub effective_reduction: f64,
    pub ignore: f64,
    pub factor: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResistanceBranch {
    Negative,
    Standard,
    High,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResistanceBreakdown {
    pub base_resistance: f64,
    pub reduction: f64,
    pub effective_resistance: f64,
    pub branch: ResistanceBranch,
    pub factor: f64,
}

/// Every multiplicative stage needed to explain the returned expected damage.
#[derive(Clone, Debug, PartialEq)]
pub struct FormulaBreakdown {
    pub base_terms: Vec<ResolvedBaseTerm>,
    pub base_damage_sum: f64,
    pub additive_base_damage: f64,
    pub damage_multiplier: f64,
    pub crit: CritBreakdown,
    pub defense: DefenseBreakdown,
    pub resistance: ResistanceBreakdown,
    pub final_damage: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DirectHitWarning {
    CritRateClamped { requested: f64, effective: f64 },
    DefenseReductionCapped { requested: f64, effective: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct DirectHitResult {
    pub breakdown: FormulaBreakdown,
    pub warnings: Vec<DirectHitWarning>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DirectHitError {
    EmptyBaseTerms,
    ZeroLevel {
        field: &'static str,
    },
    NonFinite {
        field: &'static str,
    },
    Negative {
        field: &'static str,
        value: f64,
    },
    NegativeDamageMultiplier {
        damage_bonus: f64,
        target_damage_reduction: f64,
    },
    InvalidDefenseDenominator {
        denominator: f64,
    },
    NonFiniteResult {
        stage: &'static str,
    },
}

impl fmt::Display for DirectHitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBaseTerms => formatter.write_str("at least one base damage term is required"),
            Self::ZeroLevel { field } => write!(formatter, "{field} must be greater than zero"),
            Self::NonFinite { field } => write!(formatter, "{field} must be finite"),
            Self::Negative { field, value } => {
                write!(formatter, "{field} must not be negative (received {value})")
            }
            Self::NegativeDamageMultiplier {
                damage_bonus,
                target_damage_reduction,
            } => write!(
                formatter,
                "damage multiplier cannot be negative (bonus {damage_bonus}, reduction {target_damage_reduction})"
            ),
            Self::InvalidDefenseDenominator { denominator } => write!(
                formatter,
                "defense inputs produced a non-positive denominator ({denominator})"
            ),
            Self::NonFiniteResult { stage } => {
                write!(formatter, "calculation produced a non-finite value at {stage}")
            }
        }
    }
}

impl Error for DirectHitError {}

/// Calculate one non-reaction direct hit using the KQM-documented factor order.
pub fn calculate_direct_expected_damage(
    input: &DirectHitInput,
) -> Result<DirectHitResult, DirectHitError> {
    if input.attacker_level == 0 {
        return Err(DirectHitError::ZeroLevel {
            field: "attacker_level",
        });
    }
    if input.enemy_level == 0 {
        return Err(DirectHitError::ZeroLevel {
            field: "enemy_level",
        });
    }
    if input.base_terms.is_empty() {
        return Err(DirectHitError::EmptyBaseTerms);
    }

    let mut resolved_terms = Vec::with_capacity(input.base_terms.len());
    let mut base_damage_sum = 0.0;
    for term in &input.base_terms {
        validate_non_negative(term.stat_value, "base_terms.stat_value")?;
        validate_non_negative(term.multiplier, "base_terms.multiplier")?;
        validate_non_negative(
            term.base_damage_multiplier,
            "base_terms.base_damage_multiplier",
        )?;

        let contribution = term.stat_value * term.multiplier * term.base_damage_multiplier;
        ensure_finite_result(contribution, "base term contribution")?;
        base_damage_sum += contribution;
        ensure_finite_result(base_damage_sum, "base damage sum")?;
        resolved_terms.push(ResolvedBaseTerm {
            scaling_stat: term.scaling_stat,
            stat_value: term.stat_value,
            multiplier: term.multiplier,
            base_damage_multiplier: term.base_damage_multiplier,
            contribution,
        });
    }

    validate_non_negative(input.additive_base_damage, "additive_base_damage")?;
    validate_finite(input.damage_bonus, "damage_bonus")?;
    validate_finite(input.target_damage_reduction, "target_damage_reduction")?;
    validate_finite(input.crit_rate, "crit_rate")?;
    validate_non_negative(input.crit_damage, "crit_damage")?;
    validate_non_negative(input.defense_reduction, "defense_reduction")?;
    validate_non_negative(input.defense_ignore, "defense_ignore")?;
    validate_finite(input.base_resistance, "base_resistance")?;
    validate_finite(input.resistance_reduction, "resistance_reduction")?;

    let base_with_additive = base_damage_sum + input.additive_base_damage;
    ensure_finite_result(base_with_additive, "base damage plus additive damage")?;

    let damage_multiplier = 1.0 + input.damage_bonus - input.target_damage_reduction;
    ensure_finite_result(damage_multiplier, "damage multiplier")?;
    if damage_multiplier < 0.0 {
        return Err(DirectHitError::NegativeDamageMultiplier {
            damage_bonus: input.damage_bonus,
            target_damage_reduction: input.target_damage_reduction,
        });
    }

    let mut warnings = Vec::new();
    let effective_crit_rate = input.crit_rate.clamp(0.0, 1.0);
    if effective_crit_rate != input.crit_rate {
        warnings.push(DirectHitWarning::CritRateClamped {
            requested: input.crit_rate,
            effective: effective_crit_rate,
        });
    }
    let crit_factor = 1.0 + effective_crit_rate * input.crit_damage;
    ensure_finite_result(crit_factor, "expected critical factor")?;

    let effective_defense_reduction = input.defense_reduction.min(MAX_DEFENSE_REDUCTION);
    if effective_defense_reduction != input.defense_reduction {
        warnings.push(DirectHitWarning::DefenseReductionCapped {
            requested: input.defense_reduction,
            effective: effective_defense_reduction,
        });
    }
    let attacker_level_term = f64::from(input.attacker_level) + 100.0;
    let enemy_level_term = f64::from(input.enemy_level) + 100.0;
    let defense_denominator = attacker_level_term
        + enemy_level_term * (1.0 - effective_defense_reduction) * (1.0 - input.defense_ignore);
    ensure_finite_result(defense_denominator, "defense denominator")?;
    if defense_denominator <= 0.0 {
        return Err(DirectHitError::InvalidDefenseDenominator {
            denominator: defense_denominator,
        });
    }
    let defense_factor = attacker_level_term / defense_denominator;
    ensure_finite_result(defense_factor, "defense factor")?;

    let effective_resistance = input.base_resistance - input.resistance_reduction;
    ensure_finite_result(effective_resistance, "effective resistance")?;
    let (resistance_branch, resistance_factor) = if effective_resistance < 0.0 {
        (ResistanceBranch::Negative, 1.0 - effective_resistance / 2.0)
    } else if effective_resistance < 0.75 {
        (ResistanceBranch::Standard, 1.0 - effective_resistance)
    } else {
        (
            ResistanceBranch::High,
            1.0 / (4.0 * effective_resistance + 1.0),
        )
    };
    ensure_finite_result(resistance_factor, "resistance factor")?;

    let final_damage =
        base_with_additive * damage_multiplier * crit_factor * defense_factor * resistance_factor;
    ensure_finite_result(final_damage, "final damage")?;

    Ok(DirectHitResult {
        breakdown: FormulaBreakdown {
            base_terms: resolved_terms,
            base_damage_sum,
            additive_base_damage: input.additive_base_damage,
            damage_multiplier,
            crit: CritBreakdown {
                requested_rate: input.crit_rate,
                effective_rate: effective_crit_rate,
                damage: input.crit_damage,
                factor: crit_factor,
            },
            defense: DefenseBreakdown {
                attacker_level: input.attacker_level,
                enemy_level: input.enemy_level,
                requested_reduction: input.defense_reduction,
                effective_reduction: effective_defense_reduction,
                ignore: input.defense_ignore,
                factor: defense_factor,
            },
            resistance: ResistanceBreakdown {
                base_resistance: input.base_resistance,
                reduction: input.resistance_reduction,
                effective_resistance,
                branch: resistance_branch,
                factor: resistance_factor,
            },
            final_damage,
        },
        warnings,
    })
}

fn validate_finite(value: f64, field: &'static str) -> Result<(), DirectHitError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(DirectHitError::NonFinite { field })
    }
}

fn validate_non_negative(value: f64, field: &'static str) -> Result<(), DirectHitError> {
    validate_finite(value, field)?;
    if value < 0.0 {
        Err(DirectHitError::Negative { field, value })
    } else {
        Ok(())
    }
}

fn ensure_finite_result(value: f64, stage: &'static str) -> Result<(), DirectHitError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(DirectHitError::NonFiniteResult { stage })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f64 = 1e-9;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= TOLERANCE,
            "expected {expected}, received {actual}"
        );
    }

    fn synthetic_fixture() -> DirectHitInput {
        DirectHitInput {
            attacker_level: 90,
            enemy_level: 90,
            base_terms: vec![BaseDamageTerm {
                scaling_stat: ScalingStat::Attack,
                stat_value: 2_000.0,
                multiplier: 2.0,
                base_damage_multiplier: 1.0,
            }],
            additive_base_damage: 0.0,
            damage_bonus: 0.5,
            target_damage_reduction: 0.0,
            crit_rate: 0.5,
            crit_damage: 1.0,
            defense_reduction: 0.0,
            defense_ignore: 0.0,
            base_resistance: 0.1,
            resistance_reduction: 0.0,
        }
    }

    #[test]
    fn synthetic_hand_fixture_equals_4050() {
        let result = calculate_direct_expected_damage(&synthetic_fixture()).unwrap();
        assert_close(result.breakdown.base_damage_sum, 4_000.0);
        assert_close(result.breakdown.damage_multiplier, 1.5);
        assert_close(result.breakdown.crit.factor, 1.5);
        assert_close(result.breakdown.defense.factor, 0.5);
        assert_close(result.breakdown.resistance.factor, 0.9);
        assert_close(result.breakdown.final_damage, 4_050.0);
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn mixed_scaling_terms_remain_separate_and_sum() {
        let mut input = synthetic_fixture();
        input.base_terms = vec![
            BaseDamageTerm {
                scaling_stat: ScalingStat::Attack,
                stat_value: 1_000.0,
                multiplier: 1.5,
                base_damage_multiplier: 1.0,
            },
            BaseDamageTerm {
                scaling_stat: ScalingStat::MaxHealth,
                stat_value: 20_000.0,
                multiplier: 0.05,
                base_damage_multiplier: 0.5,
            },
        ];
        let result = calculate_direct_expected_damage(&input).unwrap();
        assert_close(result.breakdown.base_terms[0].contribution, 1_500.0);
        assert_close(result.breakdown.base_terms[1].contribution, 500.0);
        assert_close(result.breakdown.base_damage_sum, 2_000.0);
    }

    #[test]
    fn crit_rate_is_clamped_at_both_boundaries() {
        let mut below = synthetic_fixture();
        below.crit_rate = -0.25;
        let below_result = calculate_direct_expected_damage(&below).unwrap();
        assert_close(below_result.breakdown.crit.factor, 1.0);
        assert_eq!(
            below_result.warnings,
            vec![DirectHitWarning::CritRateClamped {
                requested: -0.25,
                effective: 0.0,
            }]
        );

        let mut above = synthetic_fixture();
        above.crit_rate = 1.25;
        let above_result = calculate_direct_expected_damage(&above).unwrap();
        assert_close(above_result.breakdown.crit.factor, 2.0);
        assert_eq!(above_result.breakdown.crit.effective_rate, 1.0);
    }

    #[test]
    fn defense_reduction_is_capped_at_ninety_percent() {
        let mut input = synthetic_fixture();
        input.defense_reduction = 1.4;
        let result = calculate_direct_expected_damage(&input).unwrap();
        assert_close(result.breakdown.defense.effective_reduction, 0.9);
        assert_close(result.breakdown.defense.factor, 1.0 / 1.1);
        assert!(matches!(
            result.warnings.as_slice(),
            [DirectHitWarning::DefenseReductionCapped { .. }]
        ));
    }

    #[test]
    fn defense_ignore_remains_a_separate_uncapped_factor() {
        let mut input = synthetic_fixture();
        input.defense_reduction = 0.5;
        input.defense_ignore = 0.25;
        let result = calculate_direct_expected_damage(&input).unwrap();
        assert_close(result.breakdown.defense.factor, 1.0 / 1.375);

        input.defense_reduction = 0.0;
        input.defense_ignore = 1.25;
        let over_one = calculate_direct_expected_damage(&input).unwrap();
        assert_close(over_one.breakdown.defense.factor, 4.0 / 3.0);
        assert_close(over_one.breakdown.defense.ignore, 1.25);
    }

    #[test]
    fn resistance_uses_all_three_documented_branches() {
        let cases = [
            (-0.2, ResistanceBranch::Negative, 1.1),
            (0.0, ResistanceBranch::Standard, 1.0),
            (0.1, ResistanceBranch::Standard, 0.9),
            (0.75, ResistanceBranch::High, 0.25),
            (1.0, ResistanceBranch::High, 0.2),
        ];
        for (resistance, branch, expected_factor) in cases {
            let mut input = synthetic_fixture();
            input.base_resistance = resistance;
            let result = calculate_direct_expected_damage(&input).unwrap();
            assert_eq!(result.breakdown.resistance.branch, branch);
            assert_close(result.breakdown.resistance.factor, expected_factor);
        }
    }

    #[test]
    fn invalid_inputs_return_typed_errors() {
        let mut empty = synthetic_fixture();
        empty.base_terms.clear();
        assert_eq!(
            calculate_direct_expected_damage(&empty),
            Err(DirectHitError::EmptyBaseTerms)
        );

        let mut non_finite = synthetic_fixture();
        non_finite.damage_bonus = f64::NAN;
        assert_eq!(
            calculate_direct_expected_damage(&non_finite),
            Err(DirectHitError::NonFinite {
                field: "damage_bonus"
            })
        );

        let mut invalid_ignore = synthetic_fixture();
        invalid_ignore.defense_ignore = 2.0;
        assert!(matches!(
            calculate_direct_expected_damage(&invalid_ignore),
            Err(DirectHitError::InvalidDefenseDenominator { .. })
        ));
    }

    #[test]
    fn additive_placement_and_safe_monotonic_properties_hold() {
        let mut additive = synthetic_fixture();
        additive.base_terms[0].stat_value = 1_000.0;
        additive.base_terms[0].multiplier = 1.0;
        additive.additive_base_damage = 500.0;
        additive.damage_bonus = 0.0;
        additive.crit_rate = 0.0;
        additive.base_resistance = 0.0;
        let additive_result = calculate_direct_expected_damage(&additive).unwrap();
        assert_close(additive_result.breakdown.final_damage, 750.0);

        let mut input = synthetic_fixture();
        let base_damage = calculate_direct_expected_damage(&input)
            .unwrap()
            .breakdown
            .final_damage;
        input.damage_bonus += 0.25;
        let with_bonus = calculate_direct_expected_damage(&input)
            .unwrap()
            .breakdown
            .final_damage;
        assert!(with_bonus > base_damage);

        input = synthetic_fixture();
        input.defense_reduction = 0.5;
        let with_reduction = calculate_direct_expected_damage(&input)
            .unwrap()
            .breakdown
            .final_damage;
        assert!(with_reduction > base_damage);

        input = synthetic_fixture();
        input.base_resistance = -0.1;
        let with_lower_resistance = calculate_direct_expected_damage(&input)
            .unwrap()
            .breakdown
            .final_damage;
        assert!(with_lower_resistance > base_damage);
    }

    #[test]
    fn target_damage_reduction_is_subtracted_inside_the_damage_multiplier() {
        let mut input = synthetic_fixture();
        input.damage_bonus = 0.5;
        input.target_damage_reduction = 0.2;
        let result = calculate_direct_expected_damage(&input).unwrap();
        assert_close(result.breakdown.damage_multiplier, 1.3);
        assert_close(result.breakdown.final_damage, 3_510.0);

        input.damage_bonus = 0.0;
        input.target_damage_reduction = 1.1;
        assert_eq!(
            calculate_direct_expected_damage(&input),
            Err(DirectHitError::NegativeDamageMultiplier {
                damage_bonus: 0.0,
                target_damage_reduction: 1.1,
            })
        );
    }

    #[test]
    fn repeated_calculation_is_fully_deterministic() {
        let input = synthetic_fixture();
        let first = calculate_direct_expected_damage(&input).unwrap();
        let second = calculate_direct_expected_damage(&input).unwrap();
        assert_eq!(first, second);
    }
}
