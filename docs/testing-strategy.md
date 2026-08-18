# Testing strategy

## Principles

1. Exact state before aggregate DPS.
2. Source-backed fixtures before implementation tuning.
3. Integer frame/gauge decisions compare exactly.
4. Floating damage uses named tolerances and factor-level diagnostics.
5. A golden change is reviewed as a combat-rule change, never blindly updated.

## Test layers

| Layer | Purpose | Examples |
|---|---|---|
| Unit | One pure rule | DEF/RES branch, ICD sequence, gauge decay, energy conversion |
| State-machine | One mutable subsystem | cooldown charges, modifier refresh, aura coexistence |
| Event integration | Same-frame and delayed effects | hit -> reaction -> damage -> particle; expiry boundary |
| Rotation integration | Structured action order and waits | four actors, swaps, cooldown/energy wait/failure |
| Golden | Freeze a fully sourced build/rotation result | timeline, counts, damage/energy/uptime breakdown |
| Differential | Compare gcsim and JH | frame, hit, application, reaction, energy, damage |
| Property | Validate safe mathematical invariants | expected crit/bonus monotonicity under fixed conditions |
| Benchmark | Identify hot paths after correctness | events/s, allocations/run, search-batch throughput |
| Result projection | Prove the chart is an honest view | segment sums, ranking, scale, version compatibility |

## Phase 1 exact tests

- `Frame` checked and saturating arithmetic;
- earlier frame before later frame;
- lower explicit priority before higher priority;
- insertion order for equal frame/priority;
- an event scheduled by a handler is processed deterministically;
- scheduling in the past is rejected with current/requested frames;
- two constructed identical runs yield equal processed sequences and timeline;
- disabled trace stores no entries.

## Phase 2 direct-hit exact tests

- ATK/DEF/Max HP/EM single-term and mixed-term contribution placement;
- synthetic hand fixture with final expected damage `4050`;
- expected-crit clamping below 0 and above 100%;
- equal-level defense baseline, 90% reduction cap, and ignore interaction;
- negative, standard, and high-resistance branches including boundaries;
- non-finite and invalid-domain inputs return typed errors;
- identical inputs return identical full breakdowns;
- the versioned WASM DTO fixture returns the same Core result and rejects an
  unsupported schema version.

## Combat unit-test catalog

The Fischl C0 E/Oz vertical slice additionally fixes:

- skill talent 10 summon/Oz multipliers and C0 talent reachability;
- spawn, summon hit, ten projectile-hit frames, expiry, and final duration;
- a hand fixture with total `9030.96`, max hit `1038.96`, and 623-frame DPS;
- damage-source sums/shares and damage-record-to-timeline linkage;
- identical result/trace/input-hash output and hash change on effective input;
- explicit constellation/talent errors and duplicate-warning removal;
- native Core-to-WASM response equality, schema errors, source labels,
  version stamps, coverage, and provenance status.

The canonical party slice additionally fixes:

- exactly four unique members and valid active/swap ownership;
- preservation of user action order and explicit wait frames;
- rejection of a repeated character action until cooldown/action recovery is
  modeled, including after waits and swap-back;
- shared-frame deterministic ordering by frame, priority, and event ID;
- sourced hit frames and talent multipliers for all seven supported actions;
- Fischl/Bennett/Xingqiu/Sucrose default-party character and source sums;
- Xiangling's explicitly assumed stationary-target Pyronado cadence;
- Zhongli's A4 level gate and Max HP additive term;
- explicit stationary-target/all-hits-land and zero-added-swap-latency
  assumptions;
- party total, character shares, source shares, owned-hit trace, input hash,
  version stamps, warnings, provenance, and Core-to-WASM DTO equality.

Required focused tests as phases land:

- base/stat scaling and expected crit;
- enemy defense and all resistance branches;
- standard third-hit/time ICD, No ICD, special/shared/independent tags;
- 1U/2U/4U decay and refresh;
- forward/reverse Vape and Melt;
- Quicken, Aggravate, Spread;
- classic transformative reactions and reaction-damage ICD;
- buff expiry/refresh/stacks, snapshot/dynamic/direct behavior;
- particle/flat energy, on/off field, ER, travel and swap;
- cooldown/charge/reduction/reset;
- attack-speed affected spans/cap/rounding;
- hitlag affected/unaffected timer classes.

