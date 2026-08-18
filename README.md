# JH Genshin Sim

원신 전투를 60 FPS 정수 프레임과 결정적 이벤트 순서로 재현하는 브라우저용
시뮬레이터 프로젝트입니다. 현재 앱은 검증된 일반 피해 공식과 출처가 고정된
캐릭터 행동 슬라이스를 하나의 4인 파티 타임라인에서 계산합니다.

개발 프리뷰: <https://kumoh2.github.io/jh-genshin-sim/>

이 프로젝트의 우선순위는 다음과 같습니다.

> Correctness -> Explainability -> Testability -> Performance

## 현재 상태

- Phase 0 조사와 아키텍처 초안 완료
- Phase 1 순수 Rust 결정적 이벤트 엔진 구현 완료
- Phase 2의 첫 vertical slice인 비반응 직접 기대 피해 공식과 분해 구현
- gcsim v2.44.2에 고정한 7개 캐릭터 행동 슬라이스 구현
  - 피슬 C0 원소전투 스킬: 소환 1회와 Oz 10발
  - 베넷 C0 원소폭발 1회
  - 향릉 C0 원소폭발: 초기 3타와 Pyronado 9타
  - 설탕 C0 원소전투 스킬 1회
  - 행추 C0 원소전투 스킬 2타
  - 나히다 C0 짧은 터치 원소전투 스킬 1회
  - 종려 C0 원소폭발 1회와 돌파 4단계 HP 추가 피해
- 구조화된 4인 행동 순서, 캐릭터별 기여도, 총 피해, 측정 구간 DPS,
  최대 타격, 피해원과 Trace를 Core에서 집계
- 버전이 붙은 Rust WASM 어댑터와 브라우저 결과 UI 구현
- GitHub Actions에서 Clippy, 테스트, WASM 타깃 호환성을 재검증
- Paimon+ 팀 선택 UX와 수평 누적 DPS 랭킹 차트 목표 문서화
- 원소 부착·ICD·게이지·반응, 에너지, 동적 파티 버프, 장비 해석은 후속
  Phase에서 출처별 테스트와 함께 구현

현재 앱은 완전한 실게임 파티 DPS 계산기가 아닙니다. 위에 열거한 행동의
비반응 직접 피해만 지원하며, 최종 공격력 같은 전투 중 해결된 스탯은 사용자가
입력합니다. 파티 행동은 하나의 이벤트 엔진과 명시된 측정 종료 프레임에서
계산되지만 반응과 자동 버프를 외부 벤치마크에 맞춰 추정하지 않습니다. Oz의
59프레임 간격·10프레임 기본 이동시간과 Pyronado의 약 73프레임 주기는
`ASSUMPTION`으로 표시합니다. 현재 위치 모델은 정지한 단일 대상에 계획된
타격이 모두 맞고 교대 추가 지연은 0프레임이라고 가정하며, 각 캐릭터 행동은
한 번만 실행할 수 있습니다. 구현되지 않은 메커니즘은 결과의 `PARTIAL`
범위와 경고에 남습니다.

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
- [최근 6개월 DPS 벤치마크 검토](docs/research/dps-benchmarks-2026-02-18_to_2026-08-18.md)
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

프로젝트 코드는 MIT License입니다. 캐릭터 배율·프레임 표는 MIT 라이선스의
gcsim v2.44.2에서 유래했으며 원 저작권과 허가문은
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)에 보존합니다. 조사 출처와
기타 제3자 고지는 [NOTICE.md](NOTICE.md)와 각 연구 문서에 기록합니다.
