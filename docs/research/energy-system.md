# Energy system

## Sources

- [KQM Energy](https://library.keqingmains.com/combat-mechanics/energy), checked 2026-08-18.
- [gcsim energy scheduling](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core/energy.go), snapshot `3647a07`.

## Domain model

```rust
struct EnergyState {
    current: EnergyAmount,
    maximum: EnergyAmount,
    recharge: Ratio,
}

struct Particle {
    id: ParticleId,
    element: ElementId,
    kind: ParticleKind,
    amount: Ratio,
    source: EnergySourceId,
    spawn_frame: Frame,
    receive_frame: Frame,
}

enum EnergyGain {
    Particle(Particle),
    Flat { amount: EnergyAmount, source: EnergySourceId },
}
```

Particle spawn and receipt are separate events so a swap during travel changes
the on-field recipient correctly.

## Baseline conversion

`KNOWN` KQM values:

| Received item | On-field same element | On-field different element | On-field clear |
|---|---:|---:|---:|
| Particle | 3.0 | 1.0 | 2.0 |
| Orb | 9.0 | 3.0 | 6.0 |

In a four-member party, off-field particle/orb gain is 60% of the corresponding
on-field value. Each character then applies their own ER multiplier. Flat
energy bypasses ER.

```text
ParticleEnergy = base_value(element relation, item kind)
               * field_multiplier(party size, on/off field)
               * receiver_ER

FlatEnergy = stated amount
```

ER changes receipt, not how many particles an ability spawns.

## Execution flow

```text
Attack/Skill condition
  -> ParticleSpawn(frame, source, element, count)
  -> determine travel-time rule
  -> ParticleReceive(frame)
  -> inspect active character at receipt
  -> distribute to every party member
  -> apply relation + field + ER multipliers
  -> clamp to maximum and record gained/wasted energy
```

Burst validation occurs before action execution. Energy is drained at the
sourced action frame, not necessarily at input/start frame.

## Automatic wait and invalid rotation

If a burst lacks energy:

1. Look ahead only at already scheduled or deterministically derivable future
   energy receipts.
2. If sufficient energy will arrive, wait until the earliest valid frame and
   emit `AutomaticWait { reason: Energy, frames }`.
3. If no future event can satisfy the cost, return an invalid rotation with
   current/max energy, missing amount, and examined future sources.

The engine never fabricates particles to make the rotation proceed.

## Uncertainties

- Per-skill particle count, proc distribution, spawn frame, and travel time are
  `TODO_RESEARCH` character data.
- Random normal/charged attack energy is `UNSUPPORTED` in deterministic V1
  until an expected/proc policy is specified; gcsim models it stochastically.
- Enemy HP-threshold drops require enemy-specific data and are post-vertical-
  slice scope.
- Character-specific direct-energy rules need individual provenance.

## Tests

- same/different/clear particle and orb values;
- on-field vs four-member off-field multiplier;
- receiver-specific ER;
- flat energy ignoring ER;
- particle receipt after swap;
- clamp and wasted energy history;
- energy drain at the configured burst frame;
- cooldown-ready but energy-invalid action;
- finite automatic wait and impossible future energy failure;
- gcsim comparison fixture including particle timing.
