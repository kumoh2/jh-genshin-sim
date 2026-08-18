# Architecture

## Goals and non-goals

V1 executes one user-supplied four-character team and one user-supplied
structured rotation. The Core calculates timing and combat consequences but
does not reorder logical actions.

V1 does **not** implement artifact optimization, party search, rotation search,
ranking, or a no-overlap solver. The architecture keeps those as callers of the
same simulation API.

## Dependency direction

```mermaid
flowchart TD
    UI[Browser UI; future React UI] --> APP[Application layer]
    APP --> WASM[WASM adapter]
    WASM --> API[Simulation API]
    API --> CORE[simulation-core]
    CORE --> RULES[Combat rules and compiled data]
    APP --> STORE[IndexedDB adapter]
```

Forbidden dependencies:

- `simulation-core -> React/TypeScript`;
- `simulation-core -> DOM/IndexedDB/Persistent Storage`;
- `simulation-core -> Web Worker`;
- combat rules -> UI strings or form state.

`simulation-core` is a pure Rust library usable by WASM, native CLI/tests,
Windows, and Linux.

## Proposed repository structure

```text
crates/
  simulation-core/     pure domain model, event engine, combat rules
    src/characters/    source-pinned character action slices
  simulation-data/     future loaders, schema validation, data compilation
  simulation-wasm/     serde/wasm-bindgen boundary for implemented operations
data/
  characters/
  weapons/
  artifacts/
  presets/
docs/
web/                    future React + TypeScript + Vite application
site/                   current framework-free party UI and advanced labs
tests/fixtures/         future cross-engine golden fixtures
```

`simulation-core` owns all formulas and domain validation. `simulation-wasm`
currently exposes direct-hit, standalone Fischl, and a four-member
source-pinned party operation. This narrow catalog does not imply full
character, build, reaction, or equipment coverage.

## Public boundary

Conceptual stable operation:

```rust
fn simulate(
    team: &Team,
    builds: &BuildCatalog,
    rotation: &Rotation,
    enemy: &EnemyConfig,
    config: &SimulationConfig,
) -> Result<SimulationResult, SimulationError>;
```

The WASM adapter validates/decodes versioned transport DTOs and compiles string
keys to numeric runtime IDs before entering the hot path. The Core has no
`manual` or `automatic` flag.

The implemented `simulate_party` call is the first narrow form of this public
boundary. It accepts the same `Team` and `Rotation` domain types that future
manual/search providers must produce. Character multiplier/frame data lives
under `simulation-core/src/characters/`, outside party orchestration.

## One-run ownership

One `simulate` call creates and owns:

- immutable compiled catalogs and initial stats;
- mutable `SimulationState`;
- a deterministic `EventQueue`;
- target aura/ICD state;
- optional typed trace collectors;
- a result accumulator.

No global mutable state exists. Catalog data may later be shared immutably via
`Arc`; run state is never shared. This makes the Core reentrant and lets a Web
Worker pool instantiate independent runs.

## Deterministic event engine

Phase 1 implements a queue ordered by:

```text
(Frame ascending, EventPriority ascending, EventId/insertion sequence ascending)
```

`EventPriority` is explicit but semantically neutral in Phase 1. Combat phases
must not acquire a priority until their same-frame ordering is sourced and
tested. The monotonic event ID provides a stable final tie-break and trace
correlation.

Long-lived timers are scheduled events when their exact expiry matters. Pure
derived values may be evaluated at the current frame. Gauge decay is planned
as lazy deterministic decay at each aura access, not a per-frame event.

## Events versus immediate resolution

| Operation | Scheduled event? | Reason |
|---|---|---|
| Action start/end, hitmark, swap | Yes | observable time points and ordering |
| Particle spawn/receive | Yes | travel and active-character changes |
| Buff/debuff apply/expire | Yes | exact boundary behavior |
| Summon/off-field tick | Yes | independent clock |
| Cooldown ready/charge restore | Yes or derived expiry | exact action validation |
| ICD decision for one hit | Immediate inside hit resolution | atomic with element application |
| Reaction selection and gauge mutation | Immediate transaction, emits outcomes | no externally visible half-mutated aura |
| Damage factors | Immediate pure calculation, emits `Damage` record | keep formula atomic and explainable |
| Aggregate totals | Immediate collector update | derived from emitted damage record |

Reaction outcomes that cause separate delayed damage or spawned objects create
new scheduled events.

## Combat-rule modules

Planned internal boundaries:

| Module | Responsibility |
|---|---|
| `frame` | integer time and checked arithmetic |
| `event`, `queue`, `engine` | deterministic scheduling only |
| `rotation` | structured actions; no parser strings in Core |
| `stats` | static aggregation and effective dynamic stats |
| `damage` | implemented pure non-reaction direct formula and breakdown; reaction placement pending |
| `combat::icd` | tag/group rules and per-owner/target state |
| `element::aura` | fixed-point gauge and decay |
| `reaction` | reaction selection, consumption, outcomes |
| `modifier` | buffs, debuffs, stacks, conditions, snapshot policies |
| `energy` | particles, flat energy, ER, drain |
| `cooldown` | charges, expiry, reduction, reset |
| `character` | common attacks and narrow special behavior interface |
| `result` | typed timeline, damage/energy/buff aggregations, warnings |

## Data plus behavior hybrid

