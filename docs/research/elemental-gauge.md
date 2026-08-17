# Elemental aura and gauge

## Sources and status

- KQM: [Elemental Gauge Theory](https://library.keqingmains.com/evidence/combat-mechanics/elemental-effects/elemental-gauge-theory), checked 2026-08-18.
- gcsim: [`pkg/reactable`](https://github.com/genshinsim/gcsim/tree/3647a07a7cc3004bc1e79d9bb5f7444de20dceaa/pkg/reactable), snapshot `3647a07`, checked 2026-08-18.

`KNOWN`: aura is a quantity that decays and is consumed. It is not a boolean.
`TODO_RESEARCH`: the KQM EGT evidence contains old-version and WIP sections;
modern coexistence, priority, and special reaction rules require targeted
fixtures before activation.

## Baseline rules

| Rule | Status | Baseline |
|---|---|---|
| Gauge classes | `KNOWN` classic baseline | 1U, 2U, 4U sources |
| Nominal aura duration | `KNOWN` classic baseline | 1U 9.5 s, 2U 12 s, 4U 16.8 s |
| Forward Melt/Vape consumption | `KNOWN` | trigger gauge x2 against aura |
| Reverse Melt/Vape consumption | `KNOWN` | trigger gauge x0.5 against aura |
| Classic Anemo/Geo consumption | `KNOWN` | trigger gauge x0.5 |
| Hydro/Electro coexistence in EC | `KNOWN` | both components can be present |
| Aura tax representation | `TODO_RESEARCH` | do not embed an unexplained 0.8 constant globally |
| New Lunar/Stellar aura behavior | `TODO_RESEARCH` | current gcsim implementation must be cross-validated |

## Rust model

Planned model (Phase 4):

```rust
struct AuraState {
    components: SmallAuraMap,
}

struct AuraComponent {
    key: AuraKey,
    amount: GaugeAmount,
    decay: DecayRule,
    source: CharacterId,
    last_updated: Frame,
}

struct ElementApplication {
    element: ElementId,
    amount: GaugeAmount,
    source: CharacterId,
    attack: AttackId,
}
```

`GaugeAmount` will be deterministic fixed-point (target precision: one
millionth of 1U). A `DecayRule` keeps a rational numerator/denominator and
applies elapsed decay lazily at the event frame. Rounding is centralized and
included in trace output.

Decision:

- Alternative: `f64` everywhere. Simpler, but equality/golden tests can drift.
- Alternative: schedule a decay event every frame. Exact but creates unnecessary
  events.
- Chosen: fixed-point amount + rational lazy decay. It preserves integer frame
  time and makes deterministic comparisons practical.

## Resolution flow

```text
AttackHit
  -> IcdRule permits application?
  -> decay AuraState to current Frame
  -> build ElementApplication
  -> ReactionResolver examines all compatible components
  -> choose only a source-verified priority path
  -> emit ReactionOutcome and GaugeMutation values
  -> apply mutations atomically
  -> attach/refill remaining trigger gauge if the rule permits
  -> record before/after amounts and provenance
```

The resolver returns data; it does not directly calculate ordinary talent
damage. Amplifying/additive outcomes annotate that hit, while transformative
outcomes create separate damage events.

## Coexistence

`AuraState` can hold multiple `AuraComponent` values. Compatibility is a data
and rule question, not a container limitation. Classic EC and Quicken are the
first coexistence fixtures. Unsupported combinations return a warning rather
than deleting one aura silently.

## Test obligations

1. 1U/2U/4U decay at exact integer-frame boundaries.
2. Refresh with a different gauge while preserving the source-verified decay
   rule.
3. Reverse/forward Melt and Vape consumption.
4. Anemo/Geo half-consumption.
5. EC Hydro/Electro coexistence and independent remaining amounts.
6. Quicken coexistence and duration.
7. Atomic resolution when multiple outcomes occur.
8. Fixed-point rounding golden tests.
9. Comparison fixtures against gcsim aura logs.
