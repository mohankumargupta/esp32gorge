# ESP32Gorge — Architecture & Vision

## 1. Project Vision

ESP32Gorge is a configuration-driven firmware compiler for ESP32 microcontrollers, implemented in Blood and targeting the `no_std` Rust embedded ecosystem.

Inspired by ESPHome's declarative developer experience—describing hardware, validating wiring, and generating runnable firmware—ESP32Gorge is built from first principles around Rust embedded foundations:

- **`no_std` Rust** with `esp-hal` as the hardware abstraction layer (no ESP-IDF or Arduino assumptions in the primary architecture).
- **`embedded-hal` 1.0** and **`embedded-hal-async` 1.0** for ecosystem driver interoperability.
- **First-class Blocking and Async (`embassy`) execution models**—supporting deterministic synchronous firmware as well as async concurrent firmware without forcing one model on every project.
- **Reusable crates.io drivers** rather than a custom, siloed driver collection.

The objective is to make embedded Rust approachable and declarative while preserving static hardware safety, zero-surprise resource usage, and full control in application code.

---

## 2. Why ESP32Gorge & Why Blood

The project began as ESPForge (implemented in Rust). Rebuilding it in Blood as ESP32Gorge provides an opportunity to treat firmware generation as a proper **multi-stage compiler** with strict separation between pure validation (`caps: []` in `esp32gorge.core`) and host-side toolchain execution (`esp32gorge`), rather than ad-hoc string templating.

---

## 3. Core Philosophy: The Zen of ESP32Gorge

### 3.1 Configuration Describes Hardware & Intent; Rust Describes Behavior
- **ESPF (`.espf.txt`) is strictly declarative** (see `docs/003-espf-format.md`). It describes the chip, system policies, physical peripherals, connected devices, and software services. **ESPF must never contain executable application code** (no inline expressions or `lambda:` blocks).
- **`src/app.rs` is ordinary Rust.** Application logic lives beside the configuration and interacts with a generated `Context` exposing typed, logical handles as public fields (`ctx.delay`, `ctx.led`, `ctx.sensor`, etc.), each documented with the ESPF declaration it came from.

### 3.2 Explicit Over Implicit: Require, Don't Silently Infer
Capabilities that materially alter execution model, memory footprint, or runtime behavior (such as async execution, heap allocation, or unstable HAL APIs) **must be declared explicitly** in `.espf.txt`.

- Adding a high-level feature (for example, Wi-Fi) **must not silently mutate** `runtime` from `blocking` to `async` or silently enable a heap allocator.
- Instead, peripherals and services declare **prerequisite capabilities**; the resolver fails loudly with an actionable diagnostic if the user has not explicitly opted into them.
- Defaults are allowed only when conservative and transparent (e.g., `alloc="false"` or `console` defaulting to `usb-serial-jtag` when omitted), never when they silently escalate runtime or memory guarantees.

### 3.3 Bounded, Explicit Escape Hatches
No schema covers 100% of real hardware on day one. ESP32Gorge embraces escape hatches—provided they are **explicit, quarantined, and still subject to conflict checks**:

1. **Backend-Owned Toolchain Settings:** System intent in `# esp32gorge` (`runtime`, `<console>`, `<logger>`, `<memory>`, `<panic>`) is the primary interface. Crate scaffolding and Cargo metadata are generated deterministically by the backend from catalogs in `data/`; toolchain details never leak into ESPF.
2. **Hardware Escape Hatches:** When no high-level `<device>` driver exists yet, `# devices` may declare a raw `<gpio>` pin (or `# peripherals` may export a bus) onto `Context`. That resource is **still tracked as exclusively owned** in the compiler IR so the rest of the board remains protected against pin and peripheral conflicts. Pins are always named `gpioN` (for example `gpio6`), never as bare numbers, and `pin` is a board property, not a chip property.

---

## 4. Compiler Architecture & Intermediate Representations

ESP32Gorge is structured as a five-pass compiler pipeline:

