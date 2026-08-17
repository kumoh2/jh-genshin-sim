# Paimon+ team-builder research

## Research snapshot

| Field | Value |
|---|---|
| Live page | [Paimon+ Team Builder](https://paimon.plus/ko/team-builder/) |
| Repository | [luisfun/paimon.plus](https://github.com/luisfun/paimon.plus) |
| Commit | [`cf834742aafc55bb989b6912dbbd1ee7a3c34338`](https://github.com/luisfun/paimon.plus/tree/cf834742aafc55bb989b6912dbbd1ee7a3c34338) |
| Commit date | 2026-08-14 |
| Checked at | 2026-08-18 |
| License | [AGPL-3.0](https://github.com/luisfun/paimon.plus/blob/cf834742aafc55bb989b6912dbbd1ee7a3c34338/LICENSE) |

Paimon+ is useful as a roster-selection and candidate-browsing UX reference.
It is **not** a frame simulation or a source of verified DPS numbers. Its team
builder ranks combinations with manually maintained role and synergy scores.
JH must never label such a heuristic score as simulated damage.

## Observed interaction model

The current page and source provide these useful concepts:

- select owned characters from a visual roster grid;
- maintain multiple named roster lists and restore them from browser storage;
- select up to three favorite characters that every candidate must contain;
- calculate combinations off the UI thread;
- group related candidates around three common characters, then reveal the
  fourth-character variants;
- pin a selected party and remove its members from the remaining search space;
- recompute candidates so users can assemble multiple non-overlapping parties;
- separate battle-oriented and exploration-oriented results.

Relevant source locations:

- [page composition](https://github.com/luisfun/paimon.plus/blob/cf834742aafc55bb989b6912dbbd1ee7a3c34338/src/components/team-builder/builder.svelte);
- [roster selection and local persistence](https://github.com/luisfun/paimon.plus/blob/cf834742aafc55bb989b6912dbbd1ee7a3c34338/src/components/team-builder-input.svelte);
- [candidate presentation](https://github.com/luisfun/paimon.plus/blob/cf834742aafc55bb989b6912dbbd1ee7a3c34338/src/components/team-builder/result.svelte);
- [combination and scoring worker](https://github.com/luisfun/paimon.plus/blob/cf834742aafc55bb989b6912dbbd1ee7a3c34338/src/components/team-builder/worker.ts);
- [manual role/synergy data](https://github.com/luisfun/paimon.plus/blob/cf834742aafc55bb989b6912dbbd1ee7a3c34338/src/.manual-update/team-builder-data.ts).

## What its score means

The worker assigns characters roles such as main, sub, support, and healer. It
adds manually curated compatibility scores for elements, groups, damage types,
stats, and named partners. It also prunes the roster per role before enumerating
four-character combinations.

This is a pragmatic recommendation heuristic, but it does not model:

- a structured rotation or action frames;
- cooldown and energy feasibility;
- hits, ICD, aura, reactions, snapshot, hitlag, or attack speed;
- actual builds, enemy DEF/RES, total damage, or rotation duration.

Therefore Paimon+ scores cannot be comparison fixtures for the JH combat
engine. At most, a future `CheapPartyFilter` may use independently designed,
clearly labeled heuristics before canonical simulation.

## JH design translation

| Paimon+ concept | JH decision |
|---|---|
| Owned-character grid | Adopt for roster management; store normalized records in IndexedDB |
| Favorite-character constraint | Adopt as optional search-provider input, outside Core |
| Background calculation | Adapt to a Web Worker pool running Rust/WASM simulations |
| Pin party and exclude members | Adopt as an interactive constraint for the no-overlap solver |
| Group three common members | Consider as a compact browsing mode for similar parties |
| Manual compatibility score | Reject as DPS; optional cheap filter must be explicitly labeled heuristic |
| `localStorage` persistence | Replace with versioned IndexedDB plus JSON export/import |
| Svelte/Astro implementation | Do not copy; JH retains React/TypeScript and an independent design |

## Connection to the DPS chart goal

Paimon+ answers “which candidate party should I inspect?” The JH result chart
must answer “how much verified simulated DPS did each candidate produce, which
character contributed it, how long did the rotation take, and why?”

The future path is:

```text
Roster and constraints
  -> Party/Rotation providers
  -> canonical Rust simulation
  -> validated SimulationResult[]
  -> ranking projection
  -> DPS comparison chart
```

The chart contract and visual requirements are defined in
[`docs/ui-dps-ranking.md`](../ui-dps-ranking.md).

## License boundary

Paimon+ is AGPL-3.0 while JH is MIT. This research records public behavior and
high-level UX concepts only. No Paimon+ source, styling, score table, or assets
are copied into JH. Any future proposal to reuse implementation code requires a
separate license decision before the change is made.
