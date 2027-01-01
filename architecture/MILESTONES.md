# ESP32Gorge — Clean-Slate Architecture Milestones (`milestones.md`)

This plan builds the **Token-Arena + Nanopass Artifact** architecture from scratch on a new branch while leveraging proven assets already present on the existing branch.

## Assets Reused vs. Replaced from Existing Branch

| Keep / Port & Tighten | Replace / Leave Behind |
|---|---|
| `AGENTS.md`, `README.md` (pinned `esp-hal: 1.3.0`, `esp-generate: 2.1.0`), `VISION.md`, `docs/003-espf-format.md` | Runtime `esp-generate` invocation & `Cargo.toml` text surgery (`apply_cargo_dependencies`) |
| `pkg/esp32gorge/core/espf.blood` (Stage 1 grammar & parser) | `minijinja-cli` runtime template rendering & `-D` JSON CLI flags |
| `data/*.toml` seed catalogs & `templates/*.blood.j2` TOML-to-Blood codegen | Monolithic `context.rs.j2` / `platform.rs.j2` `if/elif` trees |
| `examples/*/src/app.rs` & `examples/*/*.espf.txt` (updated only where policy syntax evolves) | Split `AppSurface.handles` vs `devices`, sentinel `0` fields, O(N²) `validate_ir` |
| `e2e/parts/*.wasm`, `e2e/examples/*/board.json`, `e2e/conftest.py`, `e2e/test_examples.py` | Duplicate `ESCAPEHATCH.md`/`ESPGENERATE.md` and boot-only per-example E2E duplicates |

## Commit Style Guide

1. **Format:** `<area>: <imperative summary>` (lowercase area prefix, imperative verb, `<= 65` chars, no trailing period).
   - Valid areas: `docs`, `workspace`, `justfile`, `data`, `core/espf`, `core/board`, `core/ir`, `core/resolve`, `backend/esphal`, `backend/sim`, `cli`, `examples`, `e2e`.
2. **Body explains *why*, not *what*:** State the invariant enforced, trade-off chosen, or asset ported.
3. **Atomic & bisectable:** Tests ship *with* the behavior they verify. Every commit must pass `just verify` (`BLOOD_CPU=generic blood check`, `lint`, `test`). Never commit `"wip"` or `"fix tests"`.
4. **Harness rule:** Any regression or codegen mistake gets a permanent unit check, snapshot test, or lint in the same commit.
5. **Repo rule:** Never modify `README.md`. Always run Blood commands via `just` or `BLOOD_CPU=generic blood`.

---

## M1 — Workspace Skeleton, Tooling Guards, & Span-Aware Parser

Establish the strict 4-package dependency boundary (`core` -> `backend.*` <- `cli`), enforce TOML-to-Blood freshness in `just verify`, and port the Stage 1 parser with a lossless `SpanArena`.

### M1.T1 — Workspace boundaries and build-hygiene tooling

- **M1.T1.C1** — `workspace: create 4-package workspace with pure core`
  - Define `workspace.blood` with `pkg/esp32gorge.core` (`caps: []`), `pkg/esp32gorge.backend.esphal` (`caps: []`), `pkg/esp32gorge.backend.sim` (`caps: []`), and `pkg/esp32gorge.cli` (`caps: [Fs, Env, Process, Stdio]`).
  - Why: Guarantees zero host IO or Cargo/HAL leakage into core or backend lowering passes.
- **M1.T1.C2** — `justfile: enforce TOML-to-Blood freshness inside verify`
  - Port `justfile` with `BLOOD_CPU := "generic"`, `generate`, and a `generate-check` step wired into `verify` so stale generated `.blood` catalogs fail CI/local checks immediately.

### M1.T2 — Lossless Stage 1 parser (`core/espf`) with `SpanArena`

- **M1.T2.C1** — `core/espf: add SpanId arena and RawProject AST types`
  - Introduce `@derive(Copy)` `SpanId { pub id: u32 }` + `SourcePos` arena (Blood has no tuple structs) so downstream IR nodes keep exact source provenance cheaply without copying position structs.
- **M1.T2.C2** — `core/espf: port ESPF parser and merge duplicate predicates`
  - Port `espf.blood` from the existing branch, unifying `is_name_start`/`is_section_name_start`, indexing every section/element/attribute into `SpanArena`, and adding `expect_parse_error` test helpers in `espf_tests.blood`.
- **M1.T2.C3** — `core/espf: add zero-copy attribute tree and shape checker`
  - Validate scalar (`=`), list (`+=`), and dotted nested (`a.b`) attribute shapes once during Stage 1/2 transition using `view str`, exposing typed lookup helpers (`attr_scalar`, `attr_list`, `attr_group`).

