import init, { calculateDirectHit } from "./pkg/simulation_wasm.js";

const SAMPLE_INPUT = Object.freeze({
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

const SAMPLE_RESULT = 4050;
const numberFormatter = new Intl.NumberFormat("ko-KR", {
  maximumFractionDigits: 6,
});

const form = document.querySelector("#direct-hit-form");
const calculateButton = document.querySelector("#calculate-button");
const calculateButtonLabel = document.querySelector("#calculate-button-label");
const resetButton = document.querySelector("#reset-button");
const engineState = document.querySelector("#engine-state");
const engineStateText = document.querySelector("#engine-state-text");
const resultPanel = document.querySelector(".result-panel");
const resultTitle = document.querySelector("#result-title");
const resultState = document.querySelector("#result-state");
const formMessage = document.querySelector("#form-message");

const inputIds = Object.freeze({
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

let engineReady = false;
let calculationInProgress = false;

function element(id) {
  return document.getElementById(id);
}

function readFiniteNumber(key) {
  const input = element(inputIds[key]);
  const value = Number(input.value);

  if (!Number.isFinite(value)) {
    throw new Error(`${input.labels?.[0]?.textContent ?? key}에 유효한 숫자를 입력하세요.`);
  }

  return value;
}

function buildRequest() {
  return {
    schemaVersion: 1,
    attackerLevel: readFiniteNumber("attackerLevel"),
    enemyLevel: readFiniteNumber("enemyLevel"),
    baseTerms: [
      {
        scalingStat: element(inputIds.scalingStat).value,
        statValue: readFiniteNumber("statValue"),
        multiplierPercent: readFiniteNumber("multiplierPercent"),
        baseDamageMultiplierPercent: readFiniteNumber("baseDamageMultiplierPercent"),
      },
    ],
    additiveBaseDamage: readFiniteNumber("additiveBaseDamage"),
    damageBonusPercent: readFiniteNumber("damageBonusPercent"),
    targetDamageReductionPercent: readFiniteNumber("targetDamageReductionPercent"),
    critRatePercent: readFiniteNumber("critRatePercent"),
    critDamagePercent: readFiniteNumber("critDamagePercent"),
    defenseReductionPercent: readFiniteNumber("defenseReductionPercent"),
    defenseIgnorePercent: readFiniteNumber("defenseIgnorePercent"),
    baseResistancePercent: readFiniteNumber("baseResistancePercent"),
    resistanceReductionPercent: readFiniteNumber("resistanceReductionPercent"),
  };
}

function setEngineState(state, message) {
  engineState.dataset.state = state;
  engineStateText.textContent = message;
}

function setResultState(state, message) {
  resultState.dataset.state = state;
  resultState.textContent = message;
}

function setFormMessage(message = "") {
  formMessage.textContent = message;
  formMessage.hidden = message.length === 0;
}

function setBusy(isBusy) {
  calculationInProgress = isBusy;
  resultPanel.setAttribute("aria-busy", String(isBusy));
  calculateButton.disabled = !engineReady || isBusy;
  calculateButtonLabel.textContent = isBusy ? "계산 중" : engineReady ? "Rust Core로 계산" : "엔진 준비 중";
}

function formatNumber(value) {
  const numericValue = Number(value);
  return Number.isFinite(numericValue) ? numberFormatter.format(numericValue) : "—";
}

function formatFactor(value) {
  const numericValue = Number(value);
  return Number.isFinite(numericValue) ? `× ${numericValue.toFixed(6)}` : "—";
}

function normalizeResponse(rawResponse) {
  if (typeof rawResponse === "string") {
    return JSON.parse(rawResponse);
  }

  return rawResponse;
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

function renderWarnings(warnings) {
  const list = element("warning-list");
  list.replaceChildren();
  element("warning-count").textContent = String(warnings.length);

  if (warnings.length === 0) {
    const item = document.createElement("li");
    item.className = "empty-warning no-warning";
    item.textContent = "Core 경고 없음.";
    list.append(item);
    return;
  }

  for (const warning of warnings) {
    const item = document.createElement("li");
    item.textContent = warningText(warning);
    list.append(item);
  }
}

function renderProvenance(response) {
  const provenance = response.provenance ?? response.result?.provenance ?? {};
  const formula = provenance.formula ?? {};
  const inputs = provenance.inputs ?? provenance.input ?? {};
  const formulaStatus = formula.status ?? provenance.status ?? "KNOWN";
  const inputStatus = inputs.status ?? "USER_INPUT";
  const checkedAt = formula.accessedDate ?? formula.checkedAt ?? provenance.checkedAt ?? "—";
  const sourceUrl = formula.sourceUrl ?? formula.reference;

  element("knowledge-status").textContent = formulaStatus;
  element("provenance-formula").textContent = formulaStatus;
  element("provenance-input").textContent = inputStatus;
  element("provenance-date").textContent = checkedAt;
  element("engine-version").textContent = response.engineVersion ?? "—";

  if (typeof sourceUrl === "string" && /^https:\/\//u.test(sourceUrl)) {
    element("source-link").href = sourceUrl;
  }
}

function isSampleRequest(request) {
  const term = request.baseTerms[0];
  return (
    request.attackerLevel === SAMPLE_INPUT.attackerLevel &&
    request.enemyLevel === SAMPLE_INPUT.enemyLevel &&
    term.scalingStat === SAMPLE_INPUT.scalingStat &&
    term.statValue === SAMPLE_INPUT.statValue &&
    term.multiplierPercent === SAMPLE_INPUT.multiplierPercent &&
    term.baseDamageMultiplierPercent === SAMPLE_INPUT.baseDamageMultiplierPercent &&
    request.additiveBaseDamage === SAMPLE_INPUT.additiveBaseDamage &&
    request.damageBonusPercent === SAMPLE_INPUT.damageBonusPercent &&
    request.targetDamageReductionPercent === SAMPLE_INPUT.targetDamageReductionPercent &&
    request.critRatePercent === SAMPLE_INPUT.critRatePercent &&
    request.critDamagePercent === SAMPLE_INPUT.critDamagePercent &&
    request.defenseReductionPercent === SAMPLE_INPUT.defenseReductionPercent &&
    request.defenseIgnorePercent === SAMPLE_INPUT.defenseIgnorePercent &&
    request.baseResistancePercent === SAMPLE_INPUT.baseResistancePercent &&
    request.resistanceReductionPercent === SAMPLE_INPUT.resistanceReductionPercent
  );
}

function renderResult(response, request) {
  const calculation = response.result;
  const breakdown = calculation?.breakdown;

  if (!calculation || !breakdown || !Number.isFinite(Number(calculation.finalDamage))) {
    throw new Error("WASM 응답에 유효한 계산 결과가 없습니다.");
  }

  element("final-damage").textContent = formatNumber(calculation.finalDamage);
  element("factor-base").textContent = formatNumber(breakdown.baseDamageSum);
  element("factor-additive").textContent = formatNumber(breakdown.additiveBaseDamage);
  element("factor-damage").textContent = formatFactor(breakdown.damageMultiplier);
  element("factor-crit").textContent = formatFactor(breakdown.crit?.factor);
  element("factor-defense").textContent = formatFactor(breakdown.defense?.factor);
  element("effective-resistance").textContent = `${formatNumber(breakdown.resistance?.effectiveResistancePercent)}%`;
  element("factor-resistance").textContent = formatFactor(breakdown.resistance?.factor);
  element("resistance-branch").textContent = breakdown.resistance?.branch ?? "—";

  const warnings = calculation.warnings ?? response.warnings ?? [];
  renderWarnings(Array.isArray(warnings) ? warnings : [warnings]);
  renderProvenance(response);

  const finalDamage = Number(calculation.finalDamage);
  const sampleCheck = element("sample-check");
  if (isSampleRequest(request)) {
    const matchesSample = Math.abs(finalDamage - SAMPLE_RESULT) <= 1e-9;
    sampleCheck.dataset.state = matchesSample ? "verified" : "mismatch";
    sampleCheck.textContent = matchesSample
      ? "검증 예제 일치 · 4,050"
      : `검증 예제 불일치 · 예상 4,050 / 반환 ${formatNumber(finalDamage)}`;
  } else {
    sampleCheck.dataset.state = "custom";
    sampleCheck.textContent = "사용자 입력 계산 완료";
  }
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

async function runCalculation({ focusResult = true } = {}) {
  if (!engineReady || calculationInProgress) {
    return;
  }

  setFormMessage();
  if (!form.checkValidity()) {
    form.reportValidity();
    return;
  }

  setBusy(true);
  setResultState("loading", "계산 중");

  try {
    const request = buildRequest();
    const response = normalizeResponse(await Promise.resolve(calculateDirectHit(request)));
    renderResult(response, request);
    setResultState("success", "완료");
    if (focusResult) {
      resultTitle.focus({ preventScroll: true });
      resultPanel.scrollIntoView({ block: "start" });
    }
  } catch (error) {
    setFormMessage(errorMessage(error));
    setResultState("error", "오류");
  } finally {
    setBusy(false);
  }
}

function restoreSample() {
  for (const [key, value] of Object.entries(SAMPLE_INPUT)) {
    element(inputIds[key]).value = String(value);
  }

  setFormMessage();
  if (engineReady) {
    void runCalculation({ focusResult: false });
  }
}

form.addEventListener("submit", (event) => {
  event.preventDefault();
  void runCalculation();
});

form.addEventListener("input", () => {
  if (resultState.dataset.state === "success") {
    setResultState("stale", "변경됨");
    const sampleCheck = element("sample-check");
    sampleCheck.dataset.state = "stale";
    sampleCheck.textContent = "입력값이 변경되었습니다. 다시 계산하세요.";
  }
});

resetButton.addEventListener("click", restoreSample);

async function start() {
  try {
    await init();
    engineReady = true;
    setEngineState("ready", "Rust WASM 준비됨");
    setBusy(false);
    await runCalculation({ focusResult: false });
  } catch (error) {
    engineReady = false;
    setEngineState("error", "Rust WASM 로드 실패");
    setResultState("error", "사용 불가");
    setBusy(false);
    setFormMessage(`계산 엔진을 불러오지 못했습니다. ${errorMessage(error)}`);
  }
}

void start();
