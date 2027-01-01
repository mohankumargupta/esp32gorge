Across the codebase, the core compiler pipeline (`parse -> resolve -> lower -> emit`) is cleanly laid out, but several areas violate **OCP**, **DRY**, **SRP/DIP**, and basic type/diagnostic discipline. Here are the concrete spots found in the files:

---

### 1. Open/Closed Principle (OCP) Violations

* **Hardcoded driver dispatch & silent fallback in Rust templates** (`templates/rust_generated/src/context.rs.j2`, `templates/rust_generated/src/platform.rs.j2`, `pkg/esp32gorge/lower.blood`):
  * `data/drivers/manifest.toml` and `DriverSpec` (`pkg/esp32gorge/core/drivers.blood`) define an `init` key per driver, yet `DevicePlan` in `lower.blood` drops `init`, and both `context.rs.j2` and `platform.rs.j2` dispatch every driver via `if/elif/else` chains on `d.driver`.
  * Both `device_type(d)` in `context.rs.j2` and the device-init loop in `platform.rs.j2` end with a **silent `{% else %}` fallback to `tmp1x2::Tmp1x2`**. Adding a driver to `manifest.toml` without updating both templates passes Stages 1–3 and silently generates `tmp1x2` code.
* **Tightly coupled shared-bus crate versions** (`pkg/esp32gorge/lower.blood` vs `context.rs.j2` / `platform.rs.j2`):
  * `plan_cargo_dependencies` hardcodes `"static_cell = \"2.1.1\""`, `"embedded-hal-bus = \"0.3.0\""`, `"embassy-embedded-hal = \"0.6.0\""`, `"embassy-sync = \"0.8.0\""`, `"embedded-hal = \"1.0.0\""`, and `"embedded-hal-async = \"1.0.0\""`. Changing a wrapper strategy in the templates requires editing `lower.blood` in lockstep, and `embedded-hal` is only added when `any_shared_spi` is true because `Tmp123Bus` conditionally references it.

---

### 2. DRY (Don't Repeat Yourself) Violations

* **Entire `run` function duplicated in `templates/rust_generated/src/platform.rs.j2`**:
  * The `{% if runtime == "embassy" %}` and `{% else %}` branches duplicate ~130 lines: CPU clock/HAL init, console macro setup, `i2c`/`spi`/`uart` configuration, all 6 driver instantiation branches, GPIO handle construction, and `Context::new(...)`.
  * This duplication already introduced dead/invalid template code: the **blocking** (`{% else %}`) branch still contains `{% elif d.driver == "bq27220" %}` emitting `bq27220_async::Bq27220::new(RefCellDevice::new(...))`, even though `bq27220` is async-only.
* **Blocking vs. async method duplication in `templates/rust_generated/src/context.rs.j2`**:
  * `Tmp123Bus`, `Tmp123::read_raw`, `Tmp123::read_temperature` (including the `0.0625` scaling), and `Mhz19b::read_co2` duplicate their logic across `embassy` and blocking blocks.
  * The verbose concrete shared-bus Rust types (`embassy_embedded_hal::shared_bus::asynch::...`, `embedded_hal_bus::...::RefCellDevice<...>`) are also duplicated across `context.rs.j2` and `platform.rs.j2`.
* **Triplicated bus device counting & duplicated sharing threshold**:
  * `count_devices_on_bus` (`pkg/esp32gorge/core/ir.blood`), `count_devices_on_list` (`pkg/esp32gorge/core/resolve.blood`), and `devices_on_bus` (`pkg/esp32gorge/lower.blood`) all implement the exact same loop counting `DeviceDecl`s per `bus_id`.
  * `bus_ownership_for_device_count` (`ir.blood`) defines `count > 1` as shared, while `lower.blood` duplicates `devices_on_bus(ir, bus.id) > 1` directly in `plan_buses` and `plan_devices`.
* **Duplicate helper logic in Stage 1 & Stage 2**:
  * `pkg/esp32gorge/core/espf.blood`: `is_name_start` and `is_section_name_start` have identical implementations.
  * `pkg/esp32gorge/core/resolve.blood`: `resolve_spi` duplicates `claim_pin_attr`'s body (`parse_gpio_pin` + `ensure_resource` + `uses.push`) inline for the optional `miso` pin instead of extracting a shared `claim_pin_value` helper.
* **Duplicate documentation files**:
  * `ESCAPEHATCH.md` and `ESPGENERATE.md` are byte-for-byte identical copies of the same document.
* **Duplicated test logic & boilerplate**:
  * `e2e/test_examples.py` already runs `test_example_boots` across all 15 `examples/*`, while `e2e/examples/{blinky,blinky_async,minimal,shared_i2c,shared_i2c_async}/test_*.py` repeat the same 3-line bootloader assertions.
  * `pkg/esp32gorge/core/espf_tests.blood` and `resolve_tests.blood` repeat the same 6–9 line `try { ... } catch { ... }` error-extraction boilerplate in ~35 tests instead of using `expect_parse_error(src)` / `expect_resolve_error(src)` helpers.

---

