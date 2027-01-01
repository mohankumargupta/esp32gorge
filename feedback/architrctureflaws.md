From a modern software architecture perspective, the codebase has a strong foundational idea—**Functional Core, Imperative Shell** (`esp32gorge.core` with `caps: []` driving an effectful host emitter) paired with a deterministic **virtual-hardware E2E pyramid** (`espemu` + WASM parts in `e2e/parts/`).

However, looking at the structural boundaries, data flow, and build lifecycle as a whole, several deeper architectural tensions emerge:

---

### 1. Compiler & IR Architecture

* **Inverted Dependency Between Pure Core and Stage 3 Tooling**
  * `VISION.md` frames `SystemIR` as a backend-agnostic hardware/intent graph (capable of targeting a host simulator `SimPlan` in addition to `esp-hal`).
  * In practice, `esp32gorge.core` depends directly on Stage 3 implementation details: `profiles.blood` and `esp-generate-options.blood` model `esp-generate` CLI flags (`ProbeRs`, `StackSmashingProtection`, `UnstableHal`), `resolve.blood` requires `<esp-generate profile="..." />`, and `drivers.blood` stores crates.io package names (`crate_name`), semver strings (`version`), and Cargo features (`async_feature`).
  * **Architectural fix:** Move crates.io coordinates, Cargo features, and `esp-generate` profile mappings out of `esp32gorge.core` into the `esp-hal` backend (`pkg/esp32gorge/`). Core should only validate abstract hardware capabilities, bus protocols, and address/pin constraints.

* **Split Source of Truth Inside `SystemIR`**
  * `SystemIR` stores hardware topology in two parallel forms that must be kept in sync manually:
    1. A relational resource graph (`resources: Vec<ResourceDecl>`, `uses: Vec<ResourceUse>`).
    2. Denormalized domain tables (`buses: Vec<BusDecl>`, `devices: Vec<DeviceDecl>`, `app_surface.handles: Vec<AppHandle>`).
  * Because `BusDecl`, `DeviceDecl`, and `AppHandle` hold raw pin numbers (`u8`) and string IDs rather than referencing `ResourceId`s—and because `uses` are assembled separately—`ir.blood` has to run cross-table reconciliation checks (`validate_app_handles`, `validate_device_bus_edges`) to prove the two views agree.
  * Similarly, `AppSurface` (`ir.app_surface.handles`) only tracks GPIO handles (`<led>`, `<button>`, `<gpio>`), while bus devices (`<tmp102>`, `<tmp123>`, `<mhz19b>`) bypass `AppSurface` and feed `Context` via `ir.devices`, splitting the `Context` API contract in two.

* **Span Erasure at the IR Boundary & Single-Error Abort**
  * `espf.blood` tracks exact `SourcePos` on sections, elements, and attributes, but `SystemIR` drops all provenance. Any error detected in `validate_ir` (such as a pin conflict or invalid pin number) loses its source location and falls back to `# esp32gorge`'s header line (`raw.sections[header_idx].at` in `resolve.blood`).
  * Both `parse` and `resolve` abort on the first failure (`fails { Error }`) rather than collecting diagnostics (`Vec<Diagnostic>`), forcing a slow edit-compile loop on multi-error files.

* **Asymmetric Extensibility ("Data-Driven Front, Hardcoded Back")**
  * `data/drivers/manifest.toml` looks like a declarative plugin registry, yet driver integration is smeared across 4 layers: `manifest.toml` (metadata), `lower.blood` (shared-bus crates), `context.rs.j2` (Rust type signatures + inline raw drivers like `Tmp123` and `Mhz19b`), and `platform.rs.j2` (constructors + `StaticCell` mutexes). There is no driver codegen descriptor or structured adapter interface separating bus/wrapper synthesis from device instantiation.

* **Jagged Support Matrix in Chip Catalogs**
  * `data/chips.toml` lists 11 chips in `chips.available`, but only `esp32c3` and `esp32c6` have `[chip_capabilities.*]`. The other 9 chips pass `<project chip="esp32s3" />` resolution and only fail if a pin is declared, while `strapping_pins`, `reserved_pins`, and `peripheral_counts` sit completely unused by Stage 2.

---

### 2. Codegen & Build System Architecture

