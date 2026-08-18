import init, { calculateDirectHit, simulateFischlOz, simulatePartyRotation } from "./pkg/simulation_wasm.js";

const PARTY_CHARACTERS = Object.freeze([
  { key: "fischl", name: "피슬", actionLabel: "E · 밤을 순찰하는 그림자", kind: "skill" },
  { key: "bennett", name: "베넷", actionLabel: "Q · 아름다운 여정", kind: "burst" },
  { key: "xiangling", name: "향릉", actionLabel: "Q · 화륜", kind: "burst" },
  { key: "sucrose", name: "설탕", actionLabel: "E · 풍령 작성 · 육삼공팔", kind: "skill" },
  { key: "xingqiu", name: "행추", actionLabel: "E · 고화검 · 화우농산", kind: "skill" },
  { key: "nahida", name: "나히다", actionLabel: "E 짧은 터치 · 너른 헤아림", kind: "skill", variant: 0 },
  { key: "zhongli", name: "종려", actionLabel: "Q · 천성", kind: "burst" },
]);

const PARTY_DEFAULT_CHARACTERS = Object.freeze(["fischl", "bennett", "xingqiu", "sucrose"]);
const RESISTANCE_ELEMENTS = Object.freeze(["physical", "pyro", "hydro", "electro", "cryo", "anemo", "geo", "dendro"]);
const PARTY_SLOT_COUNT = 4;

const FISCHL_SAMPLE = Object.freeze({
  attackerLevel: 90,
  constellation: 0,
  skillTalentLevel: 10,
  totalAttack: 2000,
  applicableDamageBonusPercent: 46.6,
  targetDamageReductionPercent: 0,
  critRatePercent: 70,
  critDamagePercent: 140,
  defenseReductionPercent: 0,
  defenseIgnorePercent: 0,
  enemyLevel: 100,
  electroResistancePercent: 10,
  resistanceReductionPercent: 0,
});

const DIRECT_SAMPLE = Object.freeze({
  attackerLevel: 90,
  enemyLevel: 90,
  scalingStat: "attack",
  statValue: 2000,
  multiplierPercent: 200,
  baseDamageMultiplierPercent: 100,
  additiveBaseDamage: 0,
  damageBonusPercent: 50,
  targetDamageReductionPercent: 0,
  critRatePercent: 50,
  critDamagePercent: 100,
  defenseReductionPercent: 0,
  defenseIgnorePercent: 0,
  baseResistancePercent: 10,
  resistanceReductionPercent: 0,
});

const PARTY_SAMPLE = Object.freeze({
  measurementEndFrame: 1200,
  members: [
    { characterKey: "fischl", attackerLevel: 90, constellation: 0, talentLevel: 10, totalAttack: 2000, maxHealth: 20000, applicableDamageBonusPercent: 46.6, critRatePercent: 70, critDamagePercent: 140 },
    { characterKey: "bennett", attackerLevel: 90, constellation: 0, talentLevel: 10, totalAttack: 1800, maxHealth: 30000, applicableDamageBonusPercent: 46.6, critRatePercent: 70, critDamagePercent: 140 },
    { characterKey: "xingqiu", attackerLevel: 90, constellation: 0, talentLevel: 10, totalAttack: 2000, maxHealth: 20000, applicableDamageBonusPercent: 46.6, critRatePercent: 70, critDamagePercent: 140 },
    { characterKey: "sucrose", attackerLevel: 90, constellation: 0, talentLevel: 10, totalAttack: 1600, maxHealth: 18000, applicableDamageBonusPercent: 46.6, critRatePercent: 70, critDamagePercent: 140 },
  ],
  target: {
    enemyLevel: 100,
    targetDamageReductionPercent: 0,
    defenseReductionPercent: 0,
    defenseIgnorePercent: 0,
    baseResistancePercent: 10,
    resistanceReductionPercent: 0,
  },
});

const DIRECT_SAMPLE_RESULT = 4050;
const numberFormatter = new Intl.NumberFormat("ko-KR", { maximumFractionDigits: 2 });
const preciseFormatter = new Intl.NumberFormat("ko-KR", { maximumFractionDigits: 6 });

const fischlInputIds = Object.freeze({
  attackerLevel: "fischl-attacker-level",
  constellation: "fischl-constellation",
  skillTalentLevel: "fischl-skill-talent-level",
  totalAttack: "fischl-total-attack",
  applicableDamageBonusPercent: "fischl-applicable-damage-bonus",
  targetDamageReductionPercent: "fischl-target-reduction",
  critRatePercent: "fischl-crit-rate",
  critDamagePercent: "fischl-crit-damage",
  defenseReductionPercent: "fischl-defense-reduction",
  defenseIgnorePercent: "fischl-defense-ignore",
  enemyLevel: "fischl-enemy-level",
  electroResistancePercent: "fischl-electro-resistance",
  resistanceReductionPercent: "fischl-resistance-reduction",
});

const directInputIds = Object.freeze({
  attackerLevel: "attacker-level",
  enemyLevel: "enemy-level",
  scalingStat: "scaling-stat",
  statValue: "stat-value",
  multiplierPercent: "multiplier-percent",
  baseDamageMultiplierPercent: "base-multiplier-percent",
  additiveBaseDamage: "additive-base-damage",
  damageBonusPercent: "damage-bonus-percent",
  targetDamageReductionPercent: "target-reduction-percent",
  critRatePercent: "crit-rate-percent",
  critDamagePercent: "crit-damage-percent",
  defenseReductionPercent: "defense-reduction-percent",
  defenseIgnorePercent: "defense-ignore-percent",
  baseResistancePercent: "base-resistance-percent",
  resistanceReductionPercent: "resistance-reduction-percent",
});

