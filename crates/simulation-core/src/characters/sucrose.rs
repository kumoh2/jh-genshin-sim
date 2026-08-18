use crate::damage::DIRECT_HIT_FORMULA_SOURCE_URL;
use crate::simulation::{DamageElement, KnowledgeStatus};

use super::{
    talent_value, CharacterActionPlan, CharacterMetadata, CharacterProvenanceMetadata,
    CharacterWarningKind, CharacterWarningMetadata, PlannedHit,
};

const DATA_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/sucrose/zz_sucrose.dm.go";
const ACTION_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/sucrose/skill.go";
const SOURCE_URLS: &[&str] = &[
    DATA_SOURCE_URL,
    ACTION_SOURCE_URL,
    DIRECT_HIT_FORMULA_SOURCE_URL,
];

const SKILL_MULTIPLIERS: [f64; 10] = [
    2.112, 2.2704, 2.4288, 2.64, 2.7984, 2.9568, 3.168, 3.3792, 3.5904, 3.8016,
];

pub(crate) const METADATA: CharacterMetadata = CharacterMetadata {
    provenance: CharacterProvenanceMetadata {
        status: KnowledgeStatus::Known,
        source_urls: SOURCE_URLS,
        note: "C0 Skill press direct damage uses the pinned F42 hit and F56 swap lockout. Swirl, A4, particles, and Hexerei are excluded; stats are already resolved.",
    },
    warning: Some(CharacterWarningMetadata {
        kind: CharacterWarningKind::TodoResearch,
        code: "sucrose-hexerei-excluded",
        message: "Sucrose Hexerei effects are excluded from this source-pinned direct Skill hit slice.",
    }),
};

pub(crate) fn action_plan(talent_level: u8) -> CharacterActionPlan {
    CharacterActionPlan::new(
        56,
        vec![PlannedHit::new(
            42,
            "sucrose.skill.press",
            DamageElement::Anemo,
            talent_value(&SKILL_MULTIPLIERS, talent_level),
        )],
        Vec::new(),
    )
}
