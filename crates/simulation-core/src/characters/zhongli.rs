use crate::damage::DIRECT_HIT_FORMULA_SOURCE_URL;
use crate::simulation::{DamageElement, KnowledgeStatus};

use super::{
    talent_value, CharacterActionPlan, CharacterMetadata, CharacterProvenanceMetadata, PlannedHit,
};

const DATA_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/zhongli/zz_zhongli.dm.go";
const ACTION_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/zhongli/burst.go";
const A4_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/zhongli/asc.go";
const SOURCE_URLS: &[&str] = &[
    DATA_SOURCE_URL,
    ACTION_SOURCE_URL,
    A4_SOURCE_URL,
    DIRECT_HIT_FORMULA_SOURCE_URL,
];

const BURST_MULTIPLIERS: [f64; 10] = [
    4.0108, 4.4444, 4.878, 5.42, 5.9078, 6.3956, 7.046, 7.6964, 8.3468, 8.9972,
];

pub(crate) const A4_REQUIRED_LEVEL: u16 = 70;

pub(crate) const METADATA: CharacterMetadata = CharacterMetadata {
    provenance: CharacterProvenanceMetadata {
        status: KnowledgeStatus::Known,
        source_urls: SOURCE_URLS,
        note: "C0 Planet Befall uses the pinned F101 hit, F138 swap lockout, ATK multiplier, and A4 additive 33% Max HP. Level below 70 is rejected because ascension is not a separate input.",
    },
    warning: None,
};

pub(crate) fn action_plan(talent_level: u8) -> CharacterActionPlan {
    CharacterActionPlan::new(
        138,
        vec![PlannedHit::new(
            101,
            "zhongli.burst.planetBefall",
            DamageElement::Geo,
            talent_value(&BURST_MULTIPLIERS, talent_level),
        )
        .with_additive_health_ratio(0.33)],
        Vec::new(),
    )
}
