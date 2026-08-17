# Stable project rules

These rules apply to every change in this repository.

1. Preserve the dependency direction: UI/application -> WASM adapter ->
   `simulation-core` -> combat rules. The Rust core must never depend on React,
   the DOM, IndexedDB, Web Workers, or another browser API.
2. Never guess a combat mechanic or numeric value. Mark it `KNOWN`,
   `ASSUMPTION`, `TODO_RESEARCH`, or `UNSUPPORTED`, and record provenance for
   frame, ICD, gauge, hitlag, particle, reaction, and character-specific data.
3. A combat-rule change requires focused tests and corresponding documentation.
   Never hide a formula change behind a tuning constant.
4. Manual and future automatic providers must produce the same `Team` and
   `Rotation` domain types. Search code must call the same public simulation API
   used by manual mode.
5. Preserve the user's structured rotation order. Timing, validation, automatic
   waits, and failures may be derived; logical actions may not be reordered.
6. Elemental auras are gauges, never booleans. ICD rules are keyed and
   attack-specific; never apply one standard rule globally.
7. Model hitlag and attack-speed applicability explicitly per timer/action
   segment. Never scale every timer by one multiplier.
8. Keep character/build data separate from parties. Keep static initial stats
   separate from dynamic combat modifiers.
9. Character, weapon, artifact, and reaction data must carry `gameVersion`,
   `dataVersion`, and source provenance where available.
10. Expected-value simulations must be deterministic for identical inputs.
    Same-frame ordering must be explicit and regression-tested.
11. Explainability is a core output: retain typed timeline events, formula
    factors, warnings, automatic waits, and source references.
12. Artifact optimization, party search, rotation search, ranking, and the
    no-overlap solver remain outside V1 unless explicitly requested. They must
    remain outside `simulation-core` orchestration logic.
13. Prioritize correctness, then explainability, testability, and performance.
    Optimize only after benchmarks identify a hot path.
14. A compatibility or heuristic team score must never be presented as
    simulated damage. DPS charts and rankings derive only from canonical
    `SimulationResult` values, and every visible row must retain its input hash,
    versions, warnings, and trace path.
15. Commit and push validated milestone checkpoints when repository
    authentication is available. Keep commits focused and do not accumulate
    several phases into one opaque change or push known-failing checks.
