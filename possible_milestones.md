# ESP32Gorge — Milestones, Tasks & Commits

## Commit Style Guide (Follow on Every Commit)

1. **Format:** `<area>: <imperative summary>` (lowercase area prefix, imperative verb, <= 65 chars, no trailing period).
   - Valid areas: `docs`, `data`, `core/espf`, `core/ir`, `core/resolve`, `backend/esp-hal`, `backend/sim`, `emit`, `templates`, `cli`, `examples`, `e2e`, `justfile`.
2. **Body explains *why*, not *what*:** State the invariant enforced, trade-off chosen, or scope intentionally deferred. Do not narrate line diffs.
3. **Atomic & bisectable:** One logical change per commit. Tests ship *with* the behavior they verify. Every commit must pass `just verify`. Never commit `"wip"` or `"fix tests"`.
4. **Harness rule:** Whenever an implementation or agent mistake occurs, add a permanent check (unit test, IR validator rule, or lint) in the same commit so the failure cannot recur.

---

## M1 — Specs Alignment & Two-Tier IR (`SystemIR` + `EspHalPlan`)

Refactor Stage 2/3 from `ResolvedESP32Project` to `SystemIR` (pure, backend-agnostic) + `EspHalPlan` (backend-specific) with **zero regression** to `examples/minimal` and `examples/helloworld`.

### M1.T1 — Lock baseline behavior and align repository specs

- **M1.T1.C1** — `docs: rewrite VISION.md around SystemIR and explicit intent`
  - Replace prompt-era boilerplate and stale TOML copies (`espflash`) with the 4-stage pipeline, architectural invariants, explicit-over-implicit rules, and bounded escape hatches.
- **M1.T1.C2** — `docs: align 003-espf-format.md with parser and M1 schema`
  - Fix section/attribute EBNF to match `espf.blood`, document `RawSection.title` attachment, sync diagnostics with `ResolveErrorKind`, and separate M1 behavior from M2+ plans.
- **M1.T1.C3** — `e2e: verify baseline minimal and helloworld firmware builds`
  - Run `just verify && just e2e` and record baseline `build/src/` parity expectations before altering compiler IR types.

### M1.T2 — Introduce backend-agnostic `SystemIR` in `esp32gorge.core`

- **M1.T2.C1** — `core/ir: define SystemIR, capabilities, and resource ownership types`
  - Add `pkg/esp32gorge/core/ir.blood` with `SystemIR`, `ExecutionModel`, `ConsoleTransport`, `Capability`, `ResourceDecl`, `ResourceUse`, `OwnershipMode`, `AppSurface`, and `BackendHints`. Keep `caps: []` and zero `esp-hal`/`esp-generate` types.
- **M1.T2.C2** — `core/ir: add pure linearity and capability invariant validator`
  - Implement `validate_ir` and unit tests in `ir_tests.blood` checking `Async` -> `AsyncExecutor` and rejecting duplicate `Exclusive` or mixed `Exclusive`/`Shared` resource uses.
- **M1.T2.C3** — `core/resolve: lower RawESP32Project to SystemIR`
  - Update `resolve.blood` and `resolve_tests.blood` to produce and validate `SystemIR` instead of `ResolvedESP32Project`, keeping `<esp-generate>` validated inside `BackendHints`.

### M1.T3 — Introduce `EspHalPlan` lowering and rewire emitter

- **M1.T3.C1** — `backend/esp-hal: add lower_esp_hal pass from SystemIR to EspHalPlan`
  - Add `pkg/esp32gorge/lower.blood` and `lower_tests.blood`, mapping `SystemIR` to `crate_name`, `esp-generate` flags, runtime/console strings, and topologically ordered `init_steps`.
- **M1.T3.C2** — `emit: consume EspHalPlan instead of ResolvedESP32Project`
  - Update `emit.blood` and `emit_tests.blood` to read `EspHalPlan`. Verify `just verify` passes.
- **M1.T3.C3** — `cli: wire main pipeline through SystemIR and EspHalPlan`
  - Update `main.blood` to run `parse -> resolve -> lower_esp_hal -> emit`. Verify `just e2e` passes and generated `minimal`/`helloworld` `src/` files match baseline.
- **M1.T3.C4** — `emit: pass serialized EspHalPlan JSON to minijinja-cli templates`
  - Render `templates/rust_generated/src/platform.rs.j2` from `init_steps` via temporary `plan.json` in `.esp32gorge-stage/` instead of flat `-D` flags, keeping `just e2e` identical.

---

## M2 — Explicit System Intent & Toolchain Escape Hatches

Make domain-level policies in `# esp32gorge` the primary interface and demote `<esp-generate>` to an explicit, optional toolchain escape hatch.

### M2.T1 — Domain-level system policy tags in `# esp32gorge`

- **M2.T1.C1** — `core/resolve: accept runtime="async" as backend-neutral alias for embassy`
  - Map both `"async"` and `"embassy"` to `ExecutionModel.Async` with tests in `resolve_tests.blood`.
