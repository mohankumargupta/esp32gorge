# Migration Plan: Backend-Agnostic `SystemIR` + `EspHalPlan` Lowering

## 1. Objective

Replace `ResolvedESP32Project` with a two-tier intermediate representation:

1. **`SystemIR`** (in `esp32gorge.core`, `caps: []`) — a pure, backend-agnostic hardware/capability/ownership graph with linear resource tracking (`consume`, `split`, `share`).
2. **`EspHalPlan`** (in `esp32gorge`) — a backend-specific lowering target containing concrete `esp-generate` options, topological `init_steps`, `Context` surface metadata, and template variables for `minijinja-cli`.

### Non-Negotiable Invariants

- **Examples stay untouched:** `examples/minimal/minimal.espf.txt`, `examples/minimal/src/app.rs`, `examples/helloworld/helloworld.espf.txt`, and `examples/helloworld/src/app.rs` must not require edits.
- **E2E tests stay green:** `just verify` (`blood check`, `blood lint`, `blood test`) passes after every phase; `just e2e` (`espemu` boot + `"Hello, world!"` UART check) passes once Stage 3/4 is wired.
- **Core stays pure & backend-neutral:** `pkg/esp32gorge/core/package.blood` keeps `caps: []`. `SystemIR` types must not reference `esp_hal`, `embassy`, `HotIram`, `esp-generate`, or `minijinja-cli`.
- **Scope discipline (M1 parity first):** Only introduce the `SystemIR` fields needed to model M1 cleanly plus the linear resource skeleton ready for M2 (`gpio`, `i2c`, `spi`, `devices`). Do not implement M2 drivers or unverified cycle/stack budgets in this refactor.
- **Repo rules:** Follow `AGENTS.md` (run Blood commands via `just` or `BLOOD_CPU=generic blood`; never modify `README.md`).

---

## 2. Target Compiler Pipeline

```text
.espf.txt
   │
   ▼  Stage 1: Parse (pkg/esp32gorge/core/espf.blood — unchanged)
RawESP32Project
   │
   ▼  Stage 2: Resolve + Verify Linearity (pkg/esp32gorge/core/resolve.blood -> ir.blood)
SystemIR  (backend-agnostic: target, execution, resources, wiring, capabilities, context surface)
   │
   ▼  Stage 3: Backend Lowering (pkg/esp32gorge/lower.blood)
EspHalPlan (esp-hal specific: crate_name, esp-generate args, runtime, console, init_steps)
   │
   ▼  Stage 4: Emit (pkg/esp32gorge/emit.blood + templates/rust_generated/**)
<source_dir>/build/  (identical Cargo/Rust output for minimal & helloworld)
```

### Handling `<esp-generate profile="..." />` Without Polluting `SystemIR`

Because existing `.espf.txt` files declare `<esp-generate profile="minimal" />` and `<esp-generate profile="embassy" />`:

- During Stage 2 (`resolve`), the profile is validated against `PROFILE_SPECS` (`profiles.blood`) and translated into **abstract capabilities** on `SystemIR` (for example: `Capability.AsyncExecutor`, `Capability.Alloc`, `Capability.Wifi`, `Capability.Logging`, `Capability.Backtrace`, `Capability.UnstableHalAccess`).
- Any explicit profile name is stored in `SystemIR.backend_hints` as an optional opaque hint (`profile_hint: Option<str>`) rather than baking `esp-generate` semantics into the core hardware model.
- A future `Sim` backend ignores `backend_hints` and uses `execution`, `capabilities`, `resources`, `devices`, and `app_surface`.
- The `EspHal` lowering pass (`lower.blood`) reads `capabilities` (and `backend_hints.profile_hint` when present) to reconstruct the exact `-o` options for `esp-generate 2.1.0`.

---

## 3. Proposed Data Model

### 3.1 `pkg/esp32gorge/core/ir.blood` (Backend-Agnostic)

Keep the initial types compact and algebraic:

- `ExecutionModel`: `Blocking | Async`
- `ConsoleTransport`: `Uart | UsbSerial`
- `Capability`:
  - `AsyncExecutor`
  - `Alloc`
  - `Wifi`
  - `Ble`
  - `Logging`
  - `Defmt`
  - `Backtrace`
  - `UnstableHal`
- `ResourceId` (`u64` index or named ID) & `ResourceKind`:
  - `Pin(u8)`
  - `Peripheral(str)` (empty in M1; ready for `I2C0`, `SPI2`, `UART1`)
  - `DmaChannel(u8)`
- `OwnershipMode`:
  - `Exclusive` (`consume`)
  - `Shared` (`share`)