---

## M2 — Chip Catalogs, Linear Silicon Tokens, & Multi-Error Ledger

Replace coarse pin lists and post-hoc O(N²) IR validation with chip capability masks, `@sealed` + `move` linear ownership tokens, and a pure `Ledger` effect service for multi-error diagnostics.

### M2.T1 — Chip capability & hardware-contract catalogs (`data`)

- **M2.T1.C1** — `data: model pin masks and peripheral instances per chip`
  - Extend `data/chips.toml` (and `templates/chips.blood.j2`) with typed `PinCaps` (GPIO, input-only, strapping, flash-reserved, PSRAM, ADC1/ADC2 channel, RTC) and concrete `PeripheralBlock` instances (`I2C0`, `SPI2`, `UART0..1`, `LEDC`, `DMA_CH0..2`) derived from `esp-metadata`, starting with `esp32c3` and `esp32c6`.
- **M2.T1.C2** — `data: define backend-neutral core driver contracts`
  - Create `data/drivers_core.toml` + `DriverKind` enum codegen (`BusKind` enum instead of raw `str`, valid I2C addresses, blocking/async flags, `requires_cs`) with **zero** crates.io names or Cargo features.

### M2.T2 — `Ledger` service and `linear` token `ChipBoard`

- **M2.T2.C1** — `core/board: add Ledger service for multi-error diagnostics`
  - Define pure `service Ledger` (`emit_error(span: SpanId, ...)`, `emit_warning(...)`) and `layer LedgerCollect` (`caps: []`) so resolvers report every pin/wiring error with exact `line:column` instead of aborting on the first failure.
  - The `layer` writes into a caller-created `std.sync.Shared<std.sync.Mutex<Vec<Diagnostic>>>` store; a `LedgerRead` control service reads it before the `provide` block ends (a layer cannot capture a `mut` `Vec`).
- **M2.T2.C2** — `core/board: implement linear PinToken and BlockToken allocator`
  - Implement `linear` `PinToken`, `BlockToken`, `DmaToken`, and `ChannelToken` inside `ChipBoard` (sealed construction, no `.clone()`, `priv` fields):
    - O(1) claim checks against `PinCaps`, flash-reserved pins (`11..=17` on `esp32c3`), and peripheral instance counts.
    - Supports `consume` (`move`), `split` (e.g., timers/channels), and `into_shared` -> `BusRef`.
    - Unit tests prove double-claim, flash-reserved pin, out-of-range pin, and peripheral exhaustion fail at claim time with exact `SpanId`.

---

## M3 — Backend-Agnostic `SystemIR` & Modular Domain Resolvers

Model explicit system intent, unified `Context` exports, and per-domain resolver modules (`1 domain = 1 file`) with zero backend assumptions.

### M3.T1 — Unified `SystemIR` model

- **M3.T1.C1** — `core/ir: define Component arena, DepEdge, and ContextExport`
  - Define `SystemIR` using `@derive(Copy)` `NodeId { pub id: u32 }` over `components: Vec<Component>`, `edges: Vec<DepEdge>`, `policy: SystemPolicy`, and unified `exports: Vec<ContextExport>` (eliminating the split between GPIO handles and bus devices).
  - Enforce Rust identifier safety including reserved internal prefixes (`__gorge_*`) so user `id`s can never collide in codegen.

### M3.T2 — Modular domain resolvers & substitutions

- **M3.T2.C1** — `core/resolve: resolve policy tags and optional escape hatches`
  - Resolve `<project>` (`runtime="blocking|async"`, `"embassy"` alias), `<console>`, `<logger format="log|defmt|none">`, `<panic handler="backtrace|rtt|halt">`, `<memory alloc="false|true">`, and `<hal unstable="false|true">` with conservative defaults; keep `<esp-generate>` / `<options>` optional and quarantined in `ToolchainHints`.
- **M3.T2.C2** — `core/resolve: add single-pass env:NAME substitution pass`
  - Resolve exact `env:NAME` attribute values against a pure `SubstitutionMap` before hardware resolution, never double-expanding and preserving literal `env:` / `env: NAME`.
- **M3.T2.C3** — `core/resolve: add gpio and serial bus resolvers`
  - Add `resolve_gpio.blood` (`<led>`, `<button>`, raw `<gpio>`) and `resolve_buses.blood` (`<i2c>`, `<spi>`, `<uart>`), claiming `PinToken`s and `BlockToken`s via `ChipBoard` + `needs { Ledger }`.
