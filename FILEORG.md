Your instinct is dead on. Reading the current repo—especially `pkg/esp32gorge.core/`—the directory layout does **not** match the 5-pass pipeline in `architecture/architecture.md`, and adding a peripheral or device genuinely forces scattered edits across unrelated files.

Below is an audit of the concrete structural smells present in the codebase right now, followed by a target file organization and the specific code seams that need to be tightened so **"one extension = one obvious place."**

---

### 1. Why the Current Repo Feels Muddy (Concrete Smells Found in the Files)

#### A. `pkg/esp32gorge.core/` is a flat alphabetical soup of 4 different concerns + dead legacy code
All 30 `.blood` files sit flat in `pkg/esp32gorge.core/`. Alphabetical order mixes syntax parsing, generated catalogs, IR types, diagnostic formatting, and domain resolvers together. Worse, it still carries leftovers from before M4 replaced `esp-generate` and `minijinja-cli`:
- **Unused/stale catalog:** `pkg/esp32gorge.core/drivers.blood` (`DRIVER_SPECS`, generated from `data/drivers/manifest.toml` via `templates/drivers.blood.j2`) still puts `crate_name`, `version`, and `async_feature` inside `core` and isn't used anywhere—`drivers_core.blood` + `drivers_esphal.blood` replaced it.
- **Obsolete toolchain schema in core:** `esp-generate-options.blood`, `profiles.blood`, and `Capability` in `policy.blood` live in `core` even though `backend.esphal` no longer invokes `esp-generate` at all.
- **Dead Jinja firmware pipeline at repo root:** `templates/rust_generated/**`, `templates/fixtures/**`, and `scripts/check-templates.sh` (still wired into `justfile`'s `verify`) test the *old* Jinja templates, not the actual Blood emitters in `pkg/esp32gorge.backend.esphal/`. Plus duplicate root docs (`ESCAPEHATCH.md` == `ESPGENERATE.md`, `NEW.md`, `possible_milestones.md`, `planningnewarchitecture.md`, empty `LICENSE.md`).

#### B. Adding a peripheral forces edits to *other* peripheral resolvers
Because `resolve.blood` calls 6 domain functions that **each re-scan `# peripherals` or `# devices` independently**, resolvers have to maintain negative tag whitelists so they don't reject each other's elements:
- `pkg/esp32gorge.core/resolve_buses.blood` has:
  ```blood
  } else if el.tag == "ledc" || el.tag == "wifi" {
      // Resolved by resolve_pwm and resolve_wifi.
  }
  ```
- `pkg/esp32gorge.core/resolve_devices.blood` has:
  ```blood
  if el.tag != "led" && el.tag != "button" && el.tag != "gpio" && el.tag != "pwm" && el.tag != "adc" {
  ```
Adding `<adc>` or `<wifi>` required editing `resolve_buses.blood` or `resolve_devices.blood`—a textbook OCP violation.

#### C. `Component` matching and bus/timer scans are duplicated ~10 times
Every time you add a `Component` variant (`PwmTimer`, `PwmChannel`, `AdcChannel`, `Wifi`), you have to add dummy `Component.X(_) => {}` arms across:
- **6 separate scans in `ir.blood`** (`find_bus`, `find_bus_node`, `has_wifi`, `has_adc_unit`, `find_pwm_timer`, `has_pwm_channel`)
- **`resolve_devices.blood`** (`bus_device_count`) and **`emit_buses.blood`** (`bus_device_count` — exact duplicate!)
- **`resolve_pwm.blood`** (`find_timer_node`)
- **`lower.blood`** (`find_bus_node`, `find_timer_node`, `has_adc_channels` — duplicating `ir.blood`, even though `ir.edges` already exists!)
- **`emit_adc.blood`** (`emit_adc_module`)

#### D. `backend.esphal` leaks peripheral details back into the global scaffold/platform files
`ComponentEmission` (`emission.blood`) is supposed to be the rigid "Eurorack contract" so `emit_platform.blood` and `emit_scaffold.blood` stay generic—but right now:
- **`emit_platform.blood` string-matches Wi-Fi:** `if field.rust_type.contains("WifiController") { has_wifi = true }` to inject `esp_alloc::heap_allocator!`.
- **`emit_scaffold.blood` & `lower.blood` hardcode module flags:** `CrateModules { has_drivers: bool, has_adc: bool }` has to be updated whenever a new peripheral emits its own Rust module (`src/adc.rs`).
- **`lower.blood` duplicates `ir.edges` resolution:** it manually re-finds bus/timer nodes to build `InitDag` edges instead of translating `ir.edges` directly.

#### E. Adding a bus device splits one driver across 2 TOMLs + 4 switches
Right now a driver requires:
1. `data/drivers_core.toml` (and currently `data/drivers/manifest.toml`!)
2. `data/drivers_esphal.toml` (whose `rust_type` field is actually ignored by `emit_drivers.blood`!)
3. `emit_drivers.blood` (`device_bus_expr` repeats the identical `if shared { if is_async ... }` block 4 times, `device_rust_type`, `emit_bus_device`)
4. `raw_drivers.blood` (if raw)

---

### 2. Target File Organization Reflecting the Pipeline

At the **top level**, the repo should separate **compiler passes** (`pkg/`), **declarative hardware data** (`data/`), **build-time generators** (`codegen/`), and **E2E / examples**:

```text
esp32gorge/
├── data/                       # Single source of truth for hardware & target tables
│   ├── chips.toml
│   ├── drivers.toml            # Unified driver table (projected into core + backends by `just generate`)
│   └── esphal_targets.toml
│
├── codegen/                    # Maintainer-only TOML -> .blood templates (never used at user build time)
│   ├── chips.blood.j2
│   ├── drivers_core.blood.j2
│   ├── drivers_esphal.blood.j2
│   └── esphal_targets.blood.j2
│
├── pkg/                        # Compiler pipeline (strict one-way dependency flow)
│   ├── esp32gorge.core/        # Pass 1 (Parse) + Pass 2 (Resolve -> SystemIR) + Backend contract [caps: []]
│   ├── esp32gorge.backend.esphal/   # Pass 3 (Schedule) + Pass 4 (Lower -> Vec<Artifact>) [caps: []]
│   ├── esp32gorge.backend.sim/      # Pass 3/4 host simulator backend [caps: []]
│   └── esp32gorge.cli/         # Pass 5 (Host IO: env load, Backend select, atomic build/ sync)
│
├── examples/                   # User-facing projects (<name>.espf.txt + src/app.rs)
└── e2e/                        # Co-sim hardware verification (espemu + parts/*.wasm)
```

*(Delete `templates/rust_generated/`, `templates/fixtures/`, `scripts/check-templates.sh`, `data/drivers/manifest.toml`, `templates/drivers.blood.j2`, `data/esp-generate-options.toml`, `templates/esp-generate-options.blood.j2`, and duplicate root markdown files once `<esp-generate>` compatibility is retired or moved purely to `backend.esphal`.)*

#### Structuring `pkg/esp32gorge.core/` by Pipeline Stage
Instead of 30 flat alphabetical files, organize `pkg/esp32gorge.core/` to mirror **Pass 1 → Catalogs → Pass 2 → Backend Contract**:

```text
pkg/esp32gorge.core/
├── 01_syntax/                  # Pass 1: text -> RawESP32Project + SpanArena
│   ├── espf.blood
│   ├── attrs.blood
│   ├── substitute.blood
│   └── syntax_tests.blood
│
├── 02_catalog/                 # Generated silicon & contract tables (no backend crates)
│   ├── chips.blood             # generated
│   ├── chip_catalog.blood
│   ├── drivers.blood           # generated from data/drivers.toml (pure DriverContract only)
│   └── driver_catalog.blood
│
├── 03_ir/                      # Pass 2 output contract & hardware allocator
│   ├── ir.blood                # SystemPolicy, Component, DepEdge, ContextExport, SystemIR
│   ├── board.blood             # ChipBoard + linear PinToken/BlockToken/DmaToken
│   ├── ledger.blood            # Ledger service & Diagnostic types
│   └── report.blood            # source-excerpt formatting + remediations
│
├── 04_resolve/                 # Pass 2 lowering: 1 central router + 1 file per hardware family
│   ├── resolve.blood           # policy + single central tag router for peripherals & devices
│   ├── resolve_common.blood
│   ├── family_gpio.blood       # <led>, <button>, <gpio>
│   ├── family_buses.blood      # <i2c>, <spi>, <uart>
│   ├── family_devices.blood    # manifest-backed bus devices
│   ├── family_pwm.blood        # <ledc>, <pwm>
│   ├── family_adc.blood        # <adc>
│   └── family_wifi.blood       # <wifi>
│
└── 05_backend/
    └── backend.blood           # Artifact, LowerError, service Backend
```

> **Note on Blood package discovery:** Verify with `BLOOD_CPU=generic blood check` whether your version of Blood automatically discovers `.blood` files in nested subdirectories under a `Package` root. If Blood only scans the package root directory, keep the exact same grouping either by using **numbered stage prefixes** (`s1_espf.blood`, `s2_ir.blood`, `s2_resolve_pwm.blood`, `s3_backend.blood`) or by splitting `esp32gorge.syntax`, `esp32gorge.ir`, and `esp32gorge.resolve` into workspace members in `workspace.blood`.

And mirror the same pipeline structure inside **`pkg/esp32gorge.backend.esphal/`**:

```text
pkg/esp32gorge.backend.esphal/
├── 01_catalog/                 # Generated esp-hal coordinates & target triples
│   ├── targets.blood
│   ├── drivers_esphal.blood
│   └── catalog.blood
├── 02_schedule/                # Pass 3: InitDag & topological order
│   ├── init_dag.blood
│   └── init_dag_tests.blood
├── 03_lower/                   # Pass 4: crate-wide orchestration & Eurorack contract
│   ├── emission.blood          # ComponentEmission (extended with pre_init_stmts + module_exports)
│   ├── cargo_dep.blood
│   ├── emit_scaffold.blood
│   ├── emit_platform.blood
│   ├── emit_context.blood
│   └── lower.blood
└── 04_families/                # 1 file per peripheral/device family
    ├── emit_gpio.blood
    ├── emit_buses.blood
    ├── emit_pwm.blood
    ├── emit_adc.blood
    ├── emit_wifi.blood
    ├── emit_drivers.blood
    └── raw_drivers.blood
```

*(Better yet: `init_dag.blood` and `cargo_dep.blood` are reusable across Rust HAL backends—if `backend.sim` also builds a Rust crate, `init_dag` can live in a small shared `esp32gorge.backend.common` or directly in `core/05_backend` if kept target-neutral.)*

---

### 3. Fixing the "Touches Too Many Places" Seams

Directory cleanup alone won't stop multi-file edits unless you close the 4 leaky seams in the code:

1. **Centralize tag routing in `resolve.blood` (kills cross-resolver whitelists):**
   Instead of `resolve_buses` and `resolve_devices` scanning whole sections and ignoring each other's tags, `resolve.blood` should iterate `# peripherals` once and `# devices` once, dispatching on `el.tag`:
   - `# peripherals`: `"i2c" | "spi" | "uart"` → `resolve_bus_element`, `"ledc"` → `resolve_ledc_element`, `"wifi"` → `resolve_wifi_element`, else `UnknownTag`.
   - `# devices`: `"led" | "button" | "gpio"` → `resolve_gpio_element`, `"pwm"` → `resolve_pwm_element`, `"adc"` → `resolve_adc_element`, else `resolve_device_element` (manifest lookup).
   Now `family_buses.blood` never mentions `"wifi"` or `"ledc"`, and `family_devices.blood` never lists `"pwm"` or `"adc"`.

2. **Make `ComponentEmission` actually self-contained (kills `emit_platform` & `emit_scaffold` edits):**
   - Replace the `"WifiController"` string sniff in `emit_platform.blood` with a `heap_init_stmts` (or `pre_console_stmts`) field on `ComponentEmission`, emitted by `emit_wifi.blood` itself.
   - Replace `CrateModules { has_drivers, has_adc }` in `emit_scaffold.blood` with a `lib_modules: Vec<str>` (or auto-derive `pub mod <stem>;` in `lower.blood` from `extra_files` under `src/*.rs` and `src/drivers/*.rs`). Then `emit_adc.blood` emits `src/adc.rs` into `extra_files` and neither `lower.blood` nor `emit_scaffold.blood` needs to know `adc` exists.

3. **Unify `SystemIR` queries & `InitDag` wiring via `ir.edges`:**
   - Move `bus_device_count(ir, bus_id)` to a single helper in `ir.blood` (instead of duplicating it in `resolve_devices.blood` and `emit_buses.blood`).
   - Use `ir.edges` directly in `lower.blood` (`for edge in ir.edges { dag.add_edge(comp_nodes[edge.to], comp_nodes[edge.from]) }`)! That deletes `find_bus_node` and `find_timer_node` from `lower.blood` completely—any future hierarchical dependency (`DMA -> I2S -> Codec`, `Timer -> PwmChannel`, `Bus -> BusDevice`) works automatically with **zero** changes to `lower.blood`.

4. **One `data/drivers.toml` + generic shared-bus helper in `emit_drivers.blood`:**
   - Merge `data/drivers_core.toml` and `data/drivers_esphal.toml` back into a single `data/drivers.toml` (deleting `data/drivers/manifest.toml`), and let `just generate` extract the pure `DriverContract` into `core` and `EspHalDriverSpec` into `backend.esphal`. One edit site, zero drift, zero cargo crates in `core`.
   - Extract one `i2c_device_bus_expr(bus_id, shared, runtime)` helper in `emit_drivers.blood` so I2C drivers stop copy-pasting the `I2cDevice` / `RefCellDevice` conditional.

---

### 4. What Adding Each Thing Looks Like Afterward

| Extension | Places Touched After Cleanup |
|---|---|
| **New Chip** (`esp32c6` / `esp32s3`) | 1 entry in `data/chips.toml` + 1 entry in `data/esphal_targets.toml` → `just generate`. Zero `.blood` edits. |
| **New I2C/SPI Sensor Crate** | 1 entry in `data/drivers.toml` → `just generate` → compiler flags missing `match` arms in `emit_drivers.blood`. |
| **New Peripheral Family** (e.g., `rmt` / `i2s`) | 1 `Component` variant in `ir.blood` + 1 `family_<x>.blood` in `resolve` (+1 line in `resolve.blood` router) + 1 `emit_<x>.blood` in `backend` (+1 arm in `lower.blood`). Zero edits to other families, `emit_platform.blood`, or `emit_scaffold.blood`. |
| **New Backend** (e.g., `backend.sim`) | Implement `service Backend` in `pkg/esp32gorge.backend.sim/` + 1 `--backend sim` arm in `pkg/esp32gorge.cli/main.blood`. Zero edits to `core` or `backend.esphal`. |

### Suggested Cleanup Order
1. **Prune dead files first:** delete `pkg/esp32gorge.core/drivers.blood`, `data/drivers/manifest.toml`, `templates/drivers.blood.j2`, `templates/rust_generated/**`, `templates/fixtures/**`, `scripts/check-templates.sh` (drop `check-templates` from `just verify`), and duplicate root docs (`ESCAPEHATCH.md`/`ESPGENERATE.md`).
2. **Merge `data/drivers_core.toml` + `data/drivers_esphal.toml`** into one `data/drivers.toml` with two `.blood.j2` projections.
3. **Eliminate the leaky seams:** central tag router in `resolve.blood`, `ir.edges` in `lower.blood`, `pre_console_stmts` + auto-discovered `extra_files` modules in `ComponentEmission`.
4. **Reorganize `pkg/esp32gorge.core` and `pkg/esp32gorge.backend.esphal`** into the stage-ordered layout above (`BLOOD_CPU=generic blood check` after each move).
