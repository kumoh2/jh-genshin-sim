# gcsim architecture research

## Research snapshot

| Field | Value |
|---|---|
| Repository | [genshinsim/gcsim](https://github.com/genshinsim/gcsim) |
| Tag observed | `v2.44.2` |
| Commit | [`3647a07a7cc3004bc1e79d9bb5f7444de20dceaa`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa) |
| Commit date | 2026-08-13 |
| Checked at | 2026-08-18 |
| License | [MIT](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/LICENSE) |

`KNOWN`: gcsim is a stochastic/Monte Carlo combat simulator. Its architecture
is reference material and this project keeps an independent Rust design. The
first Fischl slice does derive exact multiplier and frame tables from the pinned
snapshot, so the gcsim MIT notice is retained in
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md).

## Repository responsibility map

| gcsim area | Observed responsibility | JH engine consequence |
|---|---|---|
| [`pkg/simulator`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/simulator) | Parses a configuration, distributes seeded runs to workers, aggregates results | Search/parallel orchestration stays outside `simulation-core` |
| [`pkg/simulation`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/simulation) | Builds one simulation and drives the action state machine | One Rust `Simulation` owns one mutable run; public API remains stateless |
| [`pkg/core`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core) | Frame, RNG, player, combat, tasks, events, statuses, logging | Split deterministic scheduling from combat rules and optional randomness |
| [`pkg/core/task`](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core/task/task.go) | Min-heap by execution frame, then insertion ID | Rust queue key is `(frame, priority, sequence)` |
| [`pkg/core/player`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core/player) | Active character, actions, animation, swap, stamina, character state | Rotation validation and action timing are separate from queue mechanics |
| [`pkg/core/combat`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core/combat) | Queues attacks, snapshots, routes attacks to targets | A typed `AttackHit` enters a pure combat-resolution pipeline |
| [`pkg/enemy`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/enemy) | Target ICD, reaction dispatch, damage, hitlag, DEF/RES | Target owns aura and target-scoped ICD state; calculation emits a breakdown |
| [`pkg/reactable`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/reactable) | Gauge durability, decay, coexistence, reaction-specific handlers | Reactions are strategy/rule modules over a shared `AuraState` |
| [`pkg/core/attacks`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core/attacks) | Attack tags, strike types, ICD tags/groups and sequences | Runtime IDs are integers; rules are data-selected per hit |
| `internal/characters`, `internal/weapons`, `internal/artifacts` | Common framework plus implementation-specific Go behavior | Use hybrid common data + Rust behavior, not an all-JSON DSL |
| [`internal/frames`](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/frames/frames.go) | Cancel-frame tables and attack-speed adjustment helper | Store action segments explicitly and mark which segments can scale |
| [`pkg/stats`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/stats), [`pkg/agg`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/agg) | Per-run event collection and multi-run aggregation | Keep typed per-run result separate from future statistical aggregation |

## Single-run control flow

[`pkg/simulation/run.go`](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/simulation/run.go)
implements a state machine:

1. Initialize the team and advance a frame.
2. Ask the evaluator for the next action.
3. Validate that the action and player are ready.
4. Advance one frame at a time while not ready.
5. Execute the action without changing the evaluator's logical order.
6. Advance until the next action can be queued.
7. On each frame, increment the frame, tick the Core, evaluate energy/hurt
   hooks, emit tick events, and test exit conditions.
8. Calculate DPS as `total_damage * 60 / duration_frames`.

`KNOWN`: the evaluator may introduce an implicit swap. JH V1 instead represents
swaps explicitly during application-layer compilation. The Core receives the
canonical structured sequence and never silently changes it.

## Frame and same-frame ordering

[`Core.Tick`](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core/core.go)
runs combat, constructs, player, then core tasks. The task heap orders by target
frame and insertion ID. Character and enemy queues have additional precedence,
and the source comments acknowledge that implementations may depend on it.

Design translation:

```text
gcsim frame + handler order + insertion ID
    -> Frame + EventPriority + monotonic EventId
    -> deterministic pop order
    -> golden test for every verified same-frame rule
```

`TODO_RESEARCH`: gcsim ordering is an implementation reference, not proof of
the game's universal ordering. JH priorities remain provisional until a KQM,
gcsim comparison, or controlled in-game fixture validates each interaction.

## Attack representation and processing