const partyForm = document.querySelector("#party-form");
const partyButton = document.querySelector("#party-calculate-button");
const partyButtonLabel = document.querySelector("#party-calculate-button-label");
const partyResetButton = document.querySelector("#party-reset-button");
const partyResultPanel = document.querySelector(".party-result-panel");
const partyResultTitle = document.querySelector("#party-result-title");
const partyResultState = document.querySelector("#party-result-state");
const partyFormMessage = document.querySelector("#party-form-message");

const fischlForm = document.querySelector("#fischl-form");
const fischlButton = document.querySelector("#fischl-calculate-button");
const fischlButtonLabel = document.querySelector("#fischl-calculate-button-label");
const fischlResetButton = document.querySelector("#fischl-reset-button");
const fischlResultPanel = document.querySelector(".character-result-panel");
const fischlResultTitle = document.querySelector("#fischl-result-title");
const fischlResultState = document.querySelector("#fischl-result-state");
const fischlFormMessage = document.querySelector("#fischl-form-message");

const directForm = document.querySelector("#direct-hit-form");
const directButton = document.querySelector("#calculate-button");
const directButtonLabel = document.querySelector("#calculate-button-label");
const directResetButton = document.querySelector("#reset-button");
const directResultPanel = document.querySelector(".result-panel");
const directResultTitle = document.querySelector("#result-title");
const directResultState = document.querySelector("#result-state");
const directFormMessage = document.querySelector("#form-message");

const engineState = document.querySelector("#engine-state");
const engineStateText = document.querySelector("#engine-state-text");
let engineReady = false;
let partyBusy = false;
let fischlBusy = false;
let directBusy = false;

function element(id) {
  return document.getElementById(id);
}

function readFiniteNumber(id) {
  const input = element(id);
  const value = Number(input.value);
  if (!Number.isFinite(value)) {
    throw new Error(`${input.labels?.[0]?.textContent ?? id}에 유효한 숫자를 입력하세요.`);
  }
  return value;
}

function normalizeResponse(rawResponse) {
  return typeof rawResponse === "string" ? JSON.parse(rawResponse) : rawResponse;
}

function formatNumber(value, { precise = false } = {}) {
  const numericValue = Number(value);
  if (!Number.isFinite(numericValue)) {
    return "—";
  }
  return (precise ? preciseFormatter : numberFormatter).format(numericValue);
}

function formatFactor(value) {
  const numericValue = Number(value);
  return Number.isFinite(numericValue) ? `× ${numericValue.toFixed(6)}` : "—";
}

function errorMessage(error) {
  if (error && typeof error === "object") {
    const field = error.field ? `${error.field}: ` : "";
    if (error.message) {
      return `${field}${error.message}`;
    }
  }
  if (typeof error === "string") {
    try {
      return errorMessage(JSON.parse(error));
    } catch {
      return error;
    }
  }
  return "계산 중 알 수 없는 오류가 발생했습니다.";
}

function warningText(warning) {
  if (typeof warning === "string") {
    return warning;
  }
  if (warning && typeof warning === "object") {
    const code = warning.code ? `[${warning.code}] ` : "";
    return `${code}${warning.message ?? warning.reason ?? JSON.stringify(warning)}`;
  }
  return String(warning);
}

function setEngineState(state, message) {
  engineState.dataset.state = state;
  engineStateText.textContent = message;
}

function setState(node, state, message) {
  node.dataset.state = state;
  node.textContent = message;
}

function setMessage(node, message = "") {
  node.textContent = message;
  node.hidden = message.length === 0;
}

function setPartyBusy(isBusy) {
  partyBusy = isBusy;
  partyResultPanel.setAttribute("aria-busy", String(isBusy));
  partyButton.disabled = !engineReady || isBusy;
  partyButtonLabel.textContent = isBusy ? "파티 시뮬레이션 중" : engineReady ? "파티 로테이션 시뮬레이션" : "엔진 준비 중";
}

function partySlotElement(slotIndex, suffix) {
  return element(`party-slot-${slotIndex + 1}-${suffix}`);
}

function characterDefinition(characterKey) {
  return PARTY_CHARACTERS.find((character) => character.key === characterKey);
}

function characterName(characterKey) {
  return characterDefinition(characterKey)?.name ?? characterKey ?? "알 수 없음";
}

function initializePartySelects() {
  for (let slotIndex = 0; slotIndex < PARTY_SLOT_COUNT; slotIndex += 1) {
    const select = partySlotElement(slotIndex, "character");
    select.replaceChildren();
    for (const character of PARTY_CHARACTERS) {
      const option = document.createElement("option");
      option.value = character.key;
      option.textContent = `${character.name} · ${character.actionLabel}`;
      option.selected = character.key === PARTY_DEFAULT_CHARACTERS[slotIndex];
      select.append(option);
    }
  }
  updatePartyActionLabels();
  updateDuplicateValidity();
}

