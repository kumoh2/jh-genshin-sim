# Data model

## Transport IDs and runtime IDs

Human-editable data uses stable string keys, for example `character:xiangling`.
Before simulation they are validated and compiled to dense newtypes such as
`CharacterId(u16)`, `AttackId(u32)`, and `BuffId(u32)`. Hot paths do not parse
JSON or look up strings.

Phase 1 newtypes are in [`id.rs`](../crates/simulation-core/src/id.rs).

## Version and provenance

Every exported root document contains:

```rust
struct VersionStamp {
    schema_version: u32,
    game_version: String,
    data_version: String,
    engine_version: String,
}

struct Provenance {
    source_type: SourceType,
    reference: String,
    checked_at: String,
    source_game_version: Option<String>,
    status: KnowledgeStatus,
    notes: Option<String>,
}
```

`KnowledgeStatus` is `KNOWN`, `ASSUMPTION`, `TODO_RESEARCH`, or
`UNSUPPORTED`. Runtime compiled data keeps a compact source index; debug output
can resolve it back to full provenance.

## Character build and party identity

```rust
struct CharacterBuild {
    id: BuildId,
    character: CharacterKey,
    level: u8,
    ascension: u8,
    constellation: u8,
    talents: TalentLevels,
    weapon: WeaponBuild,
    artifacts: ArtifactLoadout,
}

struct Party {
    id: PartyId,
    name: String,
    member_build_ids: [BuildId; 4],
    rotation_id: RotationId,
    enemy_preset_id: Option<EnemyPresetId>,
}
```

Builds are not copied into parties. A party resolves references when a run is
compiled. Validation rejects duplicate characters even if different build IDs
refer to them.

## Weapon

```rust
struct WeaponBuild {
    weapon: WeaponKey,
    level: u8,
    ascension: u8,
    refinement: u8,
}
```

Validation is driven by weapon data: class compatibility, legal level/
ascension, and refinement range.

## Five artifact pieces

```rust
struct ArtifactLoadout {
    pieces: [ArtifactPiece; 5],
}

struct ArtifactPiece {
    slot: ArtifactSlot,
    set: ArtifactSetKey,
    rarity: u8,
    level: u8,
    main_stat: StatRoll,
    substats: Vec<StatRoll>,
}

enum ArtifactSlot { Flower, Plume, Sands, Goblet, Circlet }
```

Validation requires exactly one of each slot, a legal main stat for that slot,
zero to four distinct legal substats, no main-stat duplicate among substats,
and legal values/roll precision for rarity and level.

An artifact preset creates five ordinary `ArtifactPiece` values. There is no
`input_origin` field in Core; direct entry, preset, and a future optimizer all
produce the same loadout.

`TODO_RESEARCH`: current main/substat tables and roll tiers need versioned game
data before Phase 9.

## Static and dynamic stats

The Phase 2 Direct Hit Lab intentionally starts after build aggregation. Its
versioned transport input supplies one or more resolved scaling terms:

```rust
struct BaseDamageTerm {
    scaling_stat: ScalingStat, // ATK, DEF, Max HP, or EM
    stat_value: f64,
    multiplier: f64,
    base_damage_multiplier: f64,
}
```

This lets the Core test single and mixed scaling without implying that a real
character, talent, weapon, or artifact database has been loaded. Percentages
are converted to ratios only at the WASM boundary. The Core returns resolved
term contributions, crit/DEF/RES sub-breakdowns, a final one-hit expected
damage value, and typed validation/clamping diagnostics.

The future build compiler supplies the same resolved values from versioned
data and `EffectiveStats`; it does not create a second damage formula.

```rust
struct InitialCharacterState {
    build_id: BuildId,
    stats: InitialStats,
    current_hp: Health,
    energy: EnergyState,
    cooldowns: CooldownState,
}

struct EffectiveStats {
    values: StatBlock,
    contributing_modifiers: ModifierSet,
}
```

Initial stat inputs include character/weapon base stats, artifact main/substats,
static set/constellation/passive effects. Active buffs, stacks, procs, team
effects, and enemy debuffs are evaluated dynamically.

## Structured rotation

Phase 1 representation is in
[`rotation.rs`](../crates/simulation-core/src/rotation.rs).

```rust
struct Rotation { actions: Vec<Action> }

struct Action {
    actor: CharacterId,
    kind: ActionKind,
}

enum ActionKind {
    Skill { variant: u16 },
    Burst,
    Normal { hit: u8 },
    Charged { variant: u16 },
    Plunge { variant: u16 },
    Swap { to: CharacterId },
    Wait { frames: Frame },
    Special { id: ActionId },
}
```

UI labels are not stored as the simulation definition. Character-specific
actions use registered IDs with schema/data validation.

## Enemy

```rust
struct EnemyConfig {
    preset: Option<EnemyPresetId>,
    level: u8,
    defense_modifier: Ratio,
    resistances: ElementMap<Ratio>,
    freeze_resistance: Ratio,
    poise: Option<PoiseConfig>,
    innate_auras: Vec<AuraSeed>,
}
```

The V1 standard dummy starts with level 100 and 10% elemental/physical
resistance only after those values are explicitly selected in the preset. The
engine never silently inserts the preset into an omitted input.

## Simulation configuration

```rust
enum CritMode {
    ExpectedValue,
    MonteCarlo { seed: u64 },
}

struct SimulationConfig {
    crit_mode: CritMode,
    trace: TraceMode,
    maximum_frame: Frame,
    automatic_wait_policy: AutomaticWaitPolicy,
}
```

Monte Carlo is a reserved extension; V1 supports expected value unless a
mechanic explicitly cannot be reduced to it.

## Result

```rust
struct SimulationResult {
    valid: bool,
    versions: VersionStamp,
    input_hash: InputHash,
    duration_frames: Frame,
    total_damage: DamageAmount,
    system_damage: DamageAmount,
    dps: f64,
    character_damage: Vec<CharacterDamage>,
    damage_by_action: Vec<ActionDamage>,
    damage_by_element: Vec<ElementDamage>,
    reaction_damage: Vec<ReactionDamage>,
    reaction_counts: Vec<ReactionCount>,
    energy_history: Vec<EnergyRecord>,
    buff_uptime: Vec<ModifierUptime>,
    automatic_waits: Vec<AutomaticWait>,
    timeline: Vec<TimelineEntry>,
    warnings: Vec<SimulationWarning>,
    failure: Option<SimulationFailure>,
}
```

Breakdowns use IDs and values; the UI resolves names. Per-hit debug damage also
contains a `FormulaBreakdown` and provenance references.

Damage ownership is explicit. Character-owned summons, off-field attacks, and
reactions aggregate under their source character; genuinely unowned damage
uses a `System` owner. This gives the comparison chart the invariant:

```text
sum(character_damage) + system_damage = total_damage
```

The application creates `DpsComparison` and `DpsComparisonRow` projections from
one or more compatible `SimulationResult` values. Ranking, percentage-to-best,
bar geometry, display colors, and number formatting are not Core state. See
[`ui-dps-ranking.md`](ui-dps-ranking.md) for the contract and UI invariants.

## Persistence document

IndexedDB is an application adapter with versioned object stores:

```text
builds, rotations, parties, enemyPresets, settings, currentSession
```

The root database and JSON export carry `schemaVersion`. Migrations are pure,
ordered functions. Autosave writes normalized records, restores the last
session, and makes browser-site-data deletion risk visible in UI. Persistent
Storage API can be requested by the application; Core is unaware of it.
