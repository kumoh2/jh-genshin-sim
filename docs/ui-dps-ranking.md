# DPS result and ranking UI

## Goal

The final primary result view is an immediately readable horizontal stacked
DPS chart. It combines the user's supplied chart reference with the roster and
candidate-selection strengths observed in Paimon+.

V1 uses the same component for a single manual simulation and saved-result
comparisons. V3 supplies many automatically generated candidates. The chart
does not know which provider produced a result.

After a valid simulation finishes, the chart appears in the main result region
without requiring a separate report/export screen. The headline DPS, duration,
and contribution bar are the default view; detailed tables remain one action
away.

## Visual hierarchy

Each ranked row contains:

1. four character cards in party order;
2. compact build identity: constellation, weapon, refinement, and artifact set;
3. one horizontal stacked bar split by source character;
4. segment labels when space permits;
5. large party DPS, percentage versus the best row, and rotation duration;
6. a compact structured-rotation summary;
7. warnings for assumptions, unsupported rules, invalid actions, or stale data;
8. a detail affordance for damage breakdown, reactions, energy, buffs, and the
   debug timeline.

The shared horizontal axis starts at zero and uses one maximum across visible
rows. Bars must not be normalized to equal lengths because that would hide the
actual DPS difference. Percentage-to-best is secondary text, not the scale.

## Metric definitions

```text
party_dps        = total_damage * 60 / duration_frames
character_dps    = character_damage * 60 / duration_frames
contribution     = character_damage / total_damage
relative_to_best = party_dps / max(valid party_dps in comparison set)
```

Rules:

- only valid results participate in ranking and the best-value denominator;
- invalid results remain inspectable in a separate failed-results section;
- character segments use one common rotation duration, so their DPS sum is
  party DPS when every damage instance has an owner;
- summons and off-field attacks are attributed to their owning character;
- reaction damage follows the engine's explicit ownership decision;
- genuinely unowned environmental/system damage is an explicit `System`
  segment, never silently assigned;
- displayed rounded numbers may differ by one unit, but raw segment damage plus
  system damage must equal raw total damage exactly within the engine's numeric
  policy;
- ties use a stable secondary key so identical inputs always render identically.

## Application-layer projection

`SimulationResult` remains the authoritative Core output. The application
layer creates a chart-specific read model without recalculating combat:

```rust
struct DpsComparison {
    metric: ComparisonMetric,
    best_value: f64,
    axis_max: f64,
    rows: Vec<DpsComparisonRow>,
}

struct DpsComparisonRow {
    rank: u32,
    result_id: ResultId,
    party: [BuildSummary; 4],
    rotation_id: RotationId,
    rotation_summary: Vec<ActionSummary>,
    total_damage: DamageAmount,
    duration_frames: Frame,
    dps: f64,
    relative_to_best: f64,
    segments: Vec<CharacterDpsSegment>,
    warnings: Vec<SimulationWarning>,
    input_hash: InputHash,
    versions: VersionStamp,
}

struct CharacterDpsSegment {
    owner: DamageOwner,
    damage: DamageAmount,
    dps: f64,
    contribution: f64,
}
```

`ComparisonMetric` initially exposes party DPS. Total damage and duration may
be alternate views, but changing the visual metric must never change the stored
simulation result.

## V1 and V3 behavior

| Mode | Input | Chart behavior |
|---|---|---|
| V1 current result | one manual `SimulationResult` | one full-width row plus detailed breakdown |
| V1 saved comparison | user-selected saved results | sort and compare a small set using identical enemy/config versions |
| V3 party ranking | provider-generated `PartyResult[]` | ranked, filterable, virtualized list |
| V3 no-overlap N-party | solver-selected party sets | group rows by solution and show combined DPS separately |

Results with different enemy, game/data/engine version, expected/Monte Carlo
mode, or simulation assumptions are not directly ranked unless the user
explicitly enables a clearly marked non-equivalent comparison.

## Interaction design

- Default sort: valid party DPS descending.
- Pin/compare: retain chosen rows while filters change.
- Filters: character inclusion/exclusion, saved party, reaction, warning level,
  supported-mechanics coverage, and result version.
- Row expansion: per-action/element/reaction breakdown, energy graph, buff
  uptime, automatic waits, and trace links.
- Rotation text is generated from structured actions; it is never the stored
  simulation input.
- A “why?” action jumps from a chart segment to its damage records and formula
  breakdowns.
- JSON export preserves full precision and provenance; image export is a view,
  not a canonical result.

## Responsive and accessible presentation

- Desktop/tablet landscape: party cards at left, chart and metrics at right.
- Narrow/mobile: cards and headline metrics first, stacked bar on the next line;
  rotation details collapse by default.
- iPad Safari and touch input must not depend on hover.
- Segment order follows party order. Colors derive from a stable
  character/element palette with disambiguation for same-element members, but
  labels/icons and an accessible data table carry the same information; color
  is never the only signal.
- Every bar and segment exposes an accessible name with character, damage, DPS,
  and contribution percentage.
- Reduced-motion mode disables animated resorting and bar transitions.

## Rendering boundary

The React component receives a validated `DpsComparison` DTO. It may calculate
layout coordinates and format numbers, but it must not calculate damage, DPS,
reaction ownership, or duration. An SVG-based horizontal chart is the initial
preference because it supports responsive geometry, crisp labels, accessible
DOM nodes, and deterministic image export. The final library choice remains a
Phase 11 implementation decision.

## Trust indicators

Every row makes these available without opening developer tools:

- game, data, and engine versions;
- expected-value or Monte Carlo mode and seed policy;
- enemy preset/settings;
- warnings and unsupported mechanics;
- input hash and trace availability;
- comparison equivalence status.

Heuristic team-builder scores are never displayed on the DPS axis. If a future
cheap filter score is exposed, it uses a separate label and visual scale.

## Acceptance tests

- rows sort by raw DPS with a deterministic tie-break;
- best valid row is exactly 100%, and all other valid percentages derive from
  the same best value;
- segment raw damage plus system damage equals total damage;
- segment DPS derives from the row's common duration;
- hidden/rounded labels do not alter bar geometry;
- invalid and non-equivalent results cannot silently enter the ranking;
- clicking a segment resolves the correct owner and damage records;
- keyboard, screen-reader, touch, and reduced-motion flows work;
- desktop, iPad, Android, and narrow-phone layouts remain readable;
- rendering the same DTO produces the same order, scale, and labels.
