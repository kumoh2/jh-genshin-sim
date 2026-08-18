# Combat mechanics checklist

Status refers to the current repository state, not merely whether a source
describes the mechanic.

Source abbreviations:

- KQM-D: [Damage Formula](https://library.keqingmains.com/combat-mechanics/damage/damage-formula)
- KQM-I: [Internal Cooldown](https://library.keqingmains.com/combat-mechanics/internal-cooldown)
- KQM-G: [Elemental Gauge Theory](https://library.keqingmains.com/evidence/combat-mechanics/elemental-effects/elemental-gauge-theory)
- KQM-F: [Frames](https://library.keqingmains.com/combat-mechanics/frames)
- KQM-E: [Energy](https://library.keqingmains.com/combat-mechanics/energy)
- KQM-S: [Snapshot & Dynamic](https://library.keqingmains.com/combat-mechanics/snapshot-and-dynamic)
- GCS: [gcsim snapshot `3647a07`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa)

| Mechanic | Source | Engine representation | Status | Test strategy |
|---|---|---|---|---|
| Integer frame time | KQM-F, GCS | `Frame(u32)` | Phase 1 implemented | arithmetic and boundary unit tests |
| Deterministic event order | GCS task/core; game order per case | `(frame, priority, EventId)` | Phase 1 implemented; semantic priorities `TODO_RESEARCH` | same-frame/sequence golden tests |
| Structured rotation | project requirement | `Rotation -> Vec<Action>` | Phase 1 implemented | order round-trip and execution tests |
| Action startup/hitmark/recovery | KQM-F, per-character data | sourced events in the typed timeline | Seven direct-damage actions compiled; Fischl interval/travel, Xiangling collision cadence, and other documented edges retain `ASSUMPTION`; general execution pending | per-action frame/hit-count fixtures |
| Cancel points | KQM-F, per-character data | cancel table by next action | Designed / data `TODO_RESEARCH` | chain timing matrix |
| Swap latency | KQM-F | configurable swap timing policy | `TODO_RESEARCH` / latency assumption required | nominal and latency-profile fixtures |
| ATK/DEF/HP/EM scaling | KQM-D | list of resolved base-damage terms | Phase 2 direct-hit operation implemented; build aggregation pending | hand-calculated single/mixed units |
| Damage bonus/reduction | KQM-D | direct formula factor and breakdown | Phase 2 direct-hit operation implemented; modifier registry pending | placement and invalid-factor tests |
| Expected crit | KQM-D | clamped expected-value factor | Phase 2 direct-hit operation implemented | clamp/boundary/property tests |
| Discrete crit procs | per item/character | future Monte Carlo/proc expectation | `UNSUPPORTED` V1 baseline | seeded/distribution tests later |
| Enemy defense | KQM-D | pure defense factor/breakdown | Phase 2 direct-hit operation implemented; preset data pending | level/reduction/ignore matrix |
| Enemy resistance | KQM-D | pure piecewise factor/breakdown | Phase 2 direct-hit operation implemented; element map/presets pending | negative/75% boundary matrix |
| ICD time/hit rules | KQM-I, GCS | `IcdRule` sequence/reset | Designed Phase 4 | standard time/third-hit tests |
| ICD tag sharing | KQM-I, GCS | `(target, owner, IcdTagId)` state | Designed | shared/independent fixtures |
| No ICD | KQM-I, GCS | bypass rule | Designed | repeated application test |
| Reaction damage ICD | KQM-I, KQM transformative, GCS | separate damage sequence | Designed | AoE cap/0.5 s fixtures |
| Numeric elemental aura | KQM-G, GCS | fixed-point `AuraState` | Designed Phase 4 | exact decay/consumption tests |
| 1U/2U/4U decay | KQM-G | rational lazy decay | Classic baseline `KNOWN`; implementation pending | frame-boundary fixtures |
| Aura refresh/decay ownership | KQM-G, GCS | component decay rule/source | `TODO_RESEARCH` edge cases | weak/strong refill fixtures |
| Multiple aura coexistence | KQM-G, KQM additive, GCS | multi-component aura map | Designed | EC/Quicken coexistence tests |
| Reaction priority | KQM simultaneous priority, GCS | sourced ordered resolver | Case-by-case `TODO_RESEARCH` | one golden per combination |
| Vaporize/Melt | KQM-D, KQM amplifying, KQM-G | amp factor + gauge consumption | Designed Phase 5 | forward/reverse fixtures |
| Aggravate/Spread/Quicken | KQM additive | aura state + additive base term | Designed Phase 5 | formula/duration/coexistence tests |
| Overload/Superconduct | KQM transformative, GCS | separate reaction damage/outcome | Designed Phase 5 | damage ICD/RES shred fixtures |
| Electro-Charged | KQM-G, KQM transformative, GCS | coexisting aura + tick state | `TODO_RESEARCH` modern edge cases | tick/owner/hitlag fixtures |
| Swirl | KQM transformative, GCS | propagation and separate damage | Designed; multi-target data pending | AoE limit/secondary reaction tests |
| Freeze/Shatter | KQM transformative, GCS | frozen aura/poise interaction | Designed | duration, pre-element Shatter order |
| Bloom/Hyperbloom/Burgeon/Burning | KQM-D, GCS | spawned core/tick reaction rules | Designed Phase 5 | ownership, delay, cap fixtures |
| Lunar reactions | GCS implementation | extensible `ReactionId` metadata | `TODO_RESEARCH` current evidence | gcsim + current KQM/game fixtures |
| Stellar-Conduct | GCS `v2.44.2` | extensible special reaction rule | `TODO_RESEARCH` | current-version differential fixture |
| Buff/debuff duration | KQM-S, per effect | modifier start/expiry | Designed Phase 6 | exact boundary/uptime tests |
| Stacks and refresh | per effect | explicit `RefreshRule` | Designed | rule matrix |
| Snapshot/dynamic/direct | KQM-S, GCS | stat and reaction policies | Seven static resolved-stat action slices implemented; dynamic modifiers and party buffs pending | per-action snapshots plus future cast/tick buff-change fixtures |
| Attack speed | GCS frame helper, per-action evidence | affected `FrameSpan` policy | Structure designed; formula `TODO_RESEARCH` | cap/rounding/segment tests |
| Hitlag | KQM-F, GCS | `HitlagEffect` + timer policy | Structure designed Phase 8 | extension matrix |
| Enemy poise impact on hitlag | KQM-F | enemy poise config | `TODO_RESEARCH` per hit/enemy | broken/unbroken fixtures |
| Particle spawn/travel/receive | KQM-E, GCS, per skill | three event moments + `Particle` | Designed Phase 7 | swap-during-travel fixture |
| Same/different/clear energy | KQM-E | conversion table | `KNOWN`; implementation pending | exact table tests |
| On/off-field energy | KQM-E | party-size field multiplier | `KNOWN`; implementation pending | four-member distribution test |
| Flat energy and ER | KQM-E | distinct `EnergyGain` variants | `KNOWN`; implementation pending | flat ignores ER test |
| Random normal-hit energy | KQM-E, GCS | future RNG/expectation policy | `UNSUPPORTED` expected V1 | seeded tests later |
| Cooldown and charges | KQM cooldowns, per action | expiry/charge state | Designed Phase 7 | ready/reset/reduction tests |
| Automatic wait | project requirement | typed wait + future-event lookahead | Designed Phase 3/7 | cooldown, energy, impossible cases |
| Static build aggregation | KQM-D, game data | immutable `InitialStats` | Designed Phase 2/9 | contribution-by-source tests |
| Five artifact validation | current game data required | `[ArtifactPiece; 5]` transport/domain validation | Structure designed; data `TODO_RESEARCH` | slot/main/substat matrix |
| Weapon/artifact/constellation procs | per item | common modifiers + behavior hook | Phase 9 pending | focused sourced fixtures |
| Damage/result breakdown | project requirement, GCS stats | canonical `SimulationResult`, hit formulas, owned damage/source aggregates, typed trace | Direct hit, Fischl C0 E/Oz, and four-member direct-damage party slices implemented | factor product, party/character/source invariants, DTO equality |
| IndexedDB persistence | Web platform | versioned application adapter | Phase 12 pending; outside Core | migration/reload/import tests |
| V3 rotation/party search | project requirement | providers outside Core | Architecture verified; out of V1 | same API/input hash tests |
| No-overlap N-party solver | weighted set packing model | separate solver over `PartyResult[]` | Architecture verified; out of V1 | greedy counterexample + exact solver fixtures |
