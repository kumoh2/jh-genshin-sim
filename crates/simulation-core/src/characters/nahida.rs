use crate::damage::DIRECT_HIT_FORMULA_SOURCE_URL;
use crate::simulation::{DamageElement, KnowledgeStatus};

use super::{
    talent_value, CharacterActionPlan, CharacterMetadata, CharacterProvenanceMetadata, PlannedHit,
};

const DATA_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/nahida/zz_nahida.dm.go";
const ACTION_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc1e79d9bb5f7444de20dceaa/internal/characters/nahida/skill.go";
const SOURCE_URLS: &[&str] = &[
    DATA_SOURCE_URL,
    ACTION_SOURCE_URL,
    DIRECT_HIT_FORMULA_SOURCE_URL,
];

const SKILL_PRESS_MULTIPLIERS: [f64; 10] = [
    0.984, 1.0578, 1.1316, 1.23, 1.3038, 1.3776, 1.476, 1.5744, 1.6728, 1.7712,
];

pub(crate) const METADATA: CharacterMetadata = CharacterMetadata {
    provenance: CharacterProvenanceMetadata {
        status: KnowledgeStatus::Known,
        source_urls: SOURCE_URLS,
        note: "C0 All Schemes to Know press direct damage uses the pinned F13 hit and F25 swap lockout. Marking, Tri-Karma, reactions, particles, and burst effects are excluded.",
    },
    warning: None,
};

pub(crate) fn action_plan(talent_level: u8) -> CharacterActionPlan {
    CharacterActionPlan::new(
        25,
        vec![PlannedHit::new(
            13,
            "nahida.skill.press",
            DamageElement::Dendro,
            talent_value(&SKILL_PRESS_MULTIPLIERS, talent_level),
        )],
        Vec::new(),
    )
}
