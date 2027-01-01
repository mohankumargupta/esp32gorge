The architecture’s brittleness is most exposed at the **seams between stages**—places where assumptions aren’t enforced by types or tests and instead rely on multiple hand-written files staying silently aligned.

Ranked from highest to lowest blast radius:

---

### 1. The `esp-generate` + `Cargo.toml` Patching Seam (`pkg/esp32gorge/emit.blood`, `lower.blood`)
This is the most fragile runtime boundary in the project:
* **Unchecked `Cargo.toml` text surgery:** `apply_cargo_dependencies` inserts dependencies via `text.replace("[dependencies]", ...)` and checks existence via substring matching (`cargo_has_dependency`). If `esp-generate` changes its `Cargo.toml` layout or emits a different version of a shared crate (for instance, `embassy-sync` or `esp-hal`), `esp32gorge` either silently skips adding its required version or breaks compilation downstream—because `lower.blood` hardcodes crate versions (`embassy-sync = "0.8.0"`, `embassy-embedded-hal = "0.6.0"`, `embedded-hal-bus = "0.3.0"`, `static_cell = "2.1.1"`) independently of `esp-generate`.
* **External tool drift:** Re-running `esp-generate --headless` on every build couples every `esp32gorge build` to whatever template `esp-generate` currently generates on the host. Even `e2e/conftest.py` has to regex-parse `--chip` out of `.cargo/config.toml` just to find the built target and ELF.
* **Non-hermetic `build/` directory:** `emit()` overwrites files in `build/` without deleting stale files from previous builds, so changing runtime (`async -> blocking`) or removing files can leave orphaned Rust modules behind.

---

### 2. Adding or Changing a Driver Across 4 Unchecked Layers (`manifest.toml` ↔ `lower.blood` ↔ `*.j2`)
* **Silent miscompilation fallback:** `data/drivers/manifest.toml` defines `init`, and `drivers.blood` generates it, but `DevicePlan` drops it. Both `context.rs.j2` (`device_type`) and `platform.rs.j2` dispatch on `d.driver == "..."` and end with `{% else %} tmp1x2::Tmp1x2`. Adding a new driver to `manifest.toml` without editing both Jinja templates passes `blood check`, `blood test`, and `minijinja-cli --strict`, and **silently emits `tmp1x2` Rust code** until `rustc` fails.
* **Cross-file type coupling:** The generic parameters of shared-bus wrappers (`I2cDevice<'static, CriticalSectionRawMutex, ...>`, `SpiDevice<'static, ..., Output<'static>>`, `RefCellDevice<'static, ..., Delay>`) and error types (`SpiDeviceError<..., Infallible>`) are independently spelled out in `context.rs.j2`, `platform.rs.j2`, and `lower.blood`. Any HAL or wrapper crate bump breaks multiple template macros simultaneously.
* **No fast template verification:** `just verify` never renders `.j2` templates or runs `just generate`. A typo in `context.rs.j2` or `platform.rs.j2`—or stale `data/*.toml` vs `*.blood`—is invisible until a full `just e2e` (`esp-generate` + `cargo build`) runs.

---

### 3. Codegen Name Collisions in Generated Rust (`resolve.blood` ↔ `platform.rs.j2`)
* `check_handle_name` in `pkg/esp32gorge/core/resolve.blood` only reserves `"delay"`, `"new"`, and `RUST_KEYWORDS`.
* Meanwhile, `platform.rs.j2` binds user `id`s directly as local variables in the same scope as compiler-internal locals:
  ```rust
  let peripherals = esp_hal::init(config);
  ...
  let {{ bus.name }} = ...;
  let {{ bus.name }}_bus = ...;
  let {{ d.name }} = ...;
  let {{ h.name }} = ...;
  ```
* Naming a device `id="peripherals"`, `id="i2c0_bus"`, `id="timg0"`, or `id="config"` passes all Stage 1–3 checks and **shadows `peripherals` / `<bus>_bus` mid-function** inside `platform.rs`, breaking `rustc` on the very next pin or device lookup.

---

### 4. Lossy IR/JSON Boundary & Unescaped CLI Serialization (`lower.blood`, `emit.blood`)
* **Sentinel `0` ambiguity with GPIO 0:** `EspHalPlan` collapses `Option<u8>`/`Option<u64>` into `cs: 0` and `address: 0`, and `emit.blood` serializes `"cs":0`. Since **GPIO 0 is a real pin** on `esp32c3` and `esp32c6`, any downstream logic checking `cs` without gating on bus/driver kind cannot tell "no CS pin" apart from `gpio0`.
* **Unescaped JSON on the CLI:** `emit.blood` constructs JSON via raw string interpolation (`"${handle.name}"`, `"${bus.mode}"`) and passes it to `minijinja-cli` via `-D` flags. As soon as free-form string attributes appear (e.g., Wi-Fi SSIDs/passwords or `env:NAME` substitutions from M5), quotes, backslashes, or special characters will break `minijinja-cli` parsing.

---

### 5. Unenforced Hardware Guarantees & Blamed-Wrong Diagnostics (`resolve.blood`, `ir.blood`)
* **Dead chip catalog safety checks:** `chip_reserved_pins` (SPI flash pins `gpio11`–`gpio17` on `esp32c3`) and `chip_peripheral_count` (`i2c: 1`, `spi: 1`) exist in `chips.blood` and are tested in `chips_tests.blood`, **but are never called by `resolve` or `validate_ir`**. Users can claim flash pins or `i2c1` on `esp32c3` and Stage 2 accepts them.
* **Unclaimed peripheral blocks:** `claim_peripheral` in `resolve.blood` discards `id` and `uses` (`let _ = id; let _ = uses`). A bus declared with zero devices leaves no `ResourceUse` for its silicon block in `SystemIR`.
* **Broken error positions:** `resolve()` catches every `IrError` (pin conflicts, invalid pins, ownership errors) and attaches `at: raw.sections[header_idx].at`—pointing hardware wiring errors to `# esp32gorge` at the top of the file instead of the offending device or bus line.
* **Core/Backend boundary leakage:** `SystemIR` carries `esp-generate`-specific concepts (`BackendHints`, `ProbeRs`, `UnstableHal`, `StackSmashingProtection`) and `DriverSpec` in `esp32gorge.core` carries Cargo crate metadata—meaning adding a second backend (`SimPlan`) will immediately collide with `esp-hal`-coupled assumptions inside `core`.