function updatePartyActionLabels() {
  for (let slotIndex = 0; slotIndex < PARTY_SLOT_COUNT; slotIndex += 1) {
    const definition = characterDefinition(partySlotElement(slotIndex, "character").value);
    element(`party-slot-${slotIndex + 1}-action`).textContent = definition?.actionLabel ?? "지원하지 않음";
  }
}

function updateDuplicateValidity() {
  const selects = Array.from({ length: PARTY_SLOT_COUNT }, (_, slotIndex) => partySlotElement(slotIndex, "character"));
  const keys = selects.map((select) => select.value);
  for (const select of selects) {
    const duplicated = keys.filter((key) => key === select.value).length > 1;
    select.setCustomValidity(duplicated ? "파티 슬롯마다 서로 다른 캐릭터를 선택하세요." : "");
  }
}

function buildPartyMember(slotIndex) {
  return {
    characterKey: partySlotElement(slotIndex, "character").value,
    attackerLevel: readFiniteNumber(`party-slot-${slotIndex + 1}-attacker-level`),
    constellation: readFiniteNumber(`party-slot-${slotIndex + 1}-constellation`),
    talentLevel: readFiniteNumber(`party-slot-${slotIndex + 1}-talent-level`),
    totalAttack: readFiniteNumber(`party-slot-${slotIndex + 1}-total-attack`),
    maxHealth: readFiniteNumber(`party-slot-${slotIndex + 1}-max-health`),
    applicableDamageBonusPercent: readFiniteNumber(`party-slot-${slotIndex + 1}-damage-bonus`),
    critRatePercent: readFiniteNumber(`party-slot-${slotIndex + 1}-crit-rate`),
    critDamagePercent: readFiniteNumber(`party-slot-${slotIndex + 1}-crit-damage`),
  };
}

function buildPartyTarget() {
  const resistances = {};
  for (const damageElement of RESISTANCE_ELEMENTS) {
    resistances[damageElement] = {
      baseResistancePercent: readFiniteNumber(`party-resistance-${damageElement}-base`),
      resistanceReductionPercent: readFiniteNumber(`party-resistance-${damageElement}-reduction`),
    };
  }
  return {
    enemyLevel: readFiniteNumber("party-target-enemy-level"),
    targetDamageReductionPercent: readFiniteNumber("party-target-reduction"),
    defenseReductionPercent: readFiniteNumber("party-target-defense-reduction"),
    defenseIgnorePercent: readFiniteNumber("party-target-defense-ignore"),
    resistances,
  };
}

function buildPartyRotation(members) {
  const rotation = [];
  members.forEach((member, slotIndex) => {
    if (slotIndex > 0) {
      rotation.push({ actorSlot: slotIndex - 1, kind: "swap", toSlot: slotIndex });
    }
    const definition = characterDefinition(member.characterKey);
    const action = { actorSlot: slotIndex, kind: definition.kind };
    if (definition.variant !== undefined) {
      action.variant = definition.variant;
    }
    rotation.push(action);
  });
  return rotation;
}

function buildPartyRequest() {
  const members = Array.from({ length: PARTY_SLOT_COUNT }, (_, slotIndex) => buildPartyMember(slotIndex));
  return {
    schemaVersion: 1,
    initialActiveSlot: 0,
    measurementEndFrame: readFiniteNumber("party-measurement-end-frame"),
    members,
    target: buildPartyTarget(),
    rotation: buildPartyRotation(members),
  };
}

function createProgressRow({ label, detail, percent, className = "contribution-row" }) {
  const row = document.createElement("div");
  row.className = className;
  const heading = document.createElement("div");
  const title = document.createElement("strong");
  const stats = document.createElement("span");
  title.textContent = label;
  stats.textContent = detail;
  heading.append(title, stats);
  const track = document.createElement("div");
  track.className = "damage-track";
  const bar = document.createElement("span");
  const numericPercent = Number(percent);
  bar.style.width = `${Math.min(100, Math.max(0, Number.isFinite(numericPercent) ? numericPercent : 0))}%`;
  track.append(bar);
  row.append(heading, track);
  return row;
}

function renderPartyCharacters(characters) {
  const container = element("party-character-contributions");
  container.replaceChildren();
  const normalized = Array.isArray(characters) ? characters : [];
  if (normalized.length === 0) {
    const empty = document.createElement("p");
    empty.className = "empty-state";
    empty.textContent = "캐릭터 기여도 집계가 응답에 없습니다.";
    container.append(empty);
    return;
  }
  for (const character of normalized) {
    container.append(createProgressRow({
      label: `${Number(character.slot) + 1}번 · ${character.name ?? characterName(character.characterKey)}`,
      detail: `${formatNumber(character.totalDamage)} · ${character.hitCount ?? "—"}타 · ${formatNumber(character.sharePercent)}%`,
      percent: character.sharePercent,
    }));
  }
}

function renderPartyDamageSources(damageSources) {
  const container = element("party-damage-sources");
  container.replaceChildren();
  const normalized = Array.isArray(damageSources) ? damageSources : [];
  if (normalized.length === 0) {
    const empty = document.createElement("p");
    empty.className = "empty-state";
    empty.textContent = "피해원 집계가 응답에 없습니다.";
    container.append(empty);
    return;
  }
  for (const source of normalized) {
    const owner = source.ownerSlot === undefined ? "" : `${Number(source.ownerSlot) + 1}번 · `;
    container.append(createProgressRow({
      label: `${owner}${sourceLabel(source.sourceKey)}`,
      detail: `${formatNumber(source.totalDamage)} · ${source.hitCount ?? "—"}타 · ${formatNumber(source.sharePercent)}%`,
      percent: source.sharePercent,
      className: "damage-source-row",
    }));
  }
}