- **M3.T2.C4** — `core/resolve: add manifest-backed bus device resolver`
  - Add `resolve_devices.blood` validating `DriverContract` (`BusKind` match, `address` range, `cs` `PinToken`, blocking/async support, single-device limit on UART) and emitting `DepEdge`s + `ContextExport`s.

---

## M4 — Pure `esp-hal` Backend (`InitDag`, `ComponentEmission`, & Owned Artifacts)

Eliminate runtime `esp-generate`, `Cargo.toml` patching, and `minijinja-cli` templates. Emit deterministic, complete Rust crate `Vec<Artifact>`s directly from pure Blood code and verify them with fast snapshot tests.

### M4.T1 — `esp-hal` target & driver crate catalogs

- **M4.T1.C1** — `data: add esphal target scaffolds and driver crate mappings`
  - Add `data/esphal_targets.toml` (chip target triple, `espflash` runner, `build.rs`, `.cargo/config.toml` derived from pinned `esp-hal 1.3.0` / `esp-generate 2.1.0`) and `data/drivers_esphal.toml` (crates.io specs keyed by `DriverKind`), generated into `pkg/esp32gorge.backend.esphal/`.

### M4.T2 — `InitDag`, `ComponentEmission`, and unified Rust builders

- **M4.T2.C1** — `backend/esphal: implement InitDag topological scheduler`
  - Implement Kahn's topological sort over `InitNode`s (`HalInit -> RtosStart -> DmaAlloc -> BusOrTimer -> SharedBusCell -> DeviceOrChannel -> ContextBind`) with cycle detection.
- **M4.T2.C2** — `backend/esphal: define ComponentEmission and CargoDep merger`
  - Implement the fixed `ComponentEmission` interface (`deps`, `imports`, `static_decls`, `init_stmts`, `context_field`, `extra_files`) and a version-aware `CargoDep` deduplicator that fails loudly on incompatible crate versions.
- **M4.T2.C3** — `backend/esphal: emit Cargo, platform, and Context artifacts`
  - Implement `emit_scaffold.blood`, `emit_context.blood`, `emit_platform.blood`, and `emit_gpio.blood` in pure Blood:
    - Single `emit_platform` path parameterized by `ExecutionModel` (zero `blocking` vs `embassy` duplication).
    - Reserved `__gorge_*` local names inside `platform::run()` (zero variable shadowing).
    - `Option<u8>` preserved directly to Rust `Some(...)` / `None` (zero `cs = 0` sentinel bugs).

### M4.T3 — Pure snapshot test harness

- **M4.T3.C1** — `backend/esphal: add in-memory Artifact golden snapshot tests`
  - Assert exact emitted `Cargo.toml`, `.cargo/config.toml`, `src/platform.rs`, and `src/context.rs` strings for `minimal`, `helloworld`, `blinky`, and `blinky_async` inside `just verify` in milliseconds.

---

## M5 — CLI, Atomic Host Realizer, & Baseline Firmware E2E Parity

Wire the pure core and `Backend` service into `esp32gorge.cli`, realize `Vec<Artifact>` atomically into `build/`, and pass E2E `espemu` boot/UART checks on baseline examples.

### M5.T1 — `Backend` service wiring and atomic realization

- **M5.T1.C1** — `cli: define Backend service and atomic build dir sync`
  - Define `service Backend` (`lower(ir: view SystemIR) -> Vec<Artifact> fails { LowerError }`), wire `EspHalBackend.Layer` via `provide`, load optional `substitutions.env`, write changed `Artifact`s, and prune stale files in `build/` while preserving Cargo’s `target/` cache.
- **M5.T1.C2** — `cli: format multi-error diagnostics with source excerpts`
  - Render all accumulated `Ledger` diagnostics with `line:column`, severity, and actionable remediation text before exiting non-zero.

### M5.T2 — Baseline examples & `espemu` E2E verification

- **M5.T2.C1** — `examples: port minimal, helloworld, blinky, and blinky_async`
  - Port `examples/{minimal,helloworld,blinky,blinky_async}` (keeping `src/app.rs` unchanged) and verify `esp32gorge build` + `cargo build` succeed cleanly.
- **M5.T2.C2** — `e2e: port conftest and deduplicated boot/UART suite`
  - Port `e2e/conftest.py` and `e2e/test_examples.py` (boot check once per example, hardware assertions only in per-case tests) and confirm `just e2e` passes for `minimal`, `helloworld`, `blinky`, and `blinky_async`.

---

## M6 — Shared Buses, External Drivers, Raw Drivers, & WASM Co-Sim E2E

Complete full parity with all existing I2C, SPI, and UART hardware examples using exhaustive `match` emitters and on-demand raw driver files.