* **Runtime Scaffolding (`esp-generate`) + String Surgery vs. Owned Templates**
  * On every `esp32gorge build`, `emit.blood` shells out to `esp-generate --headless` in a staging directory, copies the output into `build/`, patches `Cargo.toml` with `text.replace("[dependencies]", ...)`, invokes `minijinja-cli` 4 separate times with hand-serialized unescaped JSON passed via `-D` flags, and copies `src/app.rs`.
  * **Architectural consequences:**
    * **Fragile coupling to an external scaffold:** `esp32gorge` does not own `Cargo.toml`, `.cargo/config.toml`, or `rust-toolchain.toml`, so `e2e/conftest.py` even has to parse `esp-generate`'s generated `.cargo/config.toml` with a regex (`--chip\s+(\S+)`) just to figure out what chip and ELF path were built.
    * **Non-hermetic `build/` directory:** `emit.blood` overwrites files in `out_dir` without pruning stale artifacts from earlier builds, and re-runs `esp-generate` from scratch with no caching or lockfile stability.
    * **Lossy IR-to-Template Boundary:** `EspHalPlan` collapses `Option` fields from `SystemIR` into sentinel values (`cs: 0`, `address: 0`, `mode: ""`) before serializing JSON, even though `0` is a valid GPIO pin on ESP32-C3/C6. Passing a single strongly structured `plan.json` file (preserving `null`/tagged unions) to one template pass would eliminate both sentinel ambiguity and repeated CLI invocations.

* **Developer Experience (DX) Split Around `src/app.rs`**
  * In `examples/<name>/`, `src/app.rs` sits beside `<name>.espf.txt` with no `Cargo.toml` or generated `crate::Context` visible to it. As a result, `rust-analyzer` and `cargo check` cannot typecheck `src/app.rs` in its home directory—IDE feedback only works inside the generated `build/` copy, where edits are overwritten on the next `esp32gorge build`.
  * A modern codegen layout keeps `build/` as a Cargo target/generated crate or exposes a generated `board`/`context` crate that the user's crate depends on via path dependency, so `src/app.rs` gets first-class IDE support without living inside an overwritten directory.

---

### 3. Generated Firmware Runtime Architecture

* **Monolithic `Context` & Unused Embassy `Spawner`**
  * `templates/rust_generated/src/bin/main.embassy.rs` passes `spawner: Spawner` into `platform::run(spawner)`, which immediately discards it (`let _ = spawner;`).
  * `platform::run` moves every peripheral and driver into a single `Context` struct owned by `app::run(mut ctx)`. Because `Context` only exposes `&mut self` accessors (`ctx.temp_a()`, `ctx.status_led()`), an async app cannot spawn independent Embassy tasks that each own a device or split peripherals cleanly—despite `main.embassy.rs` booting an async executor.
* **Swallowed Hardware Init Failures**
  * In `platform.rs.j2`, bus creation calls `.unwrap()`, while `ads1115` silently ignores configuration failure (`let _ = adc.write_config(None).await;`). There is no uniform startup error policy.

---

### 4. Verification & Repository Architecture

* **Missing Middle Layer in the Test Pyramid**
  * `just verify` tests pure Blood logic (`parse`, `resolve`, `ir`, `lower`, `emit` CLI arg construction) in milliseconds, and `just e2e` runs full `esp-generate` + `cargo build` + `espflash` + `espemu` co-simulation (minutes, heavy toolchain dependencies).
  * There is **no fast Stage 3/4 golden snapshot test** verifying that `SystemIR -> EspHalPlan -> rendered templates` produces expected Rust/Cargo output without running `esp-generate` or `rustc` (which is why `NEW.md` had to suggest manually saving `/tmp/baseline_*` directories to `diff`).
* **Generated Code Drift Risk**
  * `justfile` runs `generate` before `e2e`, but `verify: check lint test` does **not** run `generate` or assert that `pkg/esp32gorge/core/{chips,drivers,esp-generate-options}.blood` match `data/*.toml`.
* **Planning / Duplicate Docs Mixed Into Repo Root**
  * `ESCAPEHATCH.md` and `ESPGENERATE.md` are identical duplicates, `LICENSE.md` is empty, and design-transition docs (`NEW.md`, `possible_milestones.md`, `kit-langton-principles.md`, `devices.tsv`) sit at the root alongside `VISION.md` and `README.md`, obscuring which documents represent current contracts vs. historical scratchpads.
