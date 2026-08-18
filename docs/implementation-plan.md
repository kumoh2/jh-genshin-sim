# Implementation plan

Each phase follows: research update -> decision review -> implementation ->
unit tests -> integration tests -> documentation update. A phase may expose
types for later work but must not return fabricated combat results.

## Phase 0 — Research and architecture

- **Goal:** establish sources, uncertainty policy, module boundaries, and V3
  extension constraints before combat code.
- **Implementation:** research documents, architecture, data model, flow,
  checklist, testing strategy, root `AGENTS.md`.
- **Tests:** document link/source review and architecture self-review.
- **Acceptance:** every requested document exists; every uncertain rule is
  labeled; gcsim license and snapshot are recorded.
- **Known limitations:** research is a snapshot; character data and modern
  special reactions remain incomplete.

## Phase 1 — Core types and deterministic event engine

- **Goal:** establish integer time, numeric identities, stable event ordering,
  typed trace, and structured rotation actions.
- **Implementation:** `Frame`, ID newtypes, `DomainEvent`, min-heap queue ordered
  by frame/priority/sequence, `EventEngine`, timeline, rotation model.
- **Tests:** frame arithmetic, same-frame priority/sequence order, past-event
  rejection, events scheduled during handlers, identical-run trace equality.
- **Acceptance:** pure std Rust crate; no browser dependency; deterministic
  output for identical schedules; no combat-priority guesses.
- **Known limitations:** no stats/damage/rotation execution; semantic event
  priorities are not yet assigned.

## Phase 2 — Character stats, enemy, and basic damage

- **Status:** the direct-hit formula, seven pinned character-action slices, and
  a four-member direct-damage party slice are implemented; full build
  aggregation and broader catalogs remain pending.
- **Goal:** calculate non-reaction direct expected damage with full breakdown.
- **Implemented slice:** user-resolved ATK/DEF/Max HP/EM scaling terms, additive
  base damage, expected crit, DEF/RES, typed warnings/errors, provenance, and
  `FormulaBreakdown`. Inputs are synthetic or user-provided, never silently
  selected game data.
- **Implemented character slices:** gcsim v2.44.2 Fischl E, Bennett Q,
  Xiangling Q, Sucrose E, Xingqiu E, Nahida press E, and Zhongli Q direct
  damage from user-resolved snapshots. Character passives are included only
  where the slice explicitly names and validates them.
- **Remaining implementation:** static/dynamic stat blocks and versioned enemy,
  weapon, artifact, and broader character data compilation.
- **Tests:** KQM formula unit matrix, resistance branch boundaries, defense
  reduction/ignore, monotonic property tests.
- **Acceptance:** one synthetic hit matches hand/KQM fixtures within documented
  tolerance and explains every factor.
- **Known limitations:** no elemental application, reactions, dynamic party
  buffs, equipment, energy/cooldown validation, or discrete crit procs.

## Phase 3 — Frame/action/rotation execution

- **Status:** a canonical four-member compiler preserves explicit action,
  swap, and wait order in one shared typed timeline. Seven sourced actions are
  supported; automatic waits and general action catalogs remain pending.
- **Goal:** execute the exact structured action order and produce real start,
  hitmark, cancel, swap, and completion frames.
- **Implementation:** action definitions/segments, active-character state,
  readiness validation, explicit swaps/waits, automatic cooldown waits,
  invalid-rotation diagnostics.
- **Tests:** action-chain timing, cancel tables, explicit order preservation,
  impossible active-character actions, wait logging.
- **Acceptance:** a four-character rotation produces a reproducible timeline,
  owned damage records, and same-frame order without reordering actions.
- **Known limitations:** sourced real-character coverage is a small vertical
  slice; hitlag/speed are structural placeholders.

## Phase 4 — ICD, elemental aura, and gauge

- **Goal:** decide whether each hit applies element and maintain decaying,
  coexisting numeric auras.
- **Implementation:** `IcdRule/Key/State`, fixed-point gauge, rational lazy
  decay, application transaction, provenance-linked rules.
- **Tests:** standard/no/special ICD, per-target/owner/tag scope, 1U/2U/4U
  decay, refresh, coexistence, exact boundaries.
- **Acceptance:** trace explains applied/not-applied decisions and every
  before/after gauge amount.
- **Known limitations:** only verified classic aura combinations are enabled;
  unknown coexistence fails explicitly.

## Phase 5 — Reaction engine

- **Goal:** support verified classic amplifying, additive, and transformative
  reactions without coupling them to character code.
- **Implementation:** reaction metadata/categories, direction/consumption,
  formula placement, separate reaction damage events, spawned Bloom objects.
- **Tests:** forward/reverse Vape/Melt, Quicken/Aggravate/Spread, Overload, EC,
  Superconduct, Swirl, Shatter, Bloom family; reaction damage ICD.
- **Acceptance:** counts, gauge changes, formula factors, and damage compare to
  KQM and gcsim fixtures.
- **Known limitations:** modern Lunar/Stellar mechanics remain disabled until
  current evidence and fixtures exist.

## Phase 6 — Buffs, debuffs, and snapshot

- **Goal:** make static/dynamic/direct modifiers and talent snapshots explicit.
- **Implementation:** modifier registry, targets, conditions, stacks, refresh,
  expiry, stat snapshots, direct damage modifiers, reaction stat policies.
