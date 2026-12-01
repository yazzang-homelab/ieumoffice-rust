# IeumOffice Rust Bottleneck Ports (`fast-anything`)

**한국어** · [English](README.en.md)

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.100.1-f74c00.svg?logo=rust)](https://www.rust-lang.org/)
[![Node.js](https://img.shields.io/badge/Node.js-22.23.5-339933.svg?logo=node.js)](https://nodejs.org/)
[![fast-anything](https://img.shields.io/badge/profiled%20with-fast--anything%20v0.9.1-ff6b00.svg)](https://github.com/EL4CTEO/fast-anything)
[![Upstream](https://img.shields.io/badge/upstream-pblsketch%2Fieumoffice-444444.svg)](https://github.com/pblsketch/ieumoffice)

> *"Don't rewrite it in Rust. Rewrite the 5% that's slow."*

이 저장소는 오픈소스 데스크톱 오피스 **[이음오피스(IeumOffice)](https://github.com/pblsketch/ieumoffice)** (`d85ea65` 기준)의 문서 처리 엔진(`@genoffice/docx-engine`)에서 V8 CPU 프로파일링으로 포착한 핵심 CPU 병목 함수들을 **[`fast-anything`](https://github.com/EL4CTEO/fast-anything)** 과 **Rust (`napi-rs`)** 로 포팅하고, 원본 JavaScript와의 **동일 동작 증명·전후 비교 벤치마크·상류(Upstream) 순수 TypeScript PR**까지 정리한 공개 저장소입니다.

![fast-anything report](assets/report.svg)

---

## 다운로드 (Releases: Windows / Linux / macOS)

[**최신 릴리즈 내려받기 (GitHub Releases)**](https://github.com/yazzang-homelab/ieumoffice-rust/releases/latest)

각 플랫폼 설치 파일에는 검증된 Rust (`napi-rs`) `.node` 네이티브 애드온 3종이 `resources/fast-anything/`에 기본 내장되어 있습니다.

| 플랫폼 | 설치 파일 / 패키지 | 독립 애드온 아카이브 |
|---|---|---|
| **Windows (x64)** | `IeumOffice-Setup-*.exe` (NSIS 설치 파일) | `ieumoffice-rust-addons-win32-x64.zip` |
| **Linux (x64)** | `IeumOffice-*.AppImage`, `ieumoffice_*_amd64.deb`, `ieumoffice-*.x86_64.rpm` | `ieumoffice-rust-addons-linux-x64.tar.gz` |
| **macOS (Apple Silicon)** | `IeumOffice-*-arm64.dmg` | `ieumoffice-rust-addons-darwin-universal.tar.gz` |
| **macOS (Intel x64)** | `IeumOffice-*-x64.dmg` | `ieumoffice-rust-addons-darwin-universal.tar.gz` |
| **무결성 검증** | `SHA256SUMS.txt` | — |

> **macOS 실행 안내**: 상류 프로젝트와 동일하게 ad-hoc 서명(미공증) 빌드입니다. 첫 실행 시 앱 아이콘을 우클릭 → **열기**(또는 **시스템 설정 → 개인정보 보호 및 보안 → 확인 없이 열기**)하거나 터미널에서 `xattr -cr /Applications/IeumOffice.app`를 실행하세요.  
> **원본 JS 폴백**: 실행 시 `FAST_ANYTHING_DISABLE=1` 환경 변수를 지정하면 내장 Rust 애드온을 건너뛰고 원본 JavaScript로 동작합니다.

---

## 1. 전체 워크로드 전/후 벤치마크 (`fast-anything bench`)

- 측정 대상: [`scripts/fast-anything-workload.ts`](scripts/fast-anything-workload.ts) (실제 `.docx`/`.pptx` 픽스처 파싱·저장·슬라이드 렌더 + 다단락 한영 문서 비교 15회, 고정 타임스탬프 및 결정론적 출력)
- 측정 방식: 5라운드 교차 실행 (각 라운드에서 원본 JS 2회 + Rust 1회 순서 회전, JS/Rust 표준 출력 완전 일치 확인)

| 지표 | Before (원본 JS) | After (Rust 포트) | 향상 배수 |
|---|---:|---:|---:|
| **전체 실행 시간 (중앙값)** | **8.88s** | **6.27s** | **1.4×** (IQR 1.2–1.6×) |
| **CPU 시간 (user + sys)** | **12.87s** | **9.52s** | **1.4×** |
| **A/A 대조군 (원본 간 편차)** | +2.3% (IQR -1.4% ~ +11.9%) | — | 개선폭이 노이즈 범위 초과 |

상세 리포트: [`benchmarks/fast-anything-report.md`](benchmarks/fast-anything-report.md)

---

## 2. 시나리오별 전/후 벤치마크 (`bench-scenarios.ts`)

[`scripts/bench-scenarios.ts`](scripts/bench-scenarios.ts)를 사용해 각 시나리오를 독립 자식 프로세스에서 워밍업 1회 + 교차 측정 7라운드(`FAST_ANYTHING_DISABLE=1` vs Rust 활성)로 측정하고 출력 SHA-256 체크섬이 100% 일치함을 검증했습니다.

| 시나리오 | 체크섬 일치 | Before JS (중앙값) | After Rust (중앙값) | 속도 향상 |
|---|:---:|---:|---:|---:|
| **대용량 DOCX 문서 비교** (`600문단 × 4회`) | `11344` ✓ | 1096.17ms | **533.10ms** | **2.06×** |
| **OOXML 네임스페이스 복구** (`bindUnboundPrefixes`, `900블록 × 60회`) | `15209520:891afc28f3a44507` ✓ | 1606.73ms | **447.13ms** | **3.59×** |
| **DOCX + PPTX 통합 오피스 파이프라인** | `4041:26` ✓ | 2769.41ms | **2436.08ms** | **1.14×** |
| **중형 DOCX 문서 비교** (`248문단 × 10회`) | `13560` ✓ | 570.56ms | 595.97ms | 0.96×* |

> \* **중형 DOCX 문서 비교(`0.96×`) 분석**: `compareDocuments()` 전체 호출 중 실제 `saveDocx`(JSZip 압축 + XML 직렬화)가 시간의 대부분을 차지하며, 248문단 규모에서는 JS↔N-API 경계 마샬링 비용이 `alignUnits` 절감분과 비등합니다. 반면 미매칭 편집 구간이 넓은 **600문단 대용량 문서 비교에서는 `2.06×`** 로 뚜렷한 종단간 향상을 보입니다. 원 데이터: [`benchmarks/results.json`](benchmarks/results.json).

---

## 3. 함수별 호출당 성능 및 증명 검증 (`fast-anything verify`)

| 함수 (원본 위치) | Rust 포트 크레이트 | 검증 통과 건수 | 호출당 Before (JS) | 호출당 After (Rust) | 호출당 향상 |
|---|---|---|---:|---:|---:|
| `alignUnits` (`packages/docx-engine/src/compare.ts`) | [`ports/align-units`](ports/align-units) | **48/48** (12 recorded + 3 held out + 8 edge + 25 derived) | 156.4ms | **16.2ms** | **9.6×** |
| `bindUnboundPrefixes` (`packages/docx-engine/src/xml-namespaces.ts`) | [`ports/bind-unbound-prefixes`](ports/bind-unbound-prefixes) | **238/238** (21 recorded + 5 held out + 12 edge + 200 derived) | 20.6ms | **4.8ms** | **4.3×** |
| `paragraphChunks` (`packages/docx-engine/src/compare.ts`) | [`ports/paragraph-chunks`](ports/paragraph-chunks) | **800/800** (400 recorded + 100 held out + 100 edge + 200 derived) | 195.0µs | **124.5µs** | **1.6×** |

### 핵심 최적화 포인트
- **`alignUnits` (`9.6×`)**:
  - `napi::bindgen_prelude::Array` / `Object`로 거대한 `Block` 서브트리를 직렬화하지 않고 `.text`만 읽어 원본 JS 객체 참조를 그대로 반환합니다.
  - `pairRegion` 내부 $O(n \times m)$ 루프에서 매번 정규식 토큰화와 `Int32Array` 전체 테이블을 할당하던 구조를 개선해, 단락별 `u32` 토큰 ID 1회 인터닝 → `PAIR_THRESHOLD(0.6)` 길이 비율 상한 조기 가지치기 → 공통 접두/접미 트림 + 2행 $O(\min(L, R))$ LCS 길이 DP를 수행합니다.
- **`bindUnboundPrefixes` (`4.3×`)**:
  - `xml.replace(PROLOG, ...)` 전체 문자열 복사와 40+개 네임스페이스 반복 `includes` 스캔 및 정규식 백트래킹을 제거하고, 바이트 단위 단일 스캔으로 프로로그·태그·속성·스코프를 처리합니다.
  - 비-ASCII 한글 텍스트에서도 $O(1)$ UTF-8 선행 바이트 판별만 수행해 대용량 XML에서 `3.59×`의 처리 속도 향상을 달성했습니다.
- **`paragraphChunks` (`1.6×`)**:
  - JS UTF-16 코드 단위 오프셋(대리쌍 포함)과 100% 동일한 토크나이징 + 정규화 토큰 `u32` 인터닝을 적용하고, 매 토큰마다 호출하던 `JSON.stringify` 19개 스타일 직렬화를 런(run)당 1회 구조체 비교로 대체했습니다.

---

## 4. 상류(`pblsketch/ieumoffice`) 순수 TypeScript PR

Rust 네이티브 모듈 의존성 없이 상류 코드베이스에도 바로 반영할 수 있도록, 동일한 프로파일링 결과를 바탕으로 **5개의 독립적인 순수 TypeScript 성능 PR**을 [`pblsketch/ieumoffice`](https://github.com/pblsketch/ieumoffice)에 제출했습니다.

| PR | 대상 파일 | 최적화 내용 |
|---|---|---|
| [#714](https://github.com/pblsketch/ieumoffice/pull/714) | `packages/docx-engine/src/compare.ts` | `pairRegion` 내 사전 토큰 인터닝, 비율 상한 가지치기, 2행 LCS 길이 DP 및 평탄화 TypedArray 적용 |
| [#715](https://github.com/pblsketch/ieumoffice/pull/715) | `packages/docx-engine/src/compare.ts` | `paragraphChunks` 정규화 토큰 `u32` 인터닝, 공통 접두 트림, 런 스타일 캐싱 |
| [#716](https://github.com/pblsketch/ieumoffice/pull/716) | `packages/docx-engine/src/xml-namespaces.ts` | `rootOf` 전체 XML 복사 제거 및 `bindUnboundPrefixes` $O(1)$ 스코프 참조 카운팅 |
| [#717](https://github.com/pblsketch/ieumoffice/pull/717) | `packages/docx-engine/src/resource-cleanup.ts` | `decodeXmlEntities` `&` 미포함 문자열 즉시 반환 및 `referencedRelationshipIds` 빠른 필터링 |
| [#718](https://github.com/pblsketch/ieumoffice/pull/718) | `packages/docx-engine/src/xml-utils.ts` | `nameOf` / `findChild` 호출당 `Object.keys()` 배열·클로저 할당 제거 |

---

## 5. 호환성 및 검증 상태

IeumOffice 저장소(`@genoffice/docx-engine`)에서 다음 검증을 모두 통과했습니다:
- `npm run test -w @genoffice/docx-engine` (Rust 활성): **232개 테스트 파일 / 2,370개 테스트 통과** (1 skipped)
- `FAST_ANYTHING_DISABLE=1 npx --workspace=@genoffice/docx-engine vitest run tests/compare.test.ts tests/xml-namespaces.test.ts` (원본 JS 폴백): **31/31 통과**
- `npm run typecheck -w @genoffice/docx-engine`: **0 errors**
- `npm run build -w @genoffice/cli` 및 Electron `@genoffice/docs`, `@genoffice/shell` 빌드 성공

---

## 6. 재현 및 로컬 IeumOffice 적용 방법

### 사전 요구사항
- **Node.js `>= 22.12.0`** (본 환경: `v22.23.5`)
- **Rust toolchain** (`cargo`, edition 2024 지원 — 본 환경: `rustc 1.100.1`)
- **`fast-anything` CLI** (`v0.9.1+`): `npm i -g @el4cteo/fast-anything` 또는 GitHub Release 바이너리

### 로컬 IeumOffice에 Rust 포트 빌드·적용
```bash
git clone https://github.com/yazzang-homelab/ieumoffice-rust.git
cd ieumoffice-rust

# 3개 napi-rs 크레이트를 release 모드로 빌드하고 대상 ieumoffice/.fast/lib/*.node 로 배치
./scripts/apply-to-ieumoffice.sh /path/to/ieumoffice
```

Node 22 네이티브 TypeScript 실행으로 워크로드 및 벤치마크 재현:
```bash
cd /path/to/ieumoffice
export IEUMOFFICE_ROOT="$PWD"
export NODE_OPTIONS="--import /path/to/ieumoffice-rust/scripts/ts-resolve-register.mjs"

node /path/to/ieumoffice-rust/scripts/bench-scenarios.ts
```

원본 JavaScript로 즉시 되돌리기(단일 실행):
```bash
FAST_ANYTHING_DISABLE=1 node ...
```

---

## 7. 측정 환경 및 라이선스

- **하드웨어 / OS**: 12th Gen Intel(R) Core(TM) i7-1255U (12 logical CPUs), Linux x86_64 (Debian 13 trixie)
- **런타임 / 도구**: Node.js `v22.23.5`, Rust `1.100.1`, `fast-anything` `v0.9.1`, `napi-rs` `v3`
- **기반 커밋**: `pblsketch/ieumoffice` @ `d85ea65`
- **라이선스**: [Apache-2.0](LICENSE) · 출처 고지: [NOTICE](NOTICE)
