# Simulation flow

## Current party simulation flow

`simulate_party` and the `simulatePartyRotation` WASM operation accept exactly
four unique members, one shared target, an initial active slot, an explicit
measurement end, and a structured rotation. The compiler keeps the supplied
order and assigns every action and hit to its owning slot.

```text
PartySimulationInput
  -> validate four unique characters, C0/talent limits, target, and duration
  -> read Action/Swap/Wait entries without reordering
  -> compile one of seven sourced character actions onto a shared frame axis
  -> schedule all owned hits in one deterministic EventEngine
  -> stop at the explicit measurement end
  -> aggregate party/character/source totals, expected DPS, max hit, and trace
  -> return hash, versions, coverage, provenance, warnings, and ordering rule
  -> versioned WASM DTO -> browser party result screen
```

Supported slices are Fischl E, Bennett Q, Xiangling Q, Sucrose E, Xingqiu E,
Nahida press E, and Zhongli Q. Inputs are resolved combat stats; the compiler
does not synthesize artifacts, weapons, buffs, reactions, energy, cooldowns,
ICD, aura, hitlag, or attack speed. Therefore this is a real deterministic
direct-damage party timeline, but it is not yet a complete in-game party DPS
model. Each source-pinned character action may run once. The current position
model assumes one stationary target, all planned hits landing, and zero added
swap latency; each assumption is returned in warnings and coverage.

## Standalone Fischl simulation flow

The first real-character call is `simulate_fischl_oz`. It accepts resolved
user stats and a fixed C0 Nightrider scenario rather than a user-supplied
multiplier.

```text
FischlOzInput
  -> validate C0 and reachable skill talent 1..10
  -> lookup pinned summon/Oz multipliers and frames
  -> calculate each unique expected direct hit
  -> schedule ActionStart, Oz status, SummonTick, Damage, and ActionEnd events
  -> run the deterministic event engine through frame 623
  -> aggregate 11 damage records into total, DPS, max hit, and source shares
  -> SimulationResult with input hash, versions, coverage, provenance, and trace
  -> versioned WASM response
  -> browser character result screen
```

The returned DPS is `total_damage * 60 / 623`; it is not calibrated to an
external team result. The 59-frame Oz interval is a gcsim `ASSUMPTION`, and
the fixed scenario uses gcsim's configurable 10-frame projectile-travel
default. Reactions, ICD/application, particles, energy, passives,
Hexerei, constellations, equipment effects, dynamic buffs, and party
interactions remain `UNSUPPORTED` in this standalone scenario.

## Direct Hit Lab flow

The deployed Phase 2 vertical slice is deliberately smaller than the future
end-to-end run below:

```mermaid
flowchart LR
    FORM[Editable user or synthetic inputs] --> DTO[Versioned WASM DTO]
    DTO --> VALIDATE[Core validation]
    VALIDATE --> CALC[Pure direct expected-hit formula]
    CALC --> BREAKDOWN[Typed factors, warnings, and provenance]
    BREAKDOWN --> UI[One-hit result; never DPS]
```

The adapter converts displayed percentages to ratios and maps DTOs. JavaScript
does not calculate damage. No action timing, elemental application, reaction,
real character data, duration, or DPS is inferred by this operation.

## End-to-end run

```mermaid
flowchart TD
    DTO[Versioned input DTO] --> VALIDATE[Schema and domain validation]
    VALIDATE --> COMPILE[Compile IDs and catalogs]
    COMPILE --> INITIAL[Build initial combat state]
    INITIAL --> ROT[Read next rotation action]
    ROT --> READY[Validate action readiness]
    READY --> QUEUE[Schedule action events]
    QUEUE --> EVENT[Pop deterministic event]
    EVENT --> RESOLVE[Resolve rule and side effects]
    RESOLVE --> EVENT
    EVENT --> RESULT[Aggregate result and trace]
```

1. Validate schema version, exactly four build references, unique party
   characters, artifact slots/stats, talents, enemy, and structured actions.
2. Resolve stable data keys into numeric runtime IDs. Reject missing or
   incompatible data versions.
3. Aggregate `InitialStats` and initialize HP, energy, cooldowns, target
   resistance, empty/innate auras, and active character.