function appendTableRow(body, values, damageCellIndex = -1) {
  const row = document.createElement("tr");
  values.forEach((value, index) => {
    const cell = document.createElement("td");
    cell.textContent = value;
    if (index === damageCellIndex) {
      cell.className = "damage-cell";
    }
    row.append(cell);
  });
  body.append(row);
}

function renderPartyHits(hits, characters) {
  const body = element("party-hit-timeline");
  body.replaceChildren();
  const normalized = Array.isArray(hits) ? hits : [];
  const partyCharacters = Array.isArray(characters) ? characters : [];
  element("party-hit-count").textContent = `${normalized.length} hits`;
  if (normalized.length === 0) {
    appendTableRow(body, ["피해 타임라인이 응답에 없습니다."], -1);
    body.lastElementChild.firstElementChild.colSpan = 6;
    body.lastElementChild.firstElementChild.className = "empty-cell";
    return;
  }
  normalized.forEach((hit, index) => {
    const owner = partyCharacters.find((character) => Number(character.slot) === Number(hit.ownerSlot));
    const ownerLabel = `${Number(hit.ownerSlot) + 1}번 · ${owner?.name ?? owner?.characterKey ?? "—"}`;
    appendTableRow(body, [
      String(index + 1),
      hit.timeSeconds === undefined ? `${hit.frame ?? "—"}f` : `${formatNumber(hit.timeSeconds)}초`,
      ownerLabel,
      `${sourceLabel(hit.sourceKey)} · action ${hit.actionIndex ?? "—"}`,
      hit.element ?? "—",
      formatNumber(hit.expectedDamage),
    ], 5);
  });
}

function renderRotationRecords(records) {
  const body = element("party-rotation-records");
  body.replaceChildren();
  const normalized = Array.isArray(records) ? records : [];
  element("party-rotation-count").textContent = `${normalized.length} records`;
  if (normalized.length === 0) {
    appendTableRow(body, ["로테이션 기록이 응답에 없습니다."], -1);
    body.lastElementChild.firstElementChild.colSpan = 5;
    body.lastElementChild.firstElementChild.className = "empty-cell";
    return;
  }
  normalized.forEach((record, index) => {
    const start = record.startFrame ?? record.frame ?? record.scheduledFrame ?? "—";
    const end = record.endFrame;
    const frameLabel = end === undefined ? `${start}f` : `${start}–${end}f`;
    const slot = record.actorSlot ?? record.slot;
    const actionKind = record.kind ?? record.actionKind ?? record.action ?? "—";
    let action = String(actionKind);
    if (actionKind === "swap" && record.toSlot !== undefined && record.toSlot !== null) {
      action = `swap → ${Number(record.toSlot) + 1}번`;
    } else if (actionKind === "wait" && record.waitFrames !== undefined && record.waitFrames !== null) {
      action = `wait ${record.waitFrames}f`;
    } else if (record.variant !== undefined && record.variant !== null) {
      action = `${action} · variant ${record.variant}`;
    }
    appendTableRow(body, [
      String(Number(record.actionIndex ?? index) + 1),
      frameLabel,
      slot === undefined ? "—" : `${Number(slot) + 1}번`,
      action,
      String(record.status ?? record.outcome ?? "recorded"),
    ]);
  });
}

function renderSourceLinks(listId, sourceUrls) {
  const list = element(listId);
  list.replaceChildren();
  for (const [index, url] of (Array.isArray(sourceUrls) ? sourceUrls : []).entries()) {
    if (typeof url !== "string" || !/^https:\/\//u.test(url)) {
      continue;
    }
    const item = document.createElement("li");
    const link = document.createElement("a");
    link.href = url;
    link.target = "_blank";
    link.rel = "noreferrer";
    link.textContent = `출처 ${index + 1} ↗`;
    item.append(link);
    list.append(item);
  }
}

function renderPartyVersions(versions, response) {
  element("party-game-version").textContent = versions?.gameVersion ?? "—";
  const characterData = Array.isArray(versions?.characterData) ? versions.characterData : [];
  element("party-data-version").textContent = characterData.length === 0
    ? "—"
    : characterData.map((entry) => `${entry.characterKey}: ${entry.dataVersion}`).join(" · ");
  element("party-engine-version").textContent = versions?.engineVersion ?? response.engineVersion ?? "—";
}

