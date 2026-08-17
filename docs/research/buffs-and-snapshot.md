# Buffs, debuffs, and snapshotting

## Sources

- [KQM Snapshot & Dynamic](https://library.keqingmains.com/combat-mechanics/snapshot-and-dynamic), checked 2026-08-18.
- [KQM Damage Formula](https://library.keqingmains.com/combat-mechanics/damage/damage-formula).
- [gcsim snapshots](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core/info/combat.go) and [modifier base](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/modifier/modifier.go), snapshot `3647a07`.

## Static vs dynamic character state

```text
base character + weapon + artifact pieces + static set/passive effects
    -> InitialStats (immutable for one run)

InitialStats + active modifiers + stacks + conditions
    -> EffectiveStats(frame, context)
```

Modifiers are not applied by mutating `InitialStats`. This makes expiry,
stacking, snapshot capture, and debug comparisons reproducible.

## Modifier model

```rust
struct Modifier {
    id: BuffId,
    source: EntityRef,
    target: ModifierTarget,
    starts_at: Frame,
    expires_at: Expiry,
    stacks: StackState,
    refresh: RefreshRule,
    condition: ConditionId,
    effects: Vec<ModifierEffect>,
    hitlag_policy: HitlagPolicy,
    snapshot_policy: ModifierSnapshotPolicy,
}
```

Effects include stat additions, damage category bonuses, reaction bonuses,
attack-specific multipliers, resistance/defense reductions, speed, and special
typed hooks. A modifier condition receives a read-only evaluation context; it
does not schedule hidden events.

## Snapshot policy

```rust
enum DamageStatPolicy {
    CaptureAt(ActionMoment),
    DynamicAtHit,
    Hybrid(SnapshotMaskId),
}
```

At the configured moment, a snapshot stores resolved values and provenance:

```rust
struct StatSnapshot {
    frame: Frame,
    stats: EffectiveStats,
    contributing_modifiers: Vec<BuffId>,
    source_versions: VersionStamp,
}
```

Subsequent ticks either use that snapshot or request current stats. Snapshot
does not mean every associated reaction property snapshots.

`KNOWN`: KQM documents transformative reaction EM as dynamic even when the
parent talent snapshots. The additive-reaction page also states that Spread
and Aggravate EM does not snapshot. Reaction rules therefore own their own
stat policy.

## Direct, static, and dynamic buffs

KQM distinguishes:

- static buffs: fixed or capture their source value when applied;
- dynamic buffs: continuously recompute from their source value;
- direct buffs: affect damage evaluation without changing displayed character
  stats and may apply to already-snapshotted talents.

JH represents direct damage modifiers separately from `EffectiveStats`,
preventing them from being accidentally frozen into every snapshot.

## Stacking and refresh

Refresh behavior is data, not a universal policy:

```rust
enum RefreshRule {
    Replace,
    RefreshDuration,
    AddStackAndRefresh,
    AddIndependentInstance,
    IgnoreWhileActive,
}
```

Every apply/refresh/expire event records previous and new stacks, expiry, and
why the condition passed or failed.

## Hitlag interaction

Only modifiers with an evidenced affected policy extend. Source talent type
(skill/burst/summon) alone is not enough to decide. Deployable fields and owner
stances may behave differently.

## Tests

- immutable initial stats and derived effective stats;
- apply/expire at exact frame boundaries;
- each refresh/stack rule;
- condition true/false explanation;
- full snapshot vs dynamic tick;
- hybrid/direct modifier behavior;
- reaction EM dynamic while direct talent damage snapshots;
- only explicitly flagged modifiers receive hitlag extension;
- deterministic modifier ordering independent of hash-map iteration;
- character-specific golden fixtures against KQM/gcsim.
