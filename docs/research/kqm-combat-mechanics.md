# KQM combat-mechanics research

## Source policy

Checked on 2026-08-18. KQM pages mix maintained reference pages with old
Evidence Vault findings. Every implemented datum must preserve the source URL,
retrieval date, and when available the page's original test version.

| Topic | Primary source | Freshness handling |
|---|---|---|
| Damage formula | [KQM Damage Formula](https://library.keqingmains.com/combat-mechanics/damage/damage-formula) | `KNOWN`; verify when game formulas change |
| ICD | [KQM Internal Cooldown](https://library.keqingmains.com/combat-mechanics/internal-cooldown) | `KNOWN` for the described framework; per-attack rules still need data |
| Gauge theory | [KQM Elemental Gauge Theory](https://library.keqingmains.com/evidence/combat-mechanics/elemental-effects/elemental-gauge-theory) | Core evidence dates back to versions 1.1–1.3; use as baseline and revalidate edge cases |
| Amplifying reactions | [KQM Amplifying Reactions](https://library.keqingmains.com/combat-mechanics/elemental-effects/amplifying-reactions) | `KNOWN` for classic Melt/Vaporize formula |
| Additive reactions | [KQM Additive Reactions](https://library.keqingmains.com/combat-mechanics/elemental-effects/additive-reactions) | `KNOWN` for Quicken/Spread/Aggravate baseline |
| Transformative reactions | [KQM Transformative Reactions](https://library.keqingmains.com/combat-mechanics/elemental-effects/transformative-reactions) | `KNOWN` baseline; current/new reactions require additional evidence |
| Same-time reactions | [KQM Simultaneous Reaction Priorities](https://library.keqingmains.com/combat-mechanics/elemental-effects/simultaneous-reaction-priority) | Explicitly case-by-case; never infer a universal order |
| Frames/hitlag | [KQM Frames](https://library.keqingmains.com/combat-mechanics/frames) | `KNOWN` definitions; character tables require per-entry provenance |
| Energy | [KQM Energy](https://library.keqingmains.com/combat-mechanics/energy) | `KNOWN` baseline; particle timing remains per-character data |
| Snapshot | [KQM Snapshot & Dynamic](https://library.keqingmains.com/combat-mechanics/snapshot-and-dynamic) | General model is `KNOWN`; talent table must be version-checked |
| Cooldowns | [KQM Cooldowns](https://library.keqingmains.com/combat-mechanics/cooldowns) | `KNOWN` baseline; individual reset/charge behavior is data |

## Damage formula

KQM expresses ordinary damage as:

```text
(sum(BaseDamage * BaseDamageMultiplier) + AdditiveBaseDamageBonus)
* (1 + DamageBonus - TargetDamageReduction)
* Crit
* EnemyDefenseMultiplier
* EnemyResistanceMultiplier
* AmplifyingReaction
```

Base damage may scale with ATK, DEF, Max HP, or EM. Additive reactions and
additive talent effects enter before bonus/crit/DEF/RES. Transformative
reactions use a separate level/EM/reaction-bonus/RES formula.

Engine mapping:

```text
StatsSnapshot or EffectiveStats
    -> BaseDamageTerms
    -> AdditiveBaseDamageTerms
    -> DamageBonusTerms
    -> CritPolicy
    -> DefenseFactor
    -> ResistanceFactor
    -> AmplifyingFactor
    -> FormulaBreakdown + final damage
```

Expected crit is `1 + clamp(CR, 0, 1) * CD`. A future Monte Carlo policy can
replace only the crit decision, not the rest of the pipeline.

## ICD

Standard ICD permits application on the first hit, every third hit, or after
2.5 seconds. The advanced KQM description models a reset time and a gauge
attenuation sequence such as `1, 0, 0, 1, 0, 0, ...`.

Important scope rules:

- state is not shared between enemies;
- state is not shared between characters;
- distinct abilities can intentionally share a tag/state;
- the group determines timing/sequence behavior;
- damage and poise ICD can use their own attenuation sequences;
- `No ICD` must bypass the rule.

Therefore JH keys `IcdState` by `(target, owner, tag)` and resolves the rule via
`IcdGroupId`. It does not store one timer on the character.

## Gauge and reactions

Element status is a decaying quantity. The older KQM baseline describes 1U,
2U, and 4U applications with nominal aura lifetimes of 9.5 s, 12 s, and 16.8 s.
Reaction direction changes consumption:

- reverse Melt/Vaporize trigger uses a 0.5 consumption factor;
- forward Melt/Vaporize uses 2.0;
- Anemo/Geo classic trigger consumption uses 0.5;
- Electro-Charged has coexisting Hydro/Electro auras;
- Quicken can coexist with specified elements and produces additive reactions.

The Evidence Vault explicitly contains WIP/old findings. These values may be
fixtures for classic-mechanic tests but cannot automatically govern every
modern or special aura.

Engine mapping:

```text
AuraComponent(element, amount, decay)
    + ElementApplication(gauge, source)
    -> ReactionResolver ordered by verified case rules
    -> GaugeMutation[]
    -> ReactionOutcome[]
```

## Reaction damage taxonomy

| Category | Examples | Formula placement |
|---|---|---|
| Amplifying | Melt, Vaporize | Multiplicative factor on triggering hit |
| Additive | Aggravate, Spread | Flat additive base damage before bonus/crit/DEF/RES |
| Transformative | Overload, EC, Superconduct, Swirl, Shatter, Bloom family, Burning | Separate level/EM/reaction bonus/appropriate RES damage instance |
| Non-damaging/state | Freeze, Quicken, Crystallize setup | State mutation and/or spawned object |
| New special | Lunar and Stellar families observed in current gcsim | `TODO_RESEARCH`; separate metadata/category rules |

`KNOWN`: classic transformative reactions generally cannot crit, with explicit
exceptions such as special constellation behavior. This means crit capability
is a property of a damage instance/rule, not hard-coded to all reactions.

## Frames, hitlag, and speed

KQM uses 60 FPS as the standard counting basis. An action distinguishes start,
hitmark/release, recovery, cancel points, and total animation duration. Swaps
and burst energy-drain frames can be network-latency dependent.

Hitlag is hit-specific. KQM describes animation speed reduction to 1% in many
cases (5% in some cases), frame rounding upward, and extension of only some
effects. Attack speed does not reduce hitlag itself.

JH therefore stores action segments and timer policies. There is no global
`duration / attack_speed` calculation and no global “extend every timer” rule.

## Energy and cooldown

- Flat energy is not multiplied by ER.
- Particle/orb energy is multiplied by ER.
- An orb is worth three particles at base.
- Same-element, clear, and different-element particles have different values.
- In a four-character party, off-field characters receive 60% of the on-field
  particle/orb value before their own ER multiplier.
- Skill particle generation, spawn timing, and travel time are per ability.
- Cooldowns begin at a specific cast frame and multi-charge behavior can
  snapshot cooldown reduction when the first charge enters cooldown.

## Buffs and snapshot

Snapshotting talents retain the relevant cast-time stats; dynamic talents read
current stats at each hit. KQM distinguishes static, dynamic, and direct buffs.
Transformative-reaction EM and additive-reaction EM are documented as dynamic
in the referenced pages even when the parent talent snapshots.

This requires two paths:

- direct talent damage chooses `StoredSnapshot` or `EffectiveStatsAt(frame)`;
- reaction damage separately asks its reaction rule which properties snapshot.

## Uncertainties retained

| Item | Status | Reason |
|---|---|---|
| Universal same-frame reaction order | `UNSUPPORTED` | KQM states simultaneous priority is case-by-case |
| Modern coexistence/new special aura rules | `TODO_RESEARCH` | older EGT cannot be generalized to current reactions |
| Universal attack-speed cap/formula | `TODO_RESEARCH` | gcsim helper is an implementation; affected segments vary by action |
| Ping-independent swap/energy-drain timing | `ASSUMPTION` only in configurable dummy mode | KQM documents latency sensitivity |
| Every timer's hitlag behavior | `TODO_RESEARCH` per timer | only explicitly evidenced timers may be marked affected |
| Crit-triggered procs in expected mode | `UNSUPPORTED` until proc-specific expectation model exists | average damage alone cannot preserve discrete proc semantics |
