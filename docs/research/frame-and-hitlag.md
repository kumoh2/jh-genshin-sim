# Frames, attack speed, and hitlag

## Sources

- [KQM Frames](https://library.keqingmains.com/combat-mechanics/frames), checked 2026-08-18.
- [gcsim frame helpers](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/internal/frames/frames.go), snapshot `3647a07`.
- [gcsim character hitlag](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/core/player/character/hitlag.go) and [enemy hitlag](https://github.com/genshinsim/gcsim/blob/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/enemy/hitlag.go).

## Integer time

`KNOWN`: KQM uses 60 FPS as the standard frame-counting basis. JH uses
`Frame(u32)` and performs comparisons in frames. Seconds are accepted only at
data/import boundaries with an explicit rounding rule.

## Action timing model

```rust
struct ActionTiming {
    startup: FrameSpan,
    hitmarks: Vec<Hitmark>,
    recovery: FrameSpan,
    cancel_points: CancelTable,
    total_duration: Frame,
}

struct FrameSpan {
    frames: Frame,
    attack_speed_policy: AttackSpeedPolicy,
    hitlag_policy: HitlagPolicy,
}
```

Normal/charged attack start, release/hitmark, recovery, and next-action cancel
are separate. A skill or burst can have different cooldown-start, energy-drain,
snapshot, and hit frames.

`KNOWN`: KQM warns that swap and burst energy-drain timing can depend on
network latency. V1's standard dummy mode uses sourced deterministic frames and
labels them as a zero/nominal-latency model rather than claiming universal live
timing.

## Attack speed

Forbidden model:

```text
all_duration = all_duration / (1 + attack_speed)
```

Chosen model:

1. Character/action data partitions animation into affected and unaffected
   spans.
2. Only spans whose policy permits it receive an adjustment.
3. Each policy references a versioned formula/cap source.
4. Resulting fractional frames use an explicit rounding mode.
5. Hitlag is added/paused separately and is not reduced by attack speed.

gcsim's researched helper caps the supplied speed at 60% and uses a diminishing
adjustment after 10%, but this is `ASSUMPTION` as a candidate implementation,
not yet a universal JH constant. It is useful as a comparison target.

`TODO_RESEARCH`: verify current game cap, rounding, and affected spans by action
class and special stance. Until then Phase 8 exposes the structure but marks
unsupported policies rather than applying an invented formula.

## Hitlag

KQM describes hitlag as a hit-specific animation slowdown, commonly to 1% and
occasionally 5%. Duration varies by hit and may depend on enemy poise. Conversion
to frames rounds upward. Attack speed does not shorten hitlag.

JH event outcome:

```rust
struct HitlagEffect {
    source: AttackId,
    affected_character: Option<CharacterId>,
    affected_enemy: EnemyId,
    extension_frames: Frame,
    timer_classes: TimerClassSet,
}
```

No global clock stops. A timer has an explicit `HitlagPolicy`.

## Timer policy baseline

| Timer/effect | Initial status | Handling |
|---|---|---|
| Attacker animation | `KNOWN` affected for hits with hitlag | extend/pause affected action spans |
| Hitlag duration itself | `KNOWN` not attack-speed-scaled | dedicated frame count |
| Character buff marked extendable | `KNOWN` case-specific | extend only with sourced flag |
| Enemy aura decay | `KNOWN` some auras affected | pause/extend only matching component policy |
| Deployable/summon ticks | `KNOWN` commonly unaffected baseline | independent timeline unless sourced otherwise |
| Cooldown | `TODO_RESEARCH` per mechanic | never extend by default |
| ICD reset | `TODO_RESEARCH` | never infer from animation freeze |
| Particle travel | `TODO_RESEARCH` | independent unless evidence says otherwise |
| Off-field attack tick | `TODO_RESEARCH` per object | data policy |
| Enemy debuff | `KNOWN` some effects extend | explicit modifier flag |

KQM lists examples of extendable and non-extendable talents. Those examples are
character data, not a generic “all bursts” rule.

## Same-frame timing

The Phase 1 queue sorts by `(frame, explicit priority, insertion sequence)`.
Phase 8 must add golden tests for interactions such as hitmark, damage,
hitlag, action completion, and buff expiry on one frame. Unknown order is
`TODO_RESEARCH`, not determined by enum declaration order.

## Tests

- exact 60-frame second conversion;
- hitmark and cancel point independent from total recovery;
- affected/unaffected attack-speed spans;
- cap and rounding boundaries once sourced;
- hitlag frame ceiling;
- attack speed does not modify hitlag;
- only flagged timers extend;
- deployable tick stays fixed while owner animation pauses;
- aura decay extension vs EC tick independence fixture;
- deterministic same-frame ordering.