function renderPartyResult(response) {
  const result = response?.result;
  const summary = result?.summary;
  if (!result || !summary || !Number.isFinite(Number(summary.dps))) {
    throw new Error("WASM 응답에 유효한 파티 시뮬레이션 결과가 없습니다.");
  }
  element("party-dps").textContent = formatNumber(summary.dps);
  element("party-duration").textContent = `${formatNumber(summary.durationSeconds)}초`;
  element("party-total-damage").textContent = formatNumber(summary.totalDamage);
  element("party-max-hit").textContent = formatNumber(summary.maxHit);
  element("party-input-hash").textContent = String(result.inputHash ?? "—");
  element("party-scenario").textContent = result.scenarioKey ?? "—";
  renderPartyCharacters(result.characters);
  renderPartyDamageSources(result.damageSources);
  renderPartyHits(result.hits, result.characters);
  renderRotationRecords(result.rotationRecords);
  renderWarningList(result.warnings, "party-warning-list", "party-warning-count");

  const coverage = result.coverage ?? response.coverage ?? {};
  element("party-coverage-status").textContent = coverage.status ?? "PARTIAL";
  renderCoverageList("party-implemented-list", coverage.implemented, "구현 항목 정보 없음");
  renderCoverageList("party-unsupported-list", coverage.unsupported, "미지원 항목 정보 없음");
  renderPartyVersions(result.versions ?? response.versions ?? {}, response);

  const provenance = result.provenance ?? response.provenance ?? {};
  element("party-provenance-status").textContent = provenance.status ?? "—";
  element("party-provenance-date").textContent = provenance.accessedDate ?? "—";
  element("party-provenance-note").textContent = provenance.note ?? "출처 설명이 응답에 없습니다.";
  renderSourceLinks("party-source-list", provenance.sourceUrls);

  const ordering = result.ordering ?? response.ordering;
  element("party-ordering").textContent = ordering === undefined
    ? "순서 규칙 정보 없음"
    : typeof ordering === "string" ? ordering : JSON.stringify(ordering, null, 2);
}

async function runParty({ focusResult = true } = {}) {
  if (!engineReady || partyBusy) {
    return;
  }
  setMessage(partyFormMessage);
  updateDuplicateValidity();
  if (!partyForm.checkValidity()) {
    partyForm.reportValidity();
    return;
  }
  setPartyBusy(true);
  setState(partyResultState, "loading", "시뮬레이션 중");
  try {
    const response = normalizeResponse(await Promise.resolve(simulatePartyRotation(buildPartyRequest())));
    renderPartyResult(response);
    setState(partyResultState, "success", "완료");
    if (focusResult) {
      partyResultTitle.focus();
    }
  } catch (error) {
    setMessage(partyFormMessage, errorMessage(error));
    setState(partyResultState, "error", "오류");
  } finally {
    setPartyBusy(false);
  }
}

function restorePartySample() {
  PARTY_SAMPLE.members.forEach((member, slotIndex) => {
    partySlotElement(slotIndex, "character").value = member.characterKey;
    partySlotElement(slotIndex, "attacker-level").value = String(member.attackerLevel);
    partySlotElement(slotIndex, "constellation").value = String(member.constellation);
    partySlotElement(slotIndex, "talent-level").value = String(member.talentLevel);
    partySlotElement(slotIndex, "total-attack").value = String(member.totalAttack);
    partySlotElement(slotIndex, "max-health").value = String(member.maxHealth);
    partySlotElement(slotIndex, "damage-bonus").value = String(member.applicableDamageBonusPercent);
    partySlotElement(slotIndex, "crit-rate").value = String(member.critRatePercent);
    partySlotElement(slotIndex, "crit-damage").value = String(member.critDamagePercent);
  });
  element("party-measurement-end-frame").value = String(PARTY_SAMPLE.measurementEndFrame);
  element("party-target-enemy-level").value = String(PARTY_SAMPLE.target.enemyLevel);
  element("party-target-reduction").value = String(PARTY_SAMPLE.target.targetDamageReductionPercent);
  element("party-target-defense-reduction").value = String(PARTY_SAMPLE.target.defenseReductionPercent);
  element("party-target-defense-ignore").value = String(PARTY_SAMPLE.target.defenseIgnorePercent);
  for (const damageElement of RESISTANCE_ELEMENTS) {
    element(`party-resistance-${damageElement}-base`).value = String(PARTY_SAMPLE.target.baseResistancePercent);
    element(`party-resistance-${damageElement}-reduction`).value = String(PARTY_SAMPLE.target.resistanceReductionPercent);
  }
  updatePartyActionLabels();
  updateDuplicateValidity();
  setMessage(partyFormMessage);
  if (engineReady) {
    void runParty({ focusResult: false });
  }
}

function setFischlBusy(isBusy) {
  fischlBusy = isBusy;
  fischlResultPanel.setAttribute("aria-busy", String(isBusy));
  fischlButton.disabled = !engineReady || isBusy;
  fischlButtonLabel.textContent = isBusy ? "시뮬레이션 중" : engineReady ? "오즈 필드 시뮬레이션" : "엔진 준비 중";
}

function setDirectBusy(isBusy) {
  directBusy = isBusy;
  directResultPanel.setAttribute("aria-busy", String(isBusy));
  directButton.disabled = !engineReady || isBusy;
  directButtonLabel.textContent = isBusy ? "계산 중" : engineReady ? "Rust Core로 계산" : "엔진 준비 중";
}

function buildFischlRequest() {
  const request = { schemaVersion: 1 };
  for (const [key, id] of Object.entries(fischlInputIds)) {
    request[key] = readFiniteNumber(id);
  }
  return request;
}