- **M2.T1.C2** — `core/resolve: add <logger>, <panic>, and <memory> policy elements`
  - Parse explicit logging (`log|defmt|none`), panic (`backtrace|rtt|halt`), and heap (`alloc="false|true"`) intents with conservative defaults into `SystemIR.capabilities`.
- **M2.T1.C3** — `core/resolve: make <esp-generate> an optional toolchain escape hatch`
  - Allow `# esp32gorge` without `<esp-generate>` when domain policies suffice; retain `<esp-generate profile="..." />` and `<options ... />` as explicit overrides stored in `BackendHints`.

### M2.T2 — Synthesize `esp-generate` options from `SystemIR`

- **M2.T2.C1** — `backend/esp-hal: derive esp-generate options from SystemIR policies`
  - Generate `["unstable-hal", "log", "esp-backtrace", ...]` deterministically from `SystemIR.capabilities` and `execution` when no profile override is supplied.
- **M2.T2.C2** — `backend/esp-hal: reject conflicting escape-hatch overrides`
  - Fail lowering if an explicit `<esp-generate>` profile omits required capabilities (e.g., `Async` without `"embassy"`). Add regression tests in `lower_tests.blood`.
- **M2.T2.C3** — `examples: migrate helloworld and minimal to domain policy syntax` *(optional or add a third explicit-intent example)*
  - Demonstrate `<logger>` / `runtime="async"` without `<esp-generate>` and verify via `just e2e`.

---

## M3 — Chip Capability Catalog & Linear GPIO (`<gpio>`, `<led>`, `<button>`)

Bring `# peripherals` and `# devices` online for single-pin digital IO, proving end-to-end linear pin safety and `Context` generation.

### M3.T1 — Data-driven chip pin & peripheral catalog

- **M3.T1.C1** — `data: add per-chip GPIO pin and peripheral capability definitions`
  - Extend `data/chips.toml` (or `data/chips/*.toml`) with valid GPIO numbers, reserved/strapping notes, and peripheral counts starting with `esp32c3` and `esp32c6`.
- **M3.T1.C2** — `templates: generate Blood chip capability tables via just generate`
  - Update `templates/chips.blood.j2` so `esp32gorge.core` knows valid pins per chip without hand-coded tables.
- **M3.T1.C3** — `core/ir: validate pin existence against target ChipSpec`
  - Reject out-of-range or nonexistent GPIO pins in `validate_ir` with chip-specific error messages.

### M3.T2 — Stage 2 attribute shapes, `$id` references, and `<gpio>`

- **M3.T2.C1** — `core/resolve: enforce scalar, += list, and dotted object shapes`
  - Reject mixed `=` / `+=` operators and scalar-vs-nested-object collisions on `RawAttribute` lists before hardware resolution.
- **M3.T2.C2** — `core/resolve: resolve <gpio> peripherals and $id symbol table`
  - Index element `id`s across sections, resolve `$id` targets, and record `<gpio>` allocations as `Exclusive` pin resources in `SystemIR`.
- **M3.T2.C3** — `core/ir: catch duplicate pin claims across peripherals`
  - Add unit tests proving two `<gpio>` (or inline pin attributes) claiming the same GPIO pin fail at Stage 2.

### M3.T3 — Devices (`<led>`, `<button>`), raw export escape hatch, and `Context`

- **M3.T3.C1** — `core/resolve: resolve <led>, <button>, and export="true" escape hatch`
  - Bind `<led>`/`<button>` to `<gpio>` (or inline `pin="..."`), check direction (`Output` vs `Input`), and support `export="true"` on `# peripherals` to expose raw linearly-owned pins on `Context`.
- **M3.T3.C2** — `backend/esp-hal: lower GPIO buses and devices into EspHalPlan`
  - Emit concrete `esp_hal::gpio::{Output, Input}` init steps and `Context` accessor metadata.
- **M3.T3.C3** — `templates: generate typed GPIO handles on Context`
  - Update `templates/rust_generated/src/context.rs.j2` and `platform.rs.j2` to initialize pins and expose `ctx.<id>()`.
- **M3.T3.C4** — `examples: add blinky example with espemu E2E verification`
  - Add `examples/blinky` (`<gpio>`, `<led>`) and `e2e/examples/blinky/` verifying compilation and boot under both blocking and async runtimes.

---

## M4 — Buses (`<i2c>`, `<spi>`, `<uart>`), `share` Lowering & First Driver Manifest

Model multi-device buses, distinguish `consume` from `share`, and integrate the first real `embedded-hal(-async)` crates.io driver.

### M4.T1 — Bus peripherals and DMA ownership

- **M4.T1.C1** — `core/resolve: resolve <i2c>, <spi>, and <uart> in # peripherals`
  - Parse frequency/baud/mode attributes, claim `sda`/`scl`/`sclk`/`mosi`/`miso`/`tx`/`rx` pins linearly, and claim silicon blocks (`I2C0`, `SPI2`, `UART1`).