Decision: ordinary mechanics are data; exceptional mechanics use registered
Rust behavior.

Alternatives:

- All JSON: easy data additions, but a universal DSL becomes opaque and
  eventually recreates a programming language.
- All Rust: type-safe, but frame/multiplier/provenance updates become code
  changes and invite duplicated mechanics.
- Chosen hybrid: validated data for parameters and common rules, narrow Rust
  hooks for unique state machines.

Behavior hooks cannot bypass damage/ICD/aura tracing. They return typed commands
or modifiers that the common engine executes.

## Explainability architecture

Core trace records are typed and numeric. Human-readable strings are produced
by the CLI/WASM/UI boundary. This reduces hot-path string formatting and makes
tests compare semantics instead of localized prose.

Every important decision carries a correlation chain:

```text
RotationActionId -> Action event -> AttackId -> ICD decision
                 -> Aura mutation -> ReactionId -> FormulaBreakdown
                 -> Damage record -> aggregate result
```

Debug trace can be disabled. Summary collectors remain enabled because they
are part of `SimulationResult`.

## Input providers and future search

```mermaid
flowchart TD
    TP[TeamProvider] --> CAND[Team + builds]
    RP[RotationProvider] --> ROT[Rotation]
    CAND --> SIM[simulate]
    ROT --> SIM
    SIM --> RES[SimulationResult]
    RES --> RANK[Ranker / solver]
```

V1 application implementations are `ManualTeamProvider` and
`ManualRotationProvider`. V3 may add `PartySearchProvider` and
`RotationSearchProvider`; none are dependencies of the Core.

### Rotation search

A search algorithm generates `Rotation` candidates and evaluates each with the
same `simulate` call. Beam search, branch-and-bound, local/genetic search, and
MCTS are orchestration strategies. They do not receive privileged Core APIs.

### Party search and ranking

Roster enumeration creates teams, asks a rotation provider for candidates, and
stores `PartyResult`. Cheap estimation and full simulation can be separate
evaluators, but final verification always uses the canonical Core.

A cheap estimator may prune candidates, but its score is not DPS. Only a valid
`SimulationResult` can enter a DPS axis or ranking. The application layer turns
results into the read-only comparison projection described in
[`ui-dps-ranking.md`](ui-dps-ranking.md).

### No-overlap N-party solver

The solver consumes already evaluated `PartyResult[]`. It is a weighted set
packing problem: select N four-character sets with no overlap and maximum total
DPS. Greedy selection is not guaranteed optimal. Branch-and-bound, ILP, or
another exact/controlled approximation lives in a separate crate/application
service.

## Parallelism

Future browser topology:

```mermaid
flowchart TD
    SEARCH[Search coordinator] --> Q[Simulation task queue]
    Q --> W1[Web Worker + WASM]
    Q --> W2[Web Worker + WASM]
    Q --> WN[Web Worker + WASM]
    W1 --> AGG[Result aggregator]
    W2 --> AGG
    WN --> AGG
```

Tasks contain immutable compiled input or versioned IDs. Workers own run state.
Results include input hashes so nondeterminism or stale data can be detected.
V1 does not build the pool.

## Architecture decisions

### ADR-001: integer frame clock

- Alternatives: `f64` seconds, fixed ticks, discrete events.
- Trade-off: events need explicit expiry/ordering but avoid floating-time drift.
- Chosen: `Frame(u32)`, 60 FPS, discrete queue.

### ADR-002: explicit stable tie-break

- Alternatives: container iteration order, enum order, insertion only.
- Trade-off: priorities require research and maintenance.
- Chosen: explicit numeric priority plus monotonic sequence; unknown priorities
  stay provisional.

### ADR-003: expected-value default

- Alternatives: one RNG run or Monte Carlo only.
- Trade-off: discrete crit/proc mechanics may not reduce to an expectation.
- Chosen: deterministic expected damage, warnings/unsupported states for
  non-linear procs, optional Monte Carlo policy later.

### ADR-004: fixed-point gauge, floating damage

- Gauge state must compare/deplete deterministically, so use fixed-point/rational
  decay. Damage formulas use `f64` with explicit tolerance because multipliers
  and output are continuous.

### ADR-005: build references, not party copies

- Parties hold four `BuildId` references. Editing a build updates all parties
  that reference it. Export/import resolves references through a versioned
  document.

### ADR-006: simulated metrics are distinct from heuristic scores

- Alternatives: expose a single generic party score, or treat compatibility
  heuristics as estimated DPS.
- Trade-off: separate types and labels add UI/API work but prevent misleading
  rankings.
- Chosen: `HeuristicCandidateScore` may exist only in search orchestration;
  `DpsComparison` accepts canonical, version-compatible simulation results.

## V3 architecture self-review

| Question | Result | Evidence |
|---|---|---|
| Can automatic rotation search be added without changing Core? | Yes | it produces the existing `Rotation` and calls `simulate` |
| Can automatic party search be added? | Yes | providers and ranking are application-level |
| Can a no-overlap solver be added? | Yes | consumes `PartyResult`, no combat dependency |
| Can browser simulations be parallelized? | Yes | no global mutable run state; WASM workers own instances |
| Can manual and search results differ because of API path? | Prevented by design | one canonical simulation entry point |
| Is result explanation preserved during high-volume search? | Yes, configurable | summaries always on; full trace can be requested for finalists |
