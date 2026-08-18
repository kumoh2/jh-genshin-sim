use crate::damage::DIRECT_HIT_FORMULA_SOURCE_URL;
use crate::event::EventKind;
use crate::simulation::{DamageElement, KnowledgeStatus};

use super::{
    talent_value, CharacterActionPlan, CharacterMetadata, CharacterProvenanceMetadata,
    CharacterWarningKind, CharacterWarningMetadata, PlannedEvent, PlannedHit,
};

const DATA_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/xiangling/zz_xiangling.dm.go";
const ACTION_SOURCE_URL: &str = "https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/characters/xiangling/burst.go";
const SOURCE_URLS: &[&str] = &[
    DATA_SOURCE_URL,
    ACTION_SOURCE_URL,
    DIRECT_HIT_FORMULA_SOURCE_URL,
];

const INITIAL_1_MULTIPLIERS: [f64; 10] = [
    0.72, 0.774, 0.828, 0.9, 0.954, 1.008, 1.08, 1.152, 1.224, 1.296,
];
const INITIAL_2_MULTIPLIERS: [f64; 10] = [
    0.88, 0.946, 1.012, 1.1, 1.166, 1.232, 1.32, 1.408, 1.496, 1.584,
];
const INITIAL_3_MULTIPLIERS: [f64; 10] = [
    1.096, 1.1782, 1.2604, 1.37, 1.4522, 1.5344, 1.644, 1.7536, 1.8632, 1.9728,
];
const SPIN_MULTIPLIERS: [f64; 10] = [
    1.12, 1.204, 1.288, 1.4, 1.484, 1.568, 1.68, 1.792, 1.904, 2.016,
];

pub(crate) const METADATA: CharacterMetadata = CharacterMetadata {
    provenance: CharacterProvenanceMetadata {
        status: KnowledgeStatus::Assumption,
        source_urls: SOURCE_URLS,
        note: "C0 Pyronado multipliers and initial hitmarks are pinned. ASSUMPTION: the stationary-target model uses gcsim's approximate 73f spin cycle for nine spins from F56 through F640. Proper collision and the source animation-length TODO remain TODO_RESEARCH.",
    },
    warning: Some(CharacterWarningMetadata {
        kind: CharacterWarningKind::Assumption,
        code: "xiangling-pyronado-cadence",
        message: "ASSUMPTION: gcsim labels the 73-frame Pyronado cadence approximate; this stationary-target C0 slice uses nine spins at F56 through F640. Proper collision remains TODO_RESEARCH.",
    }),
};

pub(crate) fn action_plan(talent_level: u8) -> CharacterActionPlan {
    let mut hits = vec![
        PlannedHit::new(
            18,
            "xiangling.burst.initial1",
            DamageElement::Pyro,
            talent_value(&INITIAL_1_MULTIPLIERS, talent_level),
        ),
        PlannedHit::new(
            33,
            "xiangling.burst.initial2",
            DamageElement::Pyro,
            talent_value(&INITIAL_2_MULTIPLIERS, talent_level),
        ),
        PlannedHit::new(
            57,
            "xiangling.burst.initial3",
            DamageElement::Pyro,
            talent_value(&INITIAL_3_MULTIPLIERS, talent_level),
        ),
    ];
    for delay in (0..=600).step_by(73) {
        hits.push(PlannedHit::new(
            56 + delay,
            "xiangling.burst.pyronado",
            DamageElement::Pyro,
            talent_value(&SPIN_MULTIPLIERS, talent_level),
        ));
    }
    let events = (3..hits.len())
        .map(|hit_index| {
            PlannedEvent::for_attack(
                hits[hit_index].offset,
                EventKind::OffFieldAttack,
                hit_index,
            )
        })
        .collect();

    CharacterActionPlan::new(79, hits, events)
}