- **M4.T1.C2** — `core/ir: enforce peripheral and DMA channel exclusivity`
  - Reject reusing the same hardware peripheral instance or DMA channel across two buses.
- **M4.T1.C3** — `core/ir: classify device bus edges as Exclusive vs Shared`
  - Automatically detect single-device (`Exclusive`) vs multi-device (`Shared`) bus usage in `SystemIR` without requiring user boilerplate.

### M4.T2 — Lower `share` across Blocking and Async backends

- **M4.T2.C1** — `backend/esp-hal: lower shared buses to embedded-hal-bus for blocking`
  - Emit `RefCellDevice` wrappers when two devices share an I2C/SPI bus under `ExecutionModel.Blocking`.
- **M4.T2.C2** — `backend/esp-hal: lower shared buses to embassy_embedded_hal for async`
  - Emit `Mutex` + `I2cDevice`/`SpiDevice` wrappers when sharing a bus under `ExecutionModel.Async`.
- **M4.T2.C3** — `templates: emit shared bus wrappers and topological init order`
  - Update `platform.rs.j2` and `context.rs.j2` so buses initialize before shared wrappers, and wrappers initialize before device drivers.

### M4.T3 — Declarative driver manifest & first external sensor driver

- **M4.T3.C1** — `data: define driver manifest schema for crates.io embedded-hal drivers`
  - Describe crate name/version/features, required bus trait (`I2c`, `SpiDevice`), async support, and init template metadata in `data/drivers/`.
- **M4.T3.C2** — `core/resolve: resolve an I2C sensor device from driver manifest`
  - Support `<scd4x>` (or `<tmp102>`) in `# devices` bound via `bus="$i2c0"`, validating `address` and execution-model compatibility.
- **M4.T3.C3** — `backend/esp-hal: emit driver dependencies into generated Cargo.toml`
  - Add manifest-driven crate dependencies cleanly after `esp-generate` scaffolding without manual `Cargo.toml` hacks.
- **M4.T3.C4** — `e2e: verify shared I2C bus with two devices builds for blocking and async`
  - Add a multi-device fixture (e.g., two I2C devices on one bus) tested under `just e2e`.

---

## M5 — Substitutions (`env:NAME`) & Explicit Prerequisite Services (`<wifi>`)

Deliver secret substitution and prove the "require, don't silently infer" rule with connectivity services.

### M5.T1 — Single-pass `env:NAME` substitutions

- **M5.T1.C1** — `cli/env: load substitutions.env beside project .espf.txt`
  - Parse `KEY=VALUE` pairs in host IO (`pkg/esp32gorge`) with process environment taking precedence, keeping `esp32gorge.core` pure by passing a `SubstitutionMap`.
- **M5.T1.C2** — `core/resolve: perform single-pass env:NAME substitution`
  - Substitute exact `env:NAME` attribute values (including `id`) before schema validation, leaving `env:` or `env: NAME` literal and never double-expanding.

### M5.T2 — `<wifi>` peripheral and `<wifi_station>` service

- **M5.T2.C1** — `core/resolve: resolve <wifi> peripheral and <wifi_station> service`
  - Validate SSID/password/auth attributes (integrating cleanly with `env:WIFI_SSID`) and bind `$wifi` reference.
- **M5.T2.C2** — `core/ir: enforce async and alloc="true" prerequisites for wifi`
  - Fail Stage 2 with explicit remediation errors if `<wifi>` is declared when `execution != Async` or `Alloc` is disabled.
- **M5.T2.C3** — `backend/esp-hal: lower wifi capability into esp-generate and Cargo deps`
  - Enable `"wifi"`, `"alloc"`, and `"embassy"` options in `EspHalPlan` and emit network init steps.
- **M5.T2.C4** — `templates: generate wifi station bring-up and Context handle`
  - Compile-check a Wi-Fi example (`examples/wifi_station`) in CI/E2E.

---

## M6 — Second Backend Proof: Host Simulator (`SimPlan`)

Prove `SystemIR` is genuinely backend-agnostic by running unmodified `examples/*/src/app.rs` natively on the host without `esp-generate` or `espemu`.

### M6.T1 — `SimPlan` lowering and native host test runner

- **M6.T1.C1** — `backend/sim: add lower_sim pass consuming SystemIR`
  - Lower `SystemIR` (`Blocking` / `Async`, `ConsoleTransport`, `Led` / `I2c` devices) into a host `SimPlan`, ignoring `BackendHints` cleanly.
- **M6.T1.C2** — `templates/sim: add std Rust Context harness backed by virtual buses`
  - Generate a host Rust crate matching the exact `Context` / `Delay` / device trait surface expected by `src/app.rs`.
- **M6.T1.C3** — `cli: add --backend esp-hal|sim flag to esp32gorge build`
  - Route `SystemIR` to either `lower_esp_hal` or `lower_sim` from `main.blood`.
- **M6.T1.C4** — `e2e: run helloworld and blinky app.rs natively under SimPlan`
  - Assert `"Hello, world!"` and simulated LED pin toggles natively on the host in milliseconds.
