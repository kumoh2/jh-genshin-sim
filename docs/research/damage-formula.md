# Damage formula

## Implementation status

The Phase 2 Direct Hit Lab implements the `KNOWN` non-reaction path from base
terms through damage bonus, expected crit, defense, and resistance. It accepts
only explicit user/synthetic inputs and returns every factor plus warnings.
Amplifying, additive, and transformative reactions remain `UNSUPPORTED` in the
browser operation until their later phases and versioned fixtures land.

## Sources

- [KQM Damage Formula](https://library.keqingmains.com/combat-mechanics/damage/damage-formula), checked 2026-08-18.
- [KQM Amplifying Reactions](https://library.keqingmains.com/combat-mechanics/elemental-effects/amplifying-reactions).
- [KQM Additive Reactions](https://library.keqingmains.com/combat-mechanics/elemental-effects/additive-reactions).
- [KQM Transformative Reactions](https://library.keqingmains.com/combat-mechanics/elemental-effects/transformative-reactions).
- [gcsim enemy damage calculation](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/enemy/damage.go), snapshot `3647a07`.

## Ordinary direct damage

`KNOWN` KQM baseline (the current non-reaction operation stops after the
resistance factor):

```text
Damage = (sum(BaseDamage * BaseDamageMultiplier) + AdditiveBaseDamageBonus)
       * (1 + DamageBonus - TargetDamageReduction)
       * CritFactor
       * DefenseFactor
       * ResistanceFactor
       * AmplifyingReactionFactor
```

Base terms can independently scale from ATK, DEF, Max HP, or EM. A multi-scaling
attack is represented as a list of terms rather than flags on one multiplier.

```rust
struct BaseDamageTerm {
    stat: ScalingStat,
    multiplier: Ratio,
    base_multiplier: Ratio,
}
```

The resolved attack records every term so a developer can answer why a number
was produced.

## Character stats

```text
ATK    = (CharacterBaseATK + WeaponBaseATK) * (1 + ATK%) + FlatATK
DEF    = CharacterBaseDEF * (1 + DEF%) + FlatDEF
Max HP = CharacterBaseHP * (1 + HP%) + FlatHP
```

Static build aggregation creates `InitialStats`. Combat buffs do not mutate
that value; `EffectiveStats` is derived for a frame or a stored snapshot.

## Expected critical mode

```text
ExpectedCritFactor = 1 + clamp(CritRate, 0, 1) * CritDamage
```

`KNOWN`: this yields correct expected damage when crit only changes damage.
`UNSUPPORTED` in V1: a discrete crit that triggers a proc cannot be replaced by
the average without a proc expectation model. Such a build returns a warning
or requires a later Monte Carlo mode.

## Enemy defense

```text
DefenseFactor = (CharacterLevel + 100)
              / ((CharacterLevel + 100)
                 + (EnemyLevel + 100)
                 * (1 - DefenseReduction)
                 * (1 - DefenseIgnore))
```

KQM documents a 90% cap on defense reduction, so the requested and effective
reduction are both logged. Defense ignore remains a separate input and is not
given an invented cap; inputs that make the documented denominator non-positive
are rejected as mathematically invalid.

## Enemy resistance

After resistance reduction:

```text
if RES < 0:       1 - RES / 2
if 0 <= RES < .75: 1 - RES
if RES >= .75:    1 / (4 * RES + 1)
```

Resistance is keyed by damage element, including the reaction's damage element
for transformative damage.

## Reaction placement

### Amplifying

```text
AmpFactor = DirectionMultiplier
          * (1 + 2.78 * EM / (1400 + EM) + ReactionBonus)
```

Direction is 2.0 for Hydro-on-Pyro Vaporize and Pyro-on-Cryo Melt, and 1.5 for
the reverse directions. It multiplies the triggering direct hit.

### Additive

```text
AdditiveBase = ReactionMultiplier * LevelMultiplier
             * (1 + 5 * EM / (1200 + EM) + ReactionBonus)
```

The documented multipliers are 1.25 for Spread and 1.15 for Aggravate. This is
added to base damage before DMG bonus, crit, DEF, and RES.

### Transformative

```text
ReactionDamage = ReactionMultiplier * LevelMultiplier
               * (1 + 16 * EM / (2000 + EM) + ReactionBonus)
               * ReactionElementResistanceFactor
```

This is a separate damage instance. Classic transformative reactions generally
ignore ATK, talent multiplier, ordinary DMG bonus, crit, and defense, subject
to explicit special mechanics.

`TODO_RESEARCH`: level-multiplier tables and every current/new reaction
multiplier need versioned data fixtures before implementation.

## Explainable output

The implemented direct-hit `FormulaBreakdown` retains:

```rust
struct FormulaBreakdown {
    base_terms: Vec<ResolvedBaseTerm>,
    base_damage_sum: f64,
    additive_base_damage: f64,
    damage_multiplier: f64,
    crit: CritBreakdown,
    defense: DefenseBreakdown,
    resistance: ResistanceBreakdown,
    final_damage: f64,
}
```

It also returns resolved base terms and typed clamping warnings. A future full
simulation may add reaction and source-record breakdowns without moving any
formula into JavaScript.

## Test matrix

Implemented direct-hit coverage:

- ATK/DEF/HP/EM single and mixed scaling;
- additive base bonus placement;
- crit clamp at negative, 0, 100%, and above 100%;
- defense equal-level baseline, reduction cap, and ignore interaction;
- resistance negative, middle, and 75% boundary branches;
- safe monotonic properties where no conditional mechanic changes;
- deterministic synthetic hand fixture (`4050`) executed through Core and the
  WASM DTO boundary.

Future phase coverage:

- flat vs percentage stat aggregation ordering;
- forward/reverse Melt and Vaporize;
- Spread/Aggravate placement;
- representative transformative reaction;
- future reaction fixtures compared to KQM worked values and gcsim logs.
