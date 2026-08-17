# JH Genshin Sim

원신 전투를 60 FPS 정수 프레임과 결정적 이벤트 순서로 재현하는 브라우저용
시뮬레이터 프로젝트입니다. 현재 공개 앱은 검증된 일반 피해 공식으로
사용자 입력 한 타의 기대 피해와 모든 공식 인자를 계산합니다.

개발 프리뷰: <https://kumoh2.github.io/jh-genshin-sim/>

이 프로젝트의 우선순위는 다음과 같습니다.

> Correctness -> Explainability -> Testability -> Performance

## 현재 상태

- Phase 0 조사와 아키텍처 초안 완료
- Phase 1 순수 Rust 결정적 이벤트 엔진 구현 완료
- Phase 2의 첫 vertical slice인 비반응 직접 기대 피해 공식과 분해 구현
- 버전이 붙은 Rust WASM 어댑터와 Direct Hit Lab 브라우저 UI 구현
- GitHub Actions에서 Clippy, 테스트, WASM 타깃 호환성을 재검증
- Paimon+ 팀 선택 UX와 수평 누적 DPS 랭킹 차트 목표 문서화
- 실제 캐릭터 데이터, 액션 타이밍, ICD, 원소 게이지, 반응, 에너지는 후속
  Phase에서 출처별 테스트와 함께 구현
- 완전한 React 파티/로테이션 UI는 Core 검증 후 구현

현재 앱은 완성된 파티 DPS 계산기가 아닙니다. 실제 캐릭터를 가장하지 않는
사용자 입력/합성 검증값만 받으며, 구현되지 않은 메커니즘을 임의의 값으로
대신하지 않습니다.

## 목표 API

```text
simulate(team, builds, rotation, enemy, simulation_config)
    -> SimulationResult
```

Core는 입력이 수동 UI, 향후 파티 탐색기, 로테이션 탐색기 중 어디에서
생성됐는지 알지 못합니다.

최종 결과 화면은 캐릭터별 기여도를 누적한 수평 DPS 차트로 즉시 보여주며,
각 막대에서 피해 기록·반응·에너지·버프·공식 Trace까지 내려갈 수 있게
설계합니다.

## 문서

- [아키텍처](docs/architecture.md)
- [1회 시뮬레이션 흐름](docs/simulation-flow.md)
- [데이터 모델](docs/data-model.md)
- [단계별 구현 계획](docs/implementation-plan.md)
- [테스트 전략](docs/testing-strategy.md)
- [DPS 결과·랭킹 UI](docs/ui-dps-ranking.md)
- [전투 메커니즘 체크리스트](docs/mechanics-checklist.md)
- [gcsim 구조 조사](docs/research/gcsim-architecture.md)
- [KQM 전투 메커니즘 조사](docs/research/kqm-combat-mechanics.md)
- [Paimon+ 팀 빌더 조사](docs/research/paimon-plus-team-builder.md)

## 개발

```bash
cargo test --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo check --workspace --target wasm32-unknown-unknown --locked

wasm-pack build crates/simulation-wasm --target web --release \
  --out-dir ../../site/pkg --out-name simulation_wasm -- --locked
```

Rust Core는 브라우저 API를 사용하지 않습니다. `simulation-wasm`은 전송 DTO와
단위 변환만 담당하고 브라우저와 native 테스트가 동일한 Core 공식을 사용합니다.

## 라이선스와 출처

프로젝트 코드는 MIT License입니다. gcsim 코드를 복사하지 않고 동작 개념을
독립적으로 설계했습니다. 조사 출처와 제3자 고지는 [NOTICE.md](NOTICE.md)와
각 연구 문서에 기록합니다.
