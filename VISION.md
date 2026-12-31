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
- **`src/app.rs` is ordinary Rust.** Application logic lives beside the configuration and interacts with a generated `Context` exposing typed, logical handles (`ctx.delay()`, and in later milestones `ctx.led()`, `ctx.sensor()`, etc.).

### 3.2 Explicit Over Implicit: Require, Don't Silently Infer
Capabilities that materially alter execution model, memory footprint, or runtime behavior (such as async execution, heap allocation, or unstable HAL APIs) **must be declared explicitly** in `.espf.txt`.

- Adding a high-level feature (for example, Wi-Fi in future milestones) **must not silently mutate** `runtime` from `blocking` to `async` or silently enable a heap allocator.
- Instead, peripherals and services declare **prerequisite capabilities**; the resolver fails loudly with an actionable diagnostic if the user has not explicitly opted into them.
- Defaults are allowed only when conservative and transparent (e.g., `alloc="false"` or `console` defaulting to `usb-serial-jtag` when omitted), never when they silently escalate runtime or memory guarantees.

### 3.3 Bounded, Explicit Escape Hatches
No schema covers 100% of real hardware on day one. ESP32Gorge embraces escape hatches—provided they are **explicit, quarantined, and still subject to conflict checks**:

1. **Toolchain / Build Escape Hatches:** System intent in `# esp32gorge` (`runtime`, `<console>`, `<logger>`, `<memory>`, `<panic>`) is the primary interface. Tool-specific flags or overrides (such as `<esp-generate ... />` or `<options>` for `probe-rs`, `embedded-test`, or `stack-smashing-protection`) live in a dedicated backend-override bucket rather than polluting the core hardware model, and are still cross-checked for contradictions.
2. **Hardware Escape Hatches:** When no high-level `<device>` driver exists yet, `# devices` may declare a raw `<gpio>` pin (or `# peripherals` may export a bus) onto `Context`. That resource is **still tracked as exclusively owned** in the compiler IR so the rest of the board remains protected against pin and peripheral conflicts. Pins are always named `gpioN` (for example `gpio6`), never as bare numbers, and `pin` is a board property, not a chip property.

---

## 4. Compiler Architecture & Intermediate Representations

ESP32Gorge is structured as a four-stage compiler pipeline:

```text
  project.espf.txt
         │
         ▼  Stage 1: Parse (esp32gorge.core — pure)
  RawESP32Project        (lossless syntax tree + SourcePos + E01xx diagnostics)
         │
         ▼  Stage 2: Resolve & Verify (esp32gorge.core — pure)
     SystemIR            (backend-agnostic hardware, capability, and ownership graph)
         │
         ▼  Stage 3: Backend Lowering (backend-specific)
   LoweredPlan           (e.g., EspHalPlan: concrete HAL bindings, topological init, deps)
         │
         ▼  Stage 4: Emit (host IO)
   <dir>/build/          (standalone Cargo project + templates + user src/app.rs)
```

### Stage Roles
1. **`RawESP32Project` (Syntax IR):** Owns document grammar, section headers, attributes, inline/block comments, and exact source positions. Zero semantic assumptions.
2. **`SystemIR` (Backend-Agnostic Semantic IR):** Owns silicon truth and system intent:
   - Target chip identity and capability constraints
   - Execution model (`Blocking | Async`) and console/logging/memory policies
   - Linear physical resources (`Pin`, `Peripheral`, `DmaChannel`, etc.)
   - Wiring and ownership graph (`consume`, `split`, `share`)
   - Logical devices, services, and the exported `Context` interface (`AppSurface`)
   - Quarantined `BackendHints` for explicit toolchain escape hatches
3. **`LoweredPlan` (Backend-Specific Plan, e.g., `EspHalPlan`):** Translates `SystemIR` into concrete target mechanics—resolving `esp-generate` options, crate dependencies, synchronization wrappers for `share` edges (`RefCellDevice` vs async `Mutex`), concrete Rust types for `Context`, and topologically ordered initialization steps (`init_steps`).
4. **`Emit` (Host Code Generation):** Executes external tooling (`esp-generate`, `minijinja-cli`), overlays `templates/rust_generated/**`, copies `src/app.rs`, and leaves build/flash workflows standard (`cargo build`, `espflash`, `espemu`).

---

## 5. Architectural Invariants (Non-Negotiable)

These rules must hold across every milestone and refactor:

1. **Core Purity Invariant:**
   `esp32gorge.core` must declare `caps: []`. Parsing, schema validation, linearity verification, and `SystemIR` construction must perform zero filesystem, environment, or process IO.

2. **Backend Agnosticism of `SystemIR`:**
   `SystemIR` must never reference `esp_hal`, `embassy`, `esp-generate`, `minijinja-cli`, Xtensa/RISC-V linker tiers, or concrete Rust crate names (except inside the explicitly quarantined `BackendHints` escape-hatch container). A future host simulator (`SimPlan`) or alternative HAL backend must be able to consume `SystemIR` directly.

3. **Linear Hardware Ownership:**
   Every physical silicon resource (GPIO pin, peripheral block, DMA channel, hardware timer) is modeled as a linear singleton in `SystemIR`:
   - Physical pins and raw peripherals may be consumed **exclusively** (`consume`) or decomposed (`split`), never silently aliased.
   - Multiple devices may access the same bus only through an explicit `share` edge, which the backend must lower to an appropriate synchronization wrapper for the active execution model.