function sourceLabel(sourceKey) {
  const labels = {
    "fischl.skill.summon": "밤을 순찰하는 그림자 · 소환 피해",
    "fischl.skill.ozAttack": "오즈 · 투사체",
    "bennett.burst.fantasticVoyage": "베넷 · 아름다운 여정",
    "xiangling.burst.initial1": "향릉 · 화륜 시작 1타",
    "xiangling.burst.initial2": "향릉 · 화륜 시작 2타",
    "xiangling.burst.initial3": "향릉 · 화륜 시작 3타",
    "xiangling.burst.pyronado": "향릉 · 화륜 회전",
    "sucrose.skill.press": "설탕 · 풍령 작성 · 육삼공팔",
    "xingqiu.skill.hit1": "행추 · 고화검 · 첫 타",
    "xingqiu.skill.hit2": "행추 · 고화검 · 두 번째 타",
    "nahida.skill.press": "나히다 · 너른 헤아림 · 짧은 터치",
    "zhongli.burst.planetBefall": "종려 · 천성",
  };
  return labels[sourceKey] ?? sourceKey ?? "알 수 없는 피해원";
}

function renderWarningList(warnings, listId, countId) {
  const normalized = Array.isArray(warnings) ? warnings : warnings ? [warnings] : [];
  const list = element(listId);
  list.replaceChildren();
  element(countId).textContent = String(normalized.length);
  if (normalized.length === 0) {
    const item = document.createElement("li");
    item.className = "empty-warning no-warning";
    item.textContent = "Core 경고 없음.";
    list.append(item);
    return;
  }
  for (const warning of normalized) {
    const item = document.createElement("li");
    item.textContent = warningText(warning);
    list.append(item);
  }
}

function renderDamageSources(damageSources) {
  const container = element("fischl-damage-sources");
  container.replaceChildren();
  if (!Array.isArray(damageSources) || damageSources.length === 0) {
    const empty = document.createElement("p");
    empty.className = "empty-state";
    empty.textContent = "피해원 집계가 응답에 없습니다.";
    container.append(empty);
    return;
  }
  for (const source of damageSources) {
    const row = document.createElement("div");
    row.className = "damage-source-row";
    const heading = document.createElement("div");
    const label = document.createElement("strong");
    const stats = document.createElement("span");
    const share = Number(source.sharePercent);
    label.textContent = sourceLabel(source.sourceKey);
    stats.textContent = `${formatNumber(source.totalDamage)} · ${source.hitCount ?? "—"}타 · ${formatNumber(share)}%`;
    heading.append(label, stats);
    const track = document.createElement("div");
    track.className = "damage-track";
    const bar = document.createElement("span");
    bar.style.width = `${Math.min(100, Math.max(0, Number.isFinite(share) ? share : 0))}%`;
    track.append(bar);
    row.append(heading, track);
    container.append(row);
  }
}

function renderHits(hits) {
  const body = element("fischl-hit-timeline");
  body.replaceChildren();
  const normalized = Array.isArray(hits) ? hits : [];
  element("fischl-hit-count").textContent = `${normalized.length} hits`;
  if (normalized.length === 0) {
    const row = document.createElement("tr");
    const cell = document.createElement("td");
    cell.colSpan = 5;
    cell.className = "empty-cell";
    cell.textContent = "피해 타임라인이 응답에 없습니다.";
    row.append(cell);
    body.append(row);
    return;
  }
  normalized.forEach((hit, index) => {
    const row = document.createElement("tr");
    const values = [
      String(index + 1),
      `${formatNumber(hit.timeSeconds)}초`,
      sourceLabel(hit.sourceKey),
      `${formatNumber(hit.multiplierPercent)}%`,
      formatNumber(hit.expectedDamage),
    ];
    values.forEach((value, cellIndex) => {
      const cell = document.createElement("td");
      cell.textContent = value;
      if (cellIndex === 4) {
        cell.className = "damage-cell";
      }
      row.append(cell);
    });
    body.append(row);
  });
}

function renderCoverageList(id, entries, emptyText) {
  const list = element(id);
  list.replaceChildren();
  const normalized = Array.isArray(entries) ? entries : [];
  if (normalized.length === 0) {
    const item = document.createElement("li");
    item.textContent = emptyText;
    list.append(item);
    return;
  }
  for (const entry of normalized) {
    const item = document.createElement("li");
    item.textContent = String(entry);
    list.append(item);
  }
}

function renderSources(sourceUrls) {
  const list = element("fischl-source-list");
  list.replaceChildren();
  for (const [index, url] of (Array.isArray(sourceUrls) ? sourceUrls : []).entries()) {
    if (typeof url !== "string" || !/^https:\/\//u.test(url)) {
      continue;
    }
    const item = document.createElement("li");
    const link = document.createElement("a");
    link.href = url;
    link.target = "_blank";
    link.rel = "noreferrer";
    link.textContent = `출처 ${index + 1} ↗`;
    item.append(link);
    list.append(item);
  }
}

function renderFischlResult(response) {
  const result = response?.result;
  const summary = result?.summary;
  if (!result || !summary || !Number.isFinite(Number(summary.dps))) {
    throw new Error("WASM 응답에 유효한 피슬 시뮬레이션 결과가 없습니다.");
  }
  element("fischl-dps").textContent = formatNumber(summary.dps);
  element("fischl-duration").textContent = `${formatNumber(summary.durationSeconds)}초`;
  element("fischl-total-damage").textContent = formatNumber(summary.totalDamage);
  element("fischl-max-hit").textContent = formatNumber(summary.maxHit);
  element("fischl-input-hash").textContent = String(result.inputHash ?? "—");
  const versions = result.versions ?? response.versions ?? {};
  element("fischl-game-version").textContent = versions.gameVersion ?? "—";
  element("fischl-data-version").textContent = versions.dataVersion ?? "—";
  element("fischl-scenario").textContent = result.scenarioKey ?? "—";
  renderDamageSources(result.damageSources);
  renderHits(result.hits);
  renderWarningList(result.warnings, "fischl-warning-list", "fischl-warning-count");

  const coverage = response.coverage ?? result.coverage ?? {};
  element("fischl-coverage-status").textContent = coverage.status ?? "PARTIAL";
  renderCoverageList("fischl-implemented-list", coverage.implemented, "구현 항목 정보 없음");
  renderCoverageList("fischl-unsupported-list", coverage.unsupported, "미지원 항목 정보 없음");

  const provenance = response.provenance ?? result.provenance ?? {};
  element("fischl-provenance-status").textContent = provenance.status ?? "—";
  element("fischl-provenance-date").textContent = provenance.accessedDate ?? "—";
  element("fischl-provenance-note").textContent = provenance.note ?? "출처 설명이 응답에 없습니다.";
  renderSources(provenance.sourceUrls);
}