```text
  project.espf.txt (+ optional substitutions.env)
         │
         ▼  Pass 1: Parse           [esp32gorge.core, caps: []]
  RawESP32Project           (lossless CST + SpanArena)
         │
         ▼  Pass 2: Resolve & Claim [esp32gorge.core, caps: []]
  SystemIR                  (linear-token validated Board + Component arena + Diagnostics)
         │
         ▼  Pass 3: Schedule        [esp32gorge.backend.esphal, caps: []]
  InitDag                   (topologically ordered init stages; edges from SystemIR)
         │
         ▼  Pass 4: Lower           [esp32gorge.backend.esphal, caps: []]
  Vec<Artifact>             (complete Cargo.toml, config, main, platform, context, drivers)
         │
         ▼  Pass 5: Realize         [esp32gorge.cli, host IO]
  <project>/build/          (atomic sync + prune stale files; copies user src/app.rs)
```

### Stage Roles
1. **Stage 1 — Parse (`esp32gorge.core.01_syntax`):** Owns document grammar, section headers, attributes, comments, and exact source positions. Zero semantic assumptions.
2. **Stage 2 — Resolve (`esp32gorge.core.04_resolve`):** Central tag router dispatches hardware families into one `SystemIR`; families claim linear tokens on `ChipBoard` and report all problems through `Ledger`.
3. **Stage 3 — Schedule & Lower (`esp32gorge.backend.esphal`):** Each component emitter returns one self-contained `ComponentEmission`; `lower` wires `InitDag` from `SystemIR.edges`, merges Cargo dependencies, derives crate module lists from extra files, and emits `Vec<Artifact>`.
4. **Stage 4 — Realize (`esp32gorge.cli`):** Host-only layer that reads substitutions, runs Passes 1–4, writes changed artifacts atomically, and prunes stale generated files.

## 5. Architectural Invariants (Non-Negotiable)

These rules must hold across every milestone and refactor:

1. **Core Purity Invariant:**
   `esp32gorge.core` must declare `caps: []`. Parsing, schema validation, linearity verification, and `SystemIR` construction must perform zero filesystem, environment, or process IO.

2. **Backend Agnosticism of `SystemIR`:**
   `SystemIR` must never reference `esp_hal`, `embassy`, `esp_radio`, Xtensa/RISC-V linker tiers, concrete Rust crate names, or backend emitters. A future host simulator or alternative HAL backend must be able to consume `SystemIR` directly.

3. **Linear Hardware Ownership:**
   Every physical silicon resource (GPIO pin, peripheral block, DMA channel, hardware timer) is modeled as a linear singleton in `SystemIR`:
   - Physical pins and raw peripherals may be consumed **exclusively** (`consume`) or decomposed (`split`), never silently aliased.
   - Multiple devices may access the same bus only through an explicit `share` edge, which the backend must lower to an appropriate synchronization wrapper for the active execution model.

4. **Validate Before Emit:**
   Pin conflicts, unknown chips, missing capabilities, invalid project names, duplicate bindings, and `Blocking` vs `Async` mismatches must fail in Stage 1–3 with structured errors—never deferred for `rustc` or the linker to catch inside generated `build/` files.

5. **Enforceable IR Contracts Only:**
   `SystemIR` must only contain constraints that a compiler pass verifies or a backend lowers into concrete code/config (e.g., `Alloc` vs `NoAlloc`, `Blocking` vs `Async`, ownership edges). Do not add decorative, unverified budgets (such as arbitrary cycle counts or static stack estimates without an analyzer).

6. **Generated Firmware Boundary:**
   The generated binary entry (`src/bin/main.rs`), HAL/clock/logger/RTOS bring-up (`src/platform.rs`), and `Context` wiring (`src/context.rs`) are compiler-owned artifacts inside `build/`. User application code (`src/app.rs`) must never directly initialize `esp_hal::init`, timers, or raw peripheral singletons unless an explicit hardware escape hatch exported them onto `Context`.

7. **Single Source of Truth for Hardware Catalogs:**
   Supported chips, driver contracts/backend specs, and target triples live in `data/*.toml` and are projected via `codegen/*.j2` into Blood tables (`just generate`). Core projections never carry crate names or versions. Documentation and compiler logic must never maintain parallel, hand-copied lists that can drift.

8. **Lossless, Error-Reporting Parser:**
   Every syntax deviation outside the ESPF grammar produces a diagnostic with code and `SourcePos`. Nothing is silently skipped or ignored.

---

## 6. General Properties to Hold the Line On