- `ResourceUse`: maps `resource_id` -> `owner_id` + `OwnershipMode` (validated by `validate_ir`: no double-`Exclusive` use of any resource; `Shared` only allowed on shareable buses, never raw pins).
- `AppSurface`: describes what `src/app.rs` expects on `Context`:
  - `delay_async: bool` (`true` when `execution == Async`)
  - `handles: Vec<AppHandle>` (empty in M1; `led`, `sensor`, etc. in M2)
- `BackendHints`:
  - `esp_generate_profile: Option<str>`
  - `esp_generate_options: Vec<str>` (or resolved from `capabilities` in Stage 3; keeping validated `profile` in `BackendHints` guarantees zero drift for M1 profiles)
- `SystemIR`:
  - `name: str`
  - `title: Vec<str>`
  - `chip: ChipSpec`
  - `execution: ExecutionModel`
  - `console: ConsoleTransport`
  - `capabilities: Vec<Capability>`
  - `resources: Vec<ResourceDecl>`
  - `uses: Vec<ResourceUse>`
  - `app_surface: AppSurface`
  - `backend_hints: BackendHints`

### 3.2 `pkg/esp32gorge/lower.blood` (Backend-Specific `EspHalPlan`)

- `InitStep` (topologically ordered):
  - `HalInit { cpu_clock_max: bool }`
  - `ConsoleInit { transport: str }` (`"uart"` | `"usb-serial-jtag"`)
  - `RtosStart { timer: str }` (emitted only when `execution == Async`)
  - `ConstructContext`
- `EspHalPlan`:
  - `package_name: str`
  - `crate_name: str`
  - `chip_name: str`
  - `runtime: str` (`"blocking"` | `"embassy"`)
  - `console_output: str` (`"uart"` | `"usb-serial-jtag"`)
  - `esp_generate_options: Vec<str>`
  - `init_steps: Vec<InitStep>`

---

## 4. Phased Implementation Steps

### Phase 0 — Lock Baseline & Golden Outputs

Before editing any `.blood` or `.j2` files:

1. Run `just verify` and `just e2e` to confirm a green starting baseline.
2. Save the generated Rust files from `examples/minimal/build/src/` and `examples/helloworld/build/src/` into a temporary directory (`/tmp/baseline_minimal`, `/tmp/baseline_helloworld`) for diffing after Phase 4.

**Exit gate:** `just verify` and `just e2e` both pass.

---

### Phase 1 — Add `SystemIR` & Linearity Validator Skeleton

**Files created:**
- `pkg/esp32gorge/core/ir.blood`
- `pkg/esp32gorge/core/ir_tests.blood`

**Tasks:**
1. Check `blood guide` / `blood guide std` as needed for Blood struct/enum/match rules.
2. Define `SystemIR`, `ExecutionModel`, `ConsoleTransport`, `Capability`, `ResourceDecl`, `ResourceUse`, `OwnershipMode`, `AppSurface`, `BackendHints`, and `IrError`.
3. Implement `validate_ir(ir: SystemIR) -> () fails { IrError }`:
   - Enforce `execution == ExecutionModel.Async` requires `Capability.AsyncExecutor`.
   - Enforce linearity: any `ResourceId` referenced by `ResourceUse` must exist, cannot be consumed twice exclusively, and cannot be both exclusive and shared.
4. Write unit tests in `ir_tests.blood` covering:
   - Valid minimal blocking IR and valid async embassy IR.
   - Rejection of `Async` without `AsyncExecutor`.
   - Rejection of duplicate `Exclusive` resource ownership (proving the M2 linearity checker works before M2 syntax exists).

**Do not modify `resolve.blood`, `emit.blood`, or `main.blood` yet.**

**Exit gate:** `just verify` passes.

---

### Phase 2 — Migrate `resolve.blood` from `ResolvedESP32Project` to `SystemIR`

**Files modified:**
- `pkg/esp32gorge/core/resolve.blood`
- `pkg/esp32gorge/core/resolve_tests.blood`

**Tasks:**
1. Map ESPF inputs into `SystemIR`:
   - `runtime="blocking"` -> `ExecutionModel.Blocking`, `app_surface.delay_async = false`
   - `runtime="embassy"` -> `ExecutionModel.Async`, `app_surface.delay_async = true`
   - `<console output="..." />` -> `ConsoleTransport.Uart` or `ConsoleTransport.UsbSerial` (default `UsbSerial`)
   - `<esp-generate profile="..." />` -> map option strings into `Vec<Capability>` + store validated hint in `BackendHints`.
2. Call `validate_ir(...)` at the end of `resolve(raw)` (mapping `IrError` into `ResolveError` cleanly so diagnostics stay consistent).
3. Update `resolve_tests.blood` to assert `SystemIR` fields instead of `ResolvedESP32Project`, keeping all existing negative tests (`UnknownChip`, `UnknownRuntime`, `MissingAttribute`, `UnsupportedContent`, `DuplicateElement`, etc.).
4. Remove `ResolvedESP32Project` (and old `RuntimeKind`/`ConsoleOutput` if superseded by `ExecutionModel`/`ConsoleTransport`).