### 3. Single Responsibility & Dependency Inversion (SRP / DIP)

* **Monolithic `resolve()`** (`pkg/esp32gorge/core/resolve.blood`):
  * `resolve.blood` (~650 lines) mixes symbol indexing, attribute-shape checking, header policies, bus/pin/driver validation, resource-use construction, and `IrError` conversion inside a single ~180-line `resolve()` function.
* **Backend/Cargo details inside `esp32gorge.core`** (`pkg/esp32gorge/core/drivers.blood`, `esp-generate-options.blood`, `profiles.blood`):
  * `VISION.md` states `esp32gorge.core` / `SystemIR` must stay backend-agnostic (capable of targeting a future host `SimPlan`). However, `DriverSpec` in `esp32gorge.core` stores crates.io package names (`crate_name`), semver strings (`version`), and Cargo feature flags (`async_feature`), and `profiles.blood` / `ir.blood` encode `esp-generate`-specific tooling options (`ProbeRs`, `EmbeddedTest`, `StackSmashingProtection`, `UnstableHal`).
* **Split `Context` surface model** (`pkg/esp32gorge/core/ir.blood`):
  * GPIO handles (`<led>`, `<button>`, `<gpio>`) live in `ir.app_surface.handles`, whereas bus-attached devices (`<tmp102>`, `<tmp123>`, `<mhz19b>`) live in `ir.devices` with no `AppSurface` entries, even though both become `ctx.<id>()` methods on `Context`.

---

### 4. Basic Engineering Hygiene (Types, Diagnostics, Dead Checks, Host I/O)

* **Sentinel values replacing `Option`s** (`pkg/esp32gorge/lower.blood`, `emit.blood`):
  * `SystemIR` uses `Option` (`DeviceDecl.address`, `DeviceDecl.cs`, `BusDecl.mode`), but `EspHalPlan` flattens them into magic sentinels: `address: 0`, `cs: 0`, `mode: ""`. On `esp32c3` and `esp32c6`, **GPIO 0 (`cs = 0`) is a valid physical pin**, so `0` is ambiguous with a real CS pin if a template or helper forgets to gate on driver/bus kind.
* **Stringly-typed `DriverSpec.bus`** (`pkg/esp32gorge/core/drivers.blood`, `resolve.blood`, `lower.blood`):
  * Unlike `ProfileSpec.execution` (which uses the `ExecutionModel` enum), `DriverSpec.bus` is an untyped `str` (`"i2c"`, `"spi"`, `"uart"`), forcing repeated `BusKind <-> str` conversions and string comparisons across `resolve.blood` and `lower.blood`.
* **Catalog capability data validated in tests but unused by the compiler** (`pkg/esp32gorge/core/chip_catalog.blood`, `resolve.blood`, `ir.blood`):
  * `chip_strapping_pins`, `chip_reserved_pins`, and `chip_peripheral_count` are implemented and tested in `chips_tests.blood`, but **never called** by `resolve.blood` or `ir.blood`. Consequently:
    * `validate_pin_resources` accepts flash-reserved pins (`gpio11`–`gpio17` on `esp32c3`).
    * `bus_peripheral` blindly maps `id="i2c1"` to `"I2C1"` without checking `chip_peripheral_count("esp32c3", "i2c") == 1`.
  * `CHIPS` in `pkg/esp32gorge/core/chips.blood` is also unused (`CHIP_SPECS` duplicates the same names).
* **Dead parameters in `claim_peripheral`** (`pkg/esp32gorge/core/resolve.blood`):
  * `claim_peripheral` accepts `id` and `uses` and immediately discards them (`let _ = id; let _ = uses`). A declared bus with zero attached devices therefore leaves **no `ResourceUse`** for its peripheral block in `SystemIR`.
* **Wrong `SourcePos` on IR errors** (`pkg/esp32gorge/core/resolve.blood`):
  * `resolve()` wraps any `IrError` (e.g., an out-of-range pin on a device in `# devices`) with `at: raw.sections[header_idx].at`, blaming `# esp32gorge` at the top of the file instead of the offending element.
* **Manual unescaped JSON & repeated subprocesses** (`pkg/esp32gorge/emit.blood`):
  * `gpio_handles_json`, `buses_json`, and `devices_json` concatenate JSON via string interpolation without escaping, and `emit` invokes `minijinja-cli` once per `.j2` file (4 subprocesses) passing JSON via `-D` flags.
* **Fragile `Cargo.toml` patching & uncleaned `build/`** (`pkg/esp32gorge/emit.blood`):
  * `apply_cargo_dependencies` relies on `text.replace("[dependencies]", ...)` and skips existing dependencies by substring check (`cargo_has_dependency`) without checking version or feature compatibility, and silently returns if `Cargo.toml` is missing.
  * `emit()` overwrites files in `out_dir` (`build/`) without removing stale files left behind from earlier builds.
* **Stale error messages/comments** (`pkg/esp32gorge/core/resolve.blood`):
  * The file header and `reject_elements` still say `"M1 only resolves the minimal example... and empty hardware sections"` despite full peripheral, GPIO, and bus-driver resolution being active.