4. **Validate Before Emit:**
   Pin conflicts, unknown chips, missing capabilities, invalid project names, duplicate bindings, and `Blocking` vs `Async` mismatches must fail in Stage 1–3 with structured errors—never deferred for `rustc` or the linker to catch inside generated `build/` files.

5. **Enforceable IR Contracts Only:**
   `SystemIR` and `LoweredPlan` must only contain constraints that a compiler pass verifies or a backend lowers into concrete code/config (e.g., `Alloc` vs `NoAlloc`, `Blocking` vs `Async`, ownership edges). Do not add decorative, unverified budgets (such as arbitrary cycle counts or static stack estimates without an analyzer).

6. **Generated Firmware Boundary:**
   The generated binary entry (`src/bin/main.rs`), HAL/clock/logger/RTOS bring-up (`src/platform.rs`), and `Context` wiring (`src/context.rs`) are compiler-owned artifacts inside `build/`. User application code (`src/app.rs`) must never directly initialize `esp_hal::init`, timers, or raw peripheral singletons unless an explicit hardware escape hatch exported them onto `Context`.

7. **Single Source of Truth for Hardware & Toolchain Catalogs:**
   Supported chips and toolchain options live in `data/*.toml` and are code-generated into Blood (`just generate`). Documentation and compiler logic must never maintain parallel, hand-copied lists that can drift. External tool versions remain pinned in `README.md`.

8. **Lossless, Error-Reporting Parser:**
   Every syntax deviation outside the ESPF grammar produces a diagnostic with code and `SourcePos`. Nothing is silently skipped or ignored.

---

## 6. General Properties to Hold the Line On

- **Determinism & Reproducibility:** Given the same `.espf.txt`, `src/app.rs`, `data/*.toml`, and templates, `esp32gorge` must produce identical `SystemIR`, identical `LoweredPlan`, and identical generated Rust files.
- **Actionable Diagnostics:** Errors must report **where** (`line:column`), **what** failed (stable error code + category), and **how to fix it** (e.g., missing prerequisite capability or conflicting owner).
- **Single, Uniform Patterns:** Prefer one explicit, obvious code structure over multiple syntactic shortcuts or clever abstractions. Avoid introducing IR nodes, trait hierarchies, or configuration layers without a demonstrated milestone need.
- **Fast, Layered Feedback Loops:**
  - Pure compiler logic is verified instantaneously via `just verify` (`blood check`, `blood lint`, `blood test`).
  - End-to-end firmware behavior is verified against real compiled `no_std` binaries in `espemu` via `just e2e`.
- **Example Integrity:** Canonical examples (`examples/minimal` for blocking, `examples/helloworld` for async/UART logging, and future hardware examples) serve as living contracts checked continuously in E2E tests.
- **Safe Paths & Clean Hygiene:** Project names are validated as package/crate-safe identifiers; temporary staging directories are cleaned up (`defer`); `.git` metadata from scaffolding tools is stripped before writing `build/`.

---

## 7. Backend Strategy (`esp-hal` + `esp-generate` + Templates)

For the primary `esp-hal` Rust backend:

- **Cargo/Toolchain Scaffolding:** Generated via `esp-generate` (`--headless`) using options derived by `EspHalPlan` from `SystemIR` capabilities (and optional `BackendHints` overrides). `esp-generate` owns `Cargo.toml`, `build.rs`, `rust-toolchain.toml`, `.cargo/config.toml`, and `.cargo/esp-config.toml`.
- **Source Overlay:** `esp32gorge` renders `templates/rust_generated/**` via `minijinja-cli` (`--strict --autoescape none`) to produce `src/bin/main.rs`, `src/lib.rs`, `src/context.rs`, and `src/platform.rs`, and embeds the user's `src/app.rs`.
- **Data Definitions:** Supported chips and `esp-generate` profiles/features are defined exclusively in `data/chips.toml` and `data/esp-generate-options.toml` (compiled into `pkg/esp32gorge/core/` via `just generate`).

*(Note: `esp-generate` and `minijinja-cli` are implementation choices of the `esp-hal` emitter backend and may evolve independently of `.espf.txt` and `SystemIR`.)*

---

## 8. Established Baseline vs. Open Design Frontier

### Established (M1 Baseline)
- Line-oriented ESPF parser (`RawESP32Project`, `E0101`–`E0105`).
- Pure `esp32gorge.core` vs host-IO `esp32gorge` package split.
- Dual-runtime Rust scaffolding (`blocking` and `embassy` async) with configurable console output (`uart` / `usb-serial-jtag`) and `Context` / `Delay` boundary.
- Automated `espemu` firmware boot and UART verification (`just e2e`).

### Open Design Frontier (M2+)
- **Chip Capability Catalogs:** Per-chip pin counts, GPIO matrix / ADC / peripheral instance tables to drive Stage 2 hardware validation.
- **Bus & Driver Integration:** Declarative device manifests mapping `<device>` tags (`<led>`, `<button>`, `<scd4x>`, `<ili9341>`, etc.) to crates.io `embedded-hal(-async)` drivers, Cargo features, and `Context` accessor APIs.
- **Shared Bus Lowering:** Ergonomic rules for lowering `share(bus)` across single-context blocking (`RefCellDevice`), cross-interrupt (`CriticalSectionDevice`), and async (`embassy_embedded_hal` `Mutex`).
- **Secondary Backends:** A host-side `SimPlan` backend consuming `SystemIR` so application logic in `src/app.rs` can be exercised against simulated buses without flashing or full chip emulation.
