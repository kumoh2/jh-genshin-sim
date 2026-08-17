# Internal cooldown

## Sources

- [KQM Internal Cooldown](https://library.keqingmains.com/combat-mechanics/internal-cooldown), checked 2026-08-18.
- [gcsim target ICD](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/target/icd.go), snapshot `3647a07`.
- [gcsim ICD groups](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core/attacks/icd_groups.dm.go) and [tags](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core/attacks/icd_tags.dm.go).

## Rule, identity, and state are separate

```rust
struct IcdRule {
    reset_after: Frame,
    application_sequence: AttenuationSequence,
    damage_sequence: AttenuationSequence,
    poise_sequence: Option<AttenuationSequence>,
}

struct IcdKey {
    target: EnemyId,
    owner: CharacterId,
    tag: IcdTagId,
}

struct IcdState {
    window_started_at: Frame,
    sequence_index: u16,
}
```

`IcdGroupId` selects `IcdRule`. `IcdTagId` identifies which attacks share the
state. The state map key includes target and owner because KQM documents that
ICD is not shared between enemies or characters.

## Standard ICD example

KQM's standard rule has a 2.5-second reset and a hit sequence equivalent to:

```text
1, 0, 0, 1, 0, 0, ...
```

At 60 FPS the baseline reset is 150 frames. It does **not** mean “apply every
2.5 seconds”: a third-hit rule can permit application earlier.

```text
Hit
  -> find (target, owner, tag)
  -> load group rule
  -> if elapsed >= reset: reset sequence index
  -> read current attenuation value
  -> increment index
  -> if application value > 0: permit gauge application
  -> record timer, index, value, and decision
```

`KNOWN`: `No ICD` bypasses state. `KNOWN`: abilities may share a tag even when
their visible action names differ. `TODO_RESEARCH`: every attack's tag/group is
data requiring provenance.

## Damage ICD is not element-application ICD

KQM and gcsim both account for damage-limiting sequences, notably reaction AoE
limits. JH returns separate decisions:

```rust
struct IcdDecision {
    element_application_factor: GaugeFactor,
    damage_factor: DamageFactor,
    poise_factor: PoiseFactor,
}
```

This prevents a hit that fails element application from incorrectly losing its
ordinary talent damage, and prevents reaction-damage caps from mutating aura
application.

## Timer semantics

The rule uses integer frame comparisons. Exact boundary behavior (whether
frame `start + reset` is allowed) is captured in one function and a golden
test. Hitlag influence is not assumed globally; the ICD clock policy must be
verified before Phase 8 integrates hitlag.

## Unit tests

- first hit applies;
- second/third standard hits do not, fourth applies;
- reset at 150-frame boundary applies;
- hit-count application occurs before time reset;
- No ICD always applies without state allocation;
- shared tags share the sequence;
- different tags are independent;
- different owners and targets are independent;
- special group sequence fixtures;
- application and damage attenuation differ correctly;
- deterministic trace explains every decision.