[`AttackInfo`](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core/info/combat.go)
contains the actor, ability, attack tag, ICD tag/group, element, gauge
durability, multiplier, strike type, stat-scaling switches, defense ignore,
amplifying/additive flags, and hitlag metadata. `AttackEvent` adds the snapshot,
source frame, callbacks, and reaction state.

[`Enemy.HandleAttack`](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/enemy/attack.go)
observably performs these broad stages:

1. Apply group/tag damage limits and pre-damage modifiers.
2. Check Shatter/frozen interactions.
3. If gauge is non-zero, evaluate element-application ICD.
4. Dispatch reactions and change aura durability.
5. Calculate direct damage from snapshot stats, DEF, RES, crit, and reaction
   modifiers.
6. Apply hitlag and particle/drop side effects.
7. Queue damage and, if no reaction consumed the trigger, attach/refill aura.
8. Emit detailed logs and collection events.

JH will not merge these into one opaque function. Each stage returns typed
decisions and formula factors for the debug trace.

## ICD model

[`pkg/target/icd.go`](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/target/icd.go)
stores counters/timers per target, character, and ICD tag. The ICD group selects
the reset time and an application/damage attenuation sequence. `ICDTagNone`
bypasses application ICD.

This directly supports separate concepts:

- `IcdTag`: which attacks share state;
- `IcdGroup`: which timing/hit sequence rule is used;
- `IcdState`: current window and sequence index, scoped to owner and target;
- distinct element-application and reaction-damage sequences.

## Aura and reaction model

[`pkg/reactable/reactable.go`](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/reactable/reactable.go)
stores numeric durability and decay rates, not booleans. Separate reaction files
implement Melt, Vaporize, Electro-Charged, Bloom, Catalyze, Swirl, and others.
The researched snapshot also contains Lunar-Charged, Lunar-Bloom,
Lunar-Crystallize, and Stellar-Conduct modules.

`KNOWN`: these newer modules prove that a frozen enum taxonomy ages badly.
JH uses stable `ReactionId`/metadata plus category traits; new reactions can be
added without changing the event queue.

`TODO_RESEARCH`: validate current game-version rules and KQM evidence for each
new reaction before enabling it. Presence in gcsim is evidence of an
implementation, not sufficient provenance by itself.

## Snapshot, hitlag, attack speed, and energy

- Snapshots are generated into `AttackEvent.Snapshot`; damage reads the stored
  stats. Dynamic effects generate or modify the relevant state at hit time.
- Character/enemy hitlag computes `ceil(duration * (1 - factor))` and extends
  only modifiers marked as affected by hitlag. Deployables are treated
  separately.
- gcsim's current `AtkSpdAdjust` caps input at 60% and applies a diminishing
  adjustment after 10%; action tables decide which frame segment is passed to
  it. This is an implementation reference, not yet a JH game-law constant.
- Particles are scheduled with an element, count, source, and delay, then
  distributed to the team. Flat energy is separate from particle energy.

## Character implementation strategy

The repository combines generated/common data with per-character behavior
files (`attack.go`, `skill.go`, `burst.go`, `cons.go`, etc.). That is preferable
to forcing every unique mechanic into JSON.

Chosen JH approach:

1. Data files hold stable stats, multipliers, frames, attacks, provenance, and
   version metadata.
2. Common Rust rules handle ordinary attacks, modifiers, summons, ICD, and
   energy.
3. A narrow behavior interface handles mechanics that cannot be expressed
   faithfully as data.
4. Character registration occurs in a catalog layer, never by editing the
   event queue or damage formula.

## Adopt, adapt, reject

| Decision | Result |
|---|---|
| Frame integer clock | Adopt: `Frame(u32)`, 60 FPS |
| Stable task tie-break | Adapt: add explicit priority before insertion sequence |
| Monte Carlo as primary | Reject for V1: deterministic expected value is default; RNG is an optional policy later |
| Global mutable simulator | Adapt: state exists only inside one `simulate` call |
| Implicit action-string evaluator | Reject: compile a structured `Rotation`; preserve order |
| Numeric aura durability | Adopt, with deterministic fixed-point/rational decay design |
| Hybrid character behaviors | Adopt behind a narrow catalog/behavior boundary |
| Extensive logs and collectors | Adopt as typed trace and result breakdown, render strings at boundaries |