### M6.T1 — Shared buses & crate-backed I2C drivers

- **M6.T1.C1** — `backend/esphal: emit exclusive and shared I2C/SPI/UART buses`
  - Add `emit_buses.blood` lowering single-device buses exclusively and multi-device buses via `StaticCell` (`RefCellDevice` for blocking; `Mutex` + `I2cDevice`/`SpiDevice` for async) inside one shared code path.
- **M6.T1.C2** — `backend/esphal: add exhaustive crate-backed I2C driver emitters`
  - Implement exhaustive `DriverKind` arms for `Tmp102`, `Sht31`, `Ads1115`, and `Bq27220` (compiler-checked—no silent `else` fallback!) with snapshot tests covering shared blocking and shared async buses.

### M6.T2 — On-demand raw SPI & UART driver artifacts

- **M6.T2.C1** — `backend/esphal: emit standalone raw tmp123 and mhz19b modules`
  - Emit `src/drivers/tmp123.rs` and `src/drivers/mhz19b.rs` via `ComponentEmission.extra_files` **only** when referenced, separating shared framing logic from thin blocking/async traits.

### M6.T3 — Full WASM virtual-part E2E parity

- **M6.T3.C1** — `e2e: port shared I2C, SPI, and UART virtual-part suites`
  - Port `sht31_single`, `sht31_ads1115_shared`, `ads1115_bq27220_async`, `tmp123_spi(_async)`, `shared_spi(_async)`, and `mhz19b_uart(_async)` plus `e2e/parts/*.wasm` and pass full `just e2e`.

---

## M7 — Organic Peripheral Expansion Proof (`PWM`, `ADC`, & `Wi-Fi`)

Demonstrate that new ESP32 peripheral families plug in via 1 resolver file + 1 emitter file without modifying existing peripherals or creating template bloat.

### M7.T1 — Hierarchical `LEDC` PWM (`split` ownership + `InitDag`)

- **M7.T1.C1** — `core/resolve: add LEDC timer and channel split resolution`
  - Add `resolve_pwm.blood` splitting `BlockToken("LEDC")` into shared `PwmTimer`s and exclusive `PwmChannel`s + `PinToken`s, linked by `DepEdge`s.
- **M7.T1.C2** — `backend/esphal: add emit_pwm module and PWM example`
  - Add `emit_pwm.blood` emitting `ledc` timer/channel init via `InitDag`, snapshot tests, and `examples/pwm_fade`.

### M7.T2 — Pin-capability `ADC` & `Wi-Fi` explicit-prerequisite proof

- **M7.T2.C1** — `core/resolve: add ADC channel resolver with pin capability check`
  - Add `resolve_adc.blood` checking `PinCaps.Adc1`/`Adc2` on the target chip and rejecting `ADC2` + `Wi-Fi` conflicts at Stage 2.
- **M7.T2.C2** — `backend/esphal: add emit_adc module and ADC example`
  - Add `emit_adc.blood` + snapshot tests verifying blocking and async ADC reads on `Context`.
- **M7.T2.C3** — `core/resolve: add <wifi> with strict async and alloc checks`
  - Add `resolve_wifi.blood` (using dotted attributes + `env:WIFI_SSID` / `env:WIFI_PASS`), rejecting `runtime="blocking"` or `alloc="false"` with explicit remediation diagnostics rather than silently escalating policy.
- **M7.T2.C4** — `backend/esphal: emit Wi-Fi and network bring-up artifacts`
  - Add `emit_wifi.blood` and compile-check a `wifi_station` example in `just verify` / `cargo check`.

---

## M8 — Second Backend Proof: Native Host Simulator (`esp32gorge.backend.sim`)

Prove `SystemIR` is genuinely backend-agnostic by running unmodified `examples/*/src/app.rs` directly on the host without `espemu`.

### M8.T1 — `SimHostBackend` lowering & runtime harness

- **M8.T1.C1** — `backend/sim: lower SystemIR to std Rust simulator crate`
  - Implement `layer SimHostBackend: Backend` generating a `std` Rust crate (`Cargo.toml`, `main.rs`, `context.rs` with virtual `Delay`, GPIO, I2C, SPI, and UART backends matching the exact `Context` API surface).
- **M8.T1.C2** — `cli: add --backend esp-hal|sim flag to build command`
  - Route `SystemIR` to `EspHalBackend.Layer` or `SimHostBackend.Layer` via `provide` from `--backend`.
- **M8.T1.C3** — `e2e: run helloworld, blinky, and sensor app.rs natively via sim`
  - Execute generated host binaries under `--backend sim` and verify UART output, LED state changes, and simulated sensor reads in milliseconds.