- **Determinism & Reproducibility:** Given the same `.espf.txt`, `src/app.rs`, `data/*.toml`, and Blood emitters, `esp32gorge` must produce identical `SystemIR` and identical generated `Vec<Artifact>` output.
- **Actionable Diagnostics:** Errors must report **where** (`line:column`), **what** failed (stable error code + category), and **how to fix it** (e.g., missing prerequisite capability or conflicting owner).
- **Single, Uniform Patterns:** Prefer one explicit, obvious code structure over multiple syntactic shortcuts or clever abstractions. Avoid introducing IR nodes, trait hierarchies, or configuration layers without a demonstrated milestone need.
- **Fast, Layered Feedback Loops:**
  - Pure compiler logic is verified instantaneously via `just verify` (`blood check`, `blood lint`, `blood test`).
  - End-to-end firmware behavior is verified against real compiled `no_std` binaries in `espemu` via `just e2e`.
- **Example Integrity:** Canonical examples (`examples/minimal` for blocking, `examples/helloworld` for async/UART logging, and future hardware examples) serve as living contracts checked continuously in E2E tests.
- **Safe Paths & Clean Hygiene:** Project names are validated as package/crate-safe identifiers; generated build output is synced atomically and stale generated files are pruned while Cargo caches stay intact.

---

## 7. Backend Strategy (`esp-hal`)

For the primary `esp-hal` Rust backend:

- **Direct Artifact Emission:** Pure Blood emitters build the complete crate scaffold in memory—`Cargo.toml`, `.cargo/config.toml`, `build.rs`, `rust-toolchain.toml`, `src/lib.rs`, `src/bin/main.rs`, `src/platform.rs`, `src/context.rs`, and per-family modules such as `src/adc.rs` and `src/drivers/ws2812.rs`. No runtime `esp-generate` or `minijinja-cli` invocation is required.
- **Self-Contained Component Emitters:** Each peripheral family returns a `ComponentEmission` with its own imports, statics, pre-console statements (heap init), init statements, context field (with any context imports), Cargo dependencies, and extra source files. Global scaffold/platform emitters stay family-agnostic.
- **Data Definitions:** Chips (`data/chips.toml`), driver contracts plus backend specs (`data/drivers.toml`), and esp-hal targets (`data/esphal_targets.toml`) are projected by `codegen/*.j2` via `just generate`.
- **Maintainer-Only Codegen:** Templates under `codegen/` only generate Blood catalog tables; they are never part of the user build path.

## 8. Established Baseline vs. Open Design Frontier

### Established
- Line-oriented ESPF parser (`RawESP32Project`, `E0101`–`E0105`) with multi-error diagnostics and source excerpts.
- Pure `esp32gorge.core` (`caps: []`) vs. host-IO `esp32gorge.cli` split.
- Central tag router and linear-token `ChipBoard` covering GPIO (`led`, `button`, raw `gpio`), I2C/SPI/UART/I2S buses, PWM/LEDC timers/channels, ADC channels, WS2812 strips, Wi-Fi, and crate-backed or raw bus devices (`tmp102`, `sht31`, `ads1115`, `ina219`, `bq27220`, `tmp123`, `mhz19b`, `ili9341`, `ssd1306`).
- Dedicated families where the generic bus-device shape does not fit: `<ds18b20>` on a 1-Wire bus, `<es8311>` audio codec (two buses: I2S data plus exclusive I2C control, optional `pa` pin), and the `<memory>` PSRAM policy.
- Multi-bus devices use a dedicated family (`Component.Es8311`, `family_es8311.blood`, `emit_es8311.blood`) instead of forcing two buses into `BusDeviceComponent`/`DriverContract`; generalize only when a second two-bus device shows what to share.
- `# services` layer with `<ntp>` (an SNTP client over the Wi-Fi `embassy-net` stack) and explicit prerequisite validation.
- Direct Blood lowering to complete blocking/async Rust crates with topological init ordering, shared-bus wrappers, snapshot tests, and `espemu` E2E coverage.

### Open Design Frontier
- **More Chips & Drivers:** Add entries to `data/*.toml` and exhaustive emitter arms; new peripheral families follow the single-variant + family-file pattern.
- **More Services:** Higher-level software built on top of devices and radios (for example HTTP, MQTT, or telemetry clients atop the existing Wi-Fi stack).
- **Secondary Backends:** A host-side simulator backend consuming the same `SystemIR` so application logic can be exercised without flashing hardware.