async function runFischl({ focusResult = true } = {}) {
  if (!engineReady || fischlBusy) {
    return;
  }
  setMessage(fischlFormMessage);
  if (!fischlForm.checkValidity()) {
    fischlForm.reportValidity();
    return;
  }
  setFischlBusy(true);
  setState(fischlResultState, "loading", "시뮬레이션 중");
  try {
    const response = normalizeResponse(await Promise.resolve(simulateFischlOz(buildFischlRequest())));
    renderFischlResult(response);
    setState(fischlResultState, "success", "완료");
    if (focusResult) {
      fischlResultTitle.focus();
    }
  } catch (error) {
    setMessage(fischlFormMessage, errorMessage(error));
    setState(fischlResultState, "error", "오류");
  } finally {
    setFischlBusy(false);
  }
}

function restoreFischlSample() {
  for (const [key, value] of Object.entries(FISCHL_SAMPLE)) {
    element(fischlInputIds[key]).value = String(value);
  }
  setMessage(fischlFormMessage);
  if (engineReady) {
    void runFischl({ focusResult: false });
  }
}

function buildDirectRequest() {
  return {
    schemaVersion: 1,
    attackerLevel: readFiniteNumber(directInputIds.attackerLevel),
    enemyLevel: readFiniteNumber(directInputIds.enemyLevel),
    baseTerms: [{
      scalingStat: element(directInputIds.scalingStat).value,
      statValue: readFiniteNumber(directInputIds.statValue),
      multiplierPercent: readFiniteNumber(directInputIds.multiplierPercent),
      baseDamageMultiplierPercent: readFiniteNumber(directInputIds.baseDamageMultiplierPercent),
    }],
    additiveBaseDamage: readFiniteNumber(directInputIds.additiveBaseDamage),
    damageBonusPercent: readFiniteNumber(directInputIds.damageBonusPercent),
    targetDamageReductionPercent: readFiniteNumber(directInputIds.targetDamageReductionPercent),
    critRatePercent: readFiniteNumber(directInputIds.critRatePercent),
    critDamagePercent: readFiniteNumber(directInputIds.critDamagePercent),
    defenseReductionPercent: readFiniteNumber(directInputIds.defenseReductionPercent),
    defenseIgnorePercent: readFiniteNumber(directInputIds.defenseIgnorePercent),
    baseResistancePercent: readFiniteNumber(directInputIds.baseResistancePercent),
    resistanceReductionPercent: readFiniteNumber(directInputIds.resistanceReductionPercent),
  };
}

function renderDirectProvenance(response) {
  const provenance = response.provenance ?? {};
  const formula = provenance.formula ?? {};
  const inputs = provenance.inputs ?? provenance.input ?? {};
  element("knowledge-status").textContent = formula.status ?? provenance.status ?? "KNOWN";
  element("provenance-formula").textContent = formula.status ?? provenance.status ?? "KNOWN";
  element("provenance-input").textContent = inputs.status ?? "USER_INPUT";
  element("provenance-date").textContent = formula.accessedDate ?? formula.checkedAt ?? "—";
  element("engine-version").textContent = response.engineVersion ?? "—";
  const sourceUrl = formula.sourceUrl ?? formula.reference;
  if (typeof sourceUrl === "string" && /^https:\/\//u.test(sourceUrl)) {
    element("source-link").href = sourceUrl;
  }
}

function isDirectSample(request) {
  const term = request.baseTerms[0];
  return request.attackerLevel === DIRECT_SAMPLE.attackerLevel &&
    request.enemyLevel === DIRECT_SAMPLE.enemyLevel &&
    term.scalingStat === DIRECT_SAMPLE.scalingStat &&
    term.statValue === DIRECT_SAMPLE.statValue &&
    term.multiplierPercent === DIRECT_SAMPLE.multiplierPercent &&
    term.baseDamageMultiplierPercent === DIRECT_SAMPLE.baseDamageMultiplierPercent &&
    request.additiveBaseDamage === DIRECT_SAMPLE.additiveBaseDamage &&
    request.damageBonusPercent === DIRECT_SAMPLE.damageBonusPercent &&
    request.targetDamageReductionPercent === DIRECT_SAMPLE.targetDamageReductionPercent &&
    request.critRatePercent === DIRECT_SAMPLE.critRatePercent &&
    request.critDamagePercent === DIRECT_SAMPLE.critDamagePercent &&
    request.defenseReductionPercent === DIRECT_SAMPLE.defenseReductionPercent &&
    request.defenseIgnorePercent === DIRECT_SAMPLE.defenseIgnorePercent &&
    request.baseResistancePercent === DIRECT_SAMPLE.baseResistancePercent &&
    request.resistanceReductionPercent === DIRECT_SAMPLE.resistanceReductionPercent;
}