4. Take rotation actions strictly in stored order.
5. Validate the next action. If cooldown/energy can become ready from known
   future events, insert a typed automatic wait; otherwise return an explained
   invalid result.
6. Schedule action start, hitmarks, action end, cooldown, energy drain,
   particles, summons, and other sourced effects.
7. Pop events by frame, priority, and event ID. Event handlers may schedule
   later events but cannot rewrite previous rotation actions.
8. Aggregate damage, energy, reaction counts, uptime, warnings, and timeline.
9. Return duration in frames and seconds, total damage, DPS, breakdowns, input
   hash, and version stamps.

## Action validation

```text
Next Rotation Action
  -> actor/active-character check
  -> animation/action-state check
  -> character-specific requirement check
  -> cooldown/charge check
  -> energy/resource check
  -> execute now | automatic wait | invalid result
```

An automatic wait record includes reason, start/end frame, number of frames,
blocking state, and the event that made the action ready. A failure includes
the same state plus why no future event can resolve it.

## One hit from start to final damage

The exact classic pipeline will be finalized with Phase 2–5 tests. The current
design transaction is:

```mermaid
flowchart TD
    HIT[AttackHit] --> STATS[Resolve snapshot/effective stats]
    STATS --> ICD[Evaluate ICD]
    ICD --> AURA[Decay and inspect aura]
    AURA --> REACT[Resolve reaction and gauge mutations]
    REACT --> FORMULA[Calculate direct/reaction formulas]
    FORMULA --> DAMAGE[Emit damage and breakdown]
    DAMAGE --> SIDE[Schedule hitlag, particles, procs]
```

Detailed steps:

1. Load the versioned `AttackDefinition` by `AttackId`.
2. Resolve its attacker, target, attack tag, element, strike type, scaling
   terms, hitlag metadata, and snapshot policy.
3. Use a stored stat snapshot or derive effective current stats.
4. Query `IcdRule` using group and `(target, owner, tag)` state.
5. If permitted, decay target aura to this frame and create an element
   application.
6. Evaluate only source-verified reaction priority rules.
7. Produce an atomic list of gauge changes and reaction outcomes.
8. Add an additive reaction term or amplifying factor to the direct hit as
   appropriate; create separate transformative damage events.
9. Resolve base terms, damage bonus/reduction, expected crit policy, enemy DEF,
   enemy RES, and final damage.
10. Emit typed damage, formula, ICD, reaction, and aura records.
11. Apply/schedule hitlag, energy, particle, buff, and proc consequences.

## Illustrative trace at frame 1024

Numbers below demonstrate trace shape only and are not game data.

```text
F1024 AttackHit attack=42 actor=1 target=0
F1024 Stats policy=Snapshot snapshot_frame=980
F1024 ICD tag=7 group=0 index=3 apply=true reason=HitSequence
F1024 Aura decay Hydro 1.600000U -> 1.590000U
F1024 Reaction Vaporize direction=Reverse consumption=0.500000U
F1024 Aura Hydro 1.590000U -> 1.090000U
F1024 Formula base=... bonus=... crit=... def=... res=... amp=...
F1024 Damage amount=... element=Pyro
```

Every line shares event/action/attack correlation IDs. Production UI may show
a compact summary; the full typed trace remains available for validation.

## Same-frame events

Phase 1 code links:

- [`Frame`](../crates/simulation-core/src/frame.rs)
- [`EventPriority`](../crates/simulation-core/src/event.rs)
- [`ScheduledEvent` and `EventQueue`](../crates/simulation-core/src/queue.rs)
- [`EventEngine::run_until`](../crates/simulation-core/src/engine.rs)
- [`TimelineEntry`](../crates/simulation-core/src/timeline.rs)

If two events share a frame, smaller explicit priority runs first; equal
priority uses insertion `EventId`. Combat priority constants are intentionally
not declared until their rules have evidence.

## Result finalization

```text
Damage records -> total / character / action / tag / element / reaction
Reaction records -> counts and reaction damage
Energy records -> gained / wasted / source / time history
Modifier intervals -> uptime and stacks
Action records -> duration, waits, failures
Timeline -> optional detailed trace
```

`DPS = total_damage * 60 / duration_frames`. Zero-duration input is invalid,
not infinity or zero by convention.