Each test doc-comment or fixture names the rule and source.

## Golden fixture format

Planned `tests/fixtures/<case>/`:

```text
input.json
expected.json
source.md
gcsim-config.txt       optional
gcsim-result.json      optional
```

`source.md` records:

- fixture purpose;
- game/data/engine versions;
- character/build/enemy/rotation normalization;
- URLs and retrieval dates;
- gcsim commit/config and seed/settings;
- expected deviations and tolerance;
- `KNOWN`/`ASSUMPTION`/`TODO_RESEARCH` labels.

## Differential comparison protocol

For each comparable fixture:

1. Normalize character level, constellation, talents, weapon/refinement,
   artifact stats, enemy level/RES/position, starting energy, duration, and
   rotation.
2. Disable or align randomness, latency assumptions, hitlag, enemy movement,
   and termination criteria.
3. Compare in this order:

   - action start/end and total frames;
   - hit count and hit frames;
   - element applications and aura after each application;
   - reaction type/count/ownership;
   - particle spawn/receive and energy history;
   - buff/debuff intervals and snapshots;
   - per-hit/per-action/per-character damage;
   - total damage and DPS.

4. Classify variance as input mismatch, source-version mismatch, ordering,
   unsupported mechanic, JH defect, gcsim difference, or unknown.
5. Resolve the earliest divergence; never add a final-DPS correction factor.

## Exactness and tolerances

| Value | Comparison |
|---|---|
| Frame, IDs, order, counts | exact |
| ICD decision and discrete state | exact |
| Fixed-point gauge | exact raw units; formatted value secondary |
| Energy fixed-point | exact raw units where represented fixed-point |
| Individual damage | relative/absolute tolerance documented per formula stage |
| DPS | derived tolerance only after duration and total damage pass |

Initial damage tolerance target is `max(1e-6 absolute, 1e-9 relative)` for pure
formula unit tests. External simulator/game fixtures may need a wider,
source-documented tolerance due to hidden rounding.

## Property tests

Safe properties only under fixed context:

- increasing crit rate within `[0, 1]` cannot reduce expected damage when no
  conditional proc changes;
- increasing a positive damage bonus cannot reduce direct damage;
- decreasing resistance cannot reduce same-element damage;
- increasing defense reduction within its cap cannot reduce damage;
- adding a later event cannot change the order of earlier queued events;
- serializing/compiling a structured rotation preserves action order.

Properties explicitly exclude caps, conditional passives, threshold procs,
element changes, and stateful reactions unless those factors are fixed.

## Determinism

Expected-value mode includes an input hash and version stamps. Re-run tests
compare the full semantic result, not only DPS. Map/set iteration must be
sorted or use stable index-based storage before emission.

Monte Carlo later requires explicit seeds and tests both same-seed identity and
distribution-level behavior. It may not affect expected-mode results.

## Browser validation

The current party screen smoke test covers WASM initialization, four unique
members, supported action selection, shared target editing, the canonical
rotation, contribution/source/owned-hit views, and input hash/version/coverage/
provenance/ordering rendering. It also keeps external `NOT_COMPARABLE`
benchmarks separate. The retained Fischl and Direct Hit labs cover the 11-hit
and `4050` fixtures.
After the full WASM/UI phases, smoke and persistence tests additionally cover:

- Windows Chrome/Edge;
- macOS Safari/Chrome;
- iPadOS Safari;
- Android Chrome;
- Linux Chromium/Firefox.

Core results are compared to native fixtures; browser tests validate adapters,
not a separate TypeScript formula.

The DPS comparison component additionally tests:

- raw character/system damage sums to total before formatting;
- every segment uses the row's common duration;
- sorting and ties are deterministic;
- the best valid result is 100% on a shared zero-based axis;
- invalid, stale, or non-equivalent results are visibly separated;
- segment drill-down resolves the correct source records;
- layout remains readable with long localized rotation labels.

## Performance gates

Benchmarks start after correctness fixtures are stable. Record event count,
allocations, peak memory, trace-disabled/trace-full time, and batch throughput.
Optimization requires a benchmark showing the bottleneck and must leave golden
results unchanged.