*(Note: During Phase 2, `pkg/esp32gorge/emit.blood` will temporarily fail `blood check` until Phase 3/4 updates it—or keep a tiny compatibility shim for 1 commit if preferred, then delete it in Phase 4.)*

**Exit gate (after Phase 3+4 or with temp shim):** `just verify` passes.

---

### Phase 3 — Add `EspHalPlan` Lowering Pass

**Files created:**
- `pkg/esp32gorge/lower.blood`
- `pkg/esp32gorge/lower_tests.blood`

**Tasks:**
1. Implement `lower_esp_hal(ir: esp32gorge.core.SystemIR) -> EspHalPlan`:
   - `crate_name`: `ir.name.replace("-", "_")`
   - `runtime`: `"blocking"` vs `"embassy"`
   - `console_output`: `"uart"` vs `"usb-serial-jtag"`
   - `esp_generate_options`: derive deterministically from `ir.capabilities` (preserving canonical ordering `["unstable-hal", "log", "esp-backtrace", ...]` or using validated `backend_hints.esp_generate_profile` via `profile_options`). Verify both `minimal` and `embassy` produce the exact option lists expected by `esp-generate 2.1.0`.
   - `init_steps`:
     - Always emit `HalInit { cpu_clock_max: true }`, `ConsoleInit { transport: console_output }`.
     - If `Async`: emit `RtosStart { timer: "TIMG0" }`.
     - Always emit `ConstructContext`.
2. Write unit tests in `lower_tests.blood` for:
   - `minimal` (`blocking`, `usb-serial-jtag`, `["unstable-hal", "log", "esp-backtrace"]`, 3 init steps)
   - `helloworld` (`embassy`, `uart`, `["unstable-hal", "log", "esp-backtrace", "embassy"]`, 4 init steps including `RtosStart`)
   - Hyphenated package name (`"my-project"` -> `"my_project"`).

**Exit gate:** `just verify` passes.

---

### Phase 4 — Rewire `emit.blood` and `main.blood` to `EspHalPlan`

**Files modified:**
- `pkg/esp32gorge/emit.blood`
- `pkg/esp32gorge/emit_tests.blood`
- `pkg/esp32gorge/main.blood`

**Tasks:**
1. Update `main.blood`:
   ```text
   parse(source) -> RawESP32Project
   resolve(raw)  -> SystemIR
   lower_esp_hal(ir) -> EspHalPlan
   emit(plan, source_path) -> EmitOutput
   ```
2. Update `emit.blood` (`esp_generate_args` and `emit`) to accept `EspHalPlan` instead of `ResolvedESP32Project`.
3. Update `emit_tests.blood` to construct a sample `EspHalPlan` (or run `lower_esp_hal` on a sample `SystemIR`).
4. Run `just verify` and `just e2e`.
5. Diff `examples/minimal/build/src/` and `examples/helloworld/build/src/` against `/tmp/baseline_minimal` and `/tmp/baseline_helloworld` to verify **zero unintended codegen diff**.

**Exit gate:** `just verify` and `just e2e` pass, and generated `src/` files match baseline.

---

### Phase 5 — Prepare Templates for Richer `EspHalPlan` Data (Optional, Recommended Before M2)

Once Phase 4 is green, `emit.blood` still passes flat `-D key=val` flags to `minijinja-cli`. Before adding M2 peripherals (`<gpio>`, `<i2c>`, `<led>`), switch template rendering to consume structured `EspHalPlan` data:

1. Serialize `EspHalPlan` (including `init_steps`) to a temporary JSON context file inside `stage_root` (e.g., `.esp32gorge-stage/plan.json`) and invoke `minijinja-cli` with it (instead of growing `-D` CLI arguments).
2. Update `templates/rust_generated/src/platform.rs.j2` to iterate/match on `init_steps` (producing the exact same Rust code for `minimal` and `helloworld`).
3. Re-run `just verify` and `just e2e`, and diff `build/src/` again to confirm identical Rust output.

**Exit gate:** `just verify` and `just e2e` pass with zero diff in emitted firmware behavior.

---

## 5. Verification Checklist

Run these after completing Phase 4 (and again after Phase 5):

```sh
just generate
just verify
just e2e
```

Expected `e2e` results:
- `e2e/test_examples.py::test_example_boots[helloworld]` — PASS
- `e2e/test_examples.py::test_example_boots[minimal]` — PASS
- `e2e/examples/minimal/test_minimal.py::test_minimal_firmware_boots_on_esp32c3` — PASS
- `e2e/examples/helloworld/test_helloworld.py::test_helloworld_prints_over_uart` — PASS (observes `"Hello, world!"`)

Check `git status` to ensure `examples/`, `e2e/`, `data/`, and `README.md` are untouched.
