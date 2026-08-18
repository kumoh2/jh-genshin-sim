use crate::damage::DIRECT_HIT_FORMULA_SOURCE_URL;
use crate::simulation::{DamageElement, KnowledgeStatus};

use super::{
    talent_value, CharacterActionPlan, CharacterMetadata, CharacterProvenanceMetadata, PlannedHit,
};

const DATA_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/bennett/zz_bennett.dm.go";
const ACTION_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/bennett/burst.go";
const SOURCE_URLS: &[&str] = &[
    DATA_SOURCE_URL,
    ACTION_SOURCE_URL,
    DIRECT_HIT_FORMULA_SOURCE_URL,
];

const BURST_MULTIPLIERS: [f64; 10] = [
    2.328, 2.5026, 2.6772, 2.91, 3.0846, 3.2592, 3.492, 3.7248, 3.9576, 4.1904,
];

pub(crate) const METADATA: CharacterMetadata = CharacterMetadata {
    provenance: CharacterProvenanceMetadata {
        status: KnowledgeStatus::Known,
        source_urls: SOURCE_URLS,
        note: "C0 Fantastic Voyage direct damage uses the pinned F37 hit and F51 swap lockout. The F34 field buff/healing is not applied; total ATK is the already-resolved request value.",
    },
    warning: None,
};

pub(crate) fn action_plan(talent_level: u8) -> CharacterActionPlan {
    CharacterActionPlan::new(
        51,
        vec![PlannedHit::new(
            37,
            "bennett.burst.fantasticVoyage",
            DamageElement::Pyro,
            talent_value(&BURST_MULTIPLIERS, talent_level),
        )],
        Vec::new(),
    )
}