function renderDirectResult(response, request) {
  const calculation = response.result;
  const breakdown = calculation?.breakdown;
  if (!calculation || !breakdown || !Number.isFinite(Number(calculation.finalDamage))) {
    throw new Error("WASM 응답에 유효한 단일 타격 결과가 없습니다.");
  }
  element("final-damage").textContent = formatNumber(calculation.finalDamage, { precise: true });
  element("factor-base").textContent = formatNumber(breakdown.baseDamageSum, { precise: true });
  element("factor-additive").textContent = formatNumber(breakdown.additiveBaseDamage, { precise: true });
  element("factor-damage").textContent = formatFactor(breakdown.damageMultiplier);
  element("factor-crit").textContent = formatFactor(breakdown.crit?.factor);
  element("factor-defense").textContent = formatFactor(breakdown.defense?.factor);
  element("effective-resistance").textContent = `${formatNumber(breakdown.resistance?.effectiveResistancePercent, { precise: true })}%`;
  element("factor-resistance").textContent = formatFactor(breakdown.resistance?.factor);
  element("resistance-branch").textContent = breakdown.resistance?.branch ?? "—";
  renderWarningList(calculation.warnings ?? response.warnings, "warning-list", "warning-count");
  renderDirectProvenance(response);
  const finalDamage = Number(calculation.finalDamage);
  const sampleCheck = element("sample-check");
  if (isDirectSample(request)) {
    const matches = Math.abs(finalDamage - DIRECT_SAMPLE_RESULT) <= 1e-9;
    sampleCheck.dataset.state = matches ? "verified" : "mismatch";
    sampleCheck.textContent = matches ? "검증 예제 일치 · 4,050" : `검증 예제 불일치 · 반환 ${formatNumber(finalDamage, { precise: true })}`;
  } else {
    sampleCheck.dataset.state = "custom";
    sampleCheck.textContent = "사용자 입력 계산 완료";
  }
}

async function runDirect({ focusResult = true } = {}) {
  if (!engineReady || directBusy) {
    return;
  }
  setMessage(directFormMessage);
  if (!directForm.checkValidity()) {
    directForm.reportValidity();
    return;
  }
  setDirectBusy(true);
  setState(directResultState, "loading", "계산 중");
  try {
    const request = buildDirectRequest();
    const response = normalizeResponse(await Promise.resolve(calculateDirectHit(request)));
    renderDirectResult(response, request);
    setState(directResultState, "success", "완료");
    if (focusResult) {
      directResultTitle.focus();
    }
  } catch (error) {
    setMessage(directFormMessage, errorMessage(error));
    setState(directResultState, "error", "오류");
  } finally {
    setDirectBusy(false);
  }
}

function restoreDirectSample() {
  for (const [key, value] of Object.entries(DIRECT_SAMPLE)) {
    element(directInputIds[key]).value = String(value);
  }
  setMessage(directFormMessage);
  if (engineReady) {
    void runDirect({ focusResult: false });
  }
}

initializePartySelects();

partyForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void runParty();
});
partyForm.addEventListener("input", () => {
  updatePartyActionLabels();
  updateDuplicateValidity();
  if (partyResultState.dataset.state === "success") {
    setState(partyResultState, "stale", "입력 변경됨");
  }
});
partyResetButton.addEventListener("click", restorePartySample);

fischlForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void runFischl();
});
fischlForm.addEventListener("input", () => {
  if (fischlResultState.dataset.state === "success") {
    setState(fischlResultState, "stale", "입력 변경됨");
  }
});
fischlResetButton.addEventListener("click", restoreFischlSample);

directForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void runDirect();
});
directForm.addEventListener("input", () => {
  if (directResultState.dataset.state === "success") {
    setState(directResultState, "stale", "변경됨");
    element("sample-check").dataset.state = "stale";
    element("sample-check").textContent = "입력값이 변경되었습니다. 다시 계산하세요.";
  }
});
directResetButton.addEventListener("click", restoreDirectSample);

document.querySelector('a[href="#direct-hit-lab"]')?.addEventListener("click", () => {
  document.querySelector("#direct-hit-lab").open = true;
});

async function start() {
  try {
    await init();
    engineReady = true;
    setEngineState("ready", "Rust WASM 준비됨");
    setPartyBusy(false);
    setFischlBusy(false);
    setDirectBusy(false);
    await Promise.all([
      runParty({ focusResult: false }),
      runFischl({ focusResult: false }),
      runDirect({ focusResult: false }),
    ]);
  } catch (error) {
    engineReady = false;
    setEngineState("error", "Rust WASM 로드 실패");
    setState(partyResultState, "error", "사용 불가");
    setState(fischlResultState, "error", "사용 불가");
    setState(directResultState, "error", "사용 불가");
    setPartyBusy(false);
    setFischlBusy(false);
    setDirectBusy(false);
    const message = `계산 엔진을 불러오지 못했습니다. ${errorMessage(error)}`;
    setMessage(partyFormMessage, message);
    setMessage(fischlFormMessage, message);
    setMessage(directFormMessage, message);
  }
}

void start();
