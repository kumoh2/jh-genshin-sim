use crate::damage::DIRECT_HIT_FORMULA_SOURCE_URL;
use crate::simulation::{DamageElement, KnowledgeStatus};

use super::{
    talent_value, CharacterActionPlan, CharacterMetadata, CharacterProvenanceMetadata, PlannedHit,
};

const DATA_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/xingqiu/zz_xingqiu.dm.go";
const ACTION_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/xingqiu/skill.go";
const SOURCE_URLS: &[&str] = &[
    DATA_SOURCE_URL,
    ACTION_SOURCE_URL,
    DIRECT_HIT_FORMULA_SOURCE_URL,
];

const SKILL_1_MULTIPLIERS: [f64; 10] = [
    1.68, 1.806, 1.932, 2.1, 2.226, 2.352, 2.52, 2.688, 2.856, 3.024,
];
const SKILL_2_MULTIPLIERS: [f64; 10] = [
    1.912, 2.0554, 2.1988, 2.39, 2.5334, 2.6768, 2.868, 3.0592, 3.2504, 3.4416,
];

pub(crate) const METADATA: CharacterMetadata = CharacterMetadata {
    provenance: CharacterProvenanceMetadata {
        status: KnowledgeStatus::Known,
        source_urls: SOURCE_URLS,
        note: "C0 Fatal Rainscreen direct damage uses pinned F12/F31 hits and F67 lockout. Orbitals, particles, burst state, and constellation effects are excluded.",
    },
    warning: None,
};

pub(crate) fn action_plan(talent_level: u8) -> CharacterActionPlan {
    CharacterActionPlan::new(
        67,
        vec![
            PlannedHit::new(
                12,
                "xingqiu.skill.hit1",
                DamageElement::Hydro,
                talent_value(&SKILL_1_MULTIPLIERS, talent_level),
            ),
            PlannedHit::new(
                31,
                "xingqiu.skill.hit2",
                DamageElement::Hydro,
                talent_value(&SKILL_2_MULTIPLIERS, talent_level),
            ),
        ],
        Vec::new(),
    )
}