- **Tests:** exact expiry, stacking/refresh variants, snapshot vs dynamic ticks,
  dynamic reaction EM, resistance/defense debuffs.
- **Acceptance:** trace identifies every contributing/rejected modifier and
  snapshot frame.
- **Known limitations:** behavior coverage is limited to vertical-slice
  characters and equipment.

## Phase 7 — Energy and cooldown

- **Goal:** validate burst/skill availability and model particles, receipt,
  charges, reductions, resets, and impossible waits.
- **Implementation:** particle spawn/receive, relation/field/ER conversion,
  flat energy, drain frames, cooldown/charge state, future-event lookahead.
- **Tests:** same/different/clear energy, on/off field, swap during travel,
  charge restoration, CDR snapshot, reset, finite/impossible automatic waits.
- **Acceptance:** energy history and failures explain sources, gained/wasted
  values, and missing resources.
- **Known limitations:** enemy threshold drops and random normal-hit energy may
  remain unsupported in expected mode.

## Phase 8 — Hitlag and attack speed

- **Goal:** apply sourced hit-specific pauses and segment-specific speed rules.
- **Implementation:** timer-class hitlag policies, poise-dependent metadata,
  affected/unaffected animation spans, sourced cap/rounding policies.
- **Tests:** ceiling/rounding, timer extension matrix, deployable independence,
  aura vs EC tick timing, speed cap/affected-span fixtures.
- **Acceptance:** same rotation shows an explainable timing delta with hitlag/
  speed toggles and matches source fixtures.
- **Known limitations:** unsupported actions retain explicit warnings rather
  than using a global approximation.

## Phase 9 — Weapons, artifacts, constellations, and vertical slice

- **Goal:** compile real builds and prove common plus special behavior paths.
- **Implementation:** versioned data schemas, five-piece artifact validation,
  presets, static/proc effects, narrow behavior registry.
- **Tests:** legal slot/main/substats, roll aggregation, refinement,
  constellation gates, proc/snapshot/ICD character fixtures.
- **Acceptance:** selected characters cover off-field, snapshot, standard/no
  ICD, reactions, and attack-speed mechanics.
- **Known limitations:** not all characters/equipment; coverage matrix is
  published and missing data is never guessed.

## Phase 10 — WASM API

- **Status:** versioned WASM operations are implemented for direct-hit,
  Fischl C0 E/Oz, and the canonical four-member direct-damage rotation slice.
- **Goal:** expose the canonical simulation call safely to browsers.
- **Implementation:** `simulation-wasm`, versioned serde DTOs, validation error
  mapping, compact/full trace options, reproducible input hash.
- **Tests:** native/WASM same fixture equality, invalid schema/data versions,
  representative browser smoke tests.
- **Acceptance:** WASM returns the same result as native Core for identical
  expected-value input.
- **Known limitations:** single-threaded V1 call; no Worker pool.

## Phase 11 — React UI

- **Status:** a framework-free four-slot party screen exercises the canonical
  WASM/Core rotation slice, and retains Fischl and Direct Hit advanced labs.
  The full React build/equipment application described below remains pending.
- **Goal:** provide functional team/build/artifact/rotation/enemy/result screens.
- **Implementation:** React + TypeScript + Vite; action add/delete/reorder;
  contribution/breakdown/timeline views; an SVG horizontal stacked DPS chart;
  combat and DPS values supplied by WASM; application projections only sort,
  compare, format, and lay out canonical results.
- **Tests:** component validation, chart aggregation/sort/scale invariants,
  end-to-end manual rotation, accessibility and target-browser smoke matrix.
- **Acceptance:** exactly four characters and five artifacts each can be
  configured and simulated; completion immediately shows party DPS, duration,
  four source-character segments, and drill-down in the main result region; no
  damage formula exists in TypeScript.
- **Known limitations:** function-first styling and vertical-slice catalog.

## Phase 12 — IndexedDB persistence

- **Goal:** autosave normalized inputs and restore the last session.
- **Implementation:** versioned stores/migrations, debounced autosave,
  persistent-storage request, JSON export/import.
- **Tests:** reload/restore, migration, bad import rollback, reference integrity,
  browser storage denial/deletion messaging.
- **Acceptance:** normal reload/browser restart restores last state; schema
  upgrades do not silently discard builds.
- **Known limitations:** site-data deletion remains possible and is disclosed.

## Phase 13 — gcsim comparison and regression hardening

- **Goal:** quantify correctness beyond final DPS.
- **Implementation:** shared fixture translation, differential report, tolerance
  policy, golden baselines, benchmark suite.
- **Tests:** frames, hits, applications, reactions, energy, uptime, per-action/
  character damage, total/DPS across vertical-slice teams.
- **Acceptance:** every variance has a classified cause, source, and decision;
  no unexplained correction constants; only version-compatible valid results
  can enter the final comparison chart.
- **Known limitations:** gcsim itself is a model and may differ from game
  behavior; controlled game evidence outranks either simulator.

## V1 completion gate

V1 is complete only when Phase 0–13 acceptance criteria relevant to the stated
V1 scope pass, the browser target matrix is exercised, and the supported-
mechanics/character coverage table is visible to users. Architectural structs
without verified behavior do not count as feature completion.
