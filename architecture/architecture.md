Here is a cohesive, end-to-end architecture built around **the Zen of ESP32Gorge** (explicit over implicit, pure core, single source of truth, zero surprise behavior) and **Blood’s strongest primitives** (`@derive(Copy)` arenas, `linear` + `move` ownership tokens, `view str`, exhaustive `enum`s, and `service`/`layer`).

It combines the sharpest lessons from **Zephyr** (declarative SoC/binding catalogs + fail-loud matching), **Bevy** (flat arenas + 1-module-per-feature + explicit DAG order), **Nix/Terraform** (pure `plan -> Vec<Artifact>` separate from atomic `apply`), and **Eurorack/LiteX** (a tiny, rigid boundary interface between diverse modules).

---

### 1. The 5-Pass Pipeline (Pure Core + Dumb Host Realizer)

```text
  project.espf.txt (+ optional substitutions.env)
         │
         ▼  Pass 1: Parse           [esp32gorge.core, caps: []]
  RawProject + SpanArena            (lossless CST + SpanId(u32) on every token)
         │
         ▼  Pass 2: Resolve & Claim [esp32gorge.core, caps: []]
  SystemIR                          (linear-token verified Board + Component arena + Diagnostics)
         │
         ▼  Pass 3: Schedule        [esp32gorge.backend, caps: []]
  InitDag                           (topologically sorted build steps + dependency graph)
         │
         ▼  Pass 4: Lower           [esp32gorge.backend, caps: []]
  Vec<Artifact>                     (complete Cargo.toml, config, main, platform, context, drivers)
         │
         ▼  Pass 5: Realize         [esp32gorge.cli, host IO]
  <project>/build/                  (content-hashed sync + prune stale files; no esp-generate/minijinja)
```

**Why this fixes the current fragility immediately:**
* **Zero runtime `esp-generate` or `Cargo.toml` string patching:** `minijinja-cli` and the templates under `codegen/` are *maintainer-only* tools run offline (via `just generate`) to project `data/*.toml` into Blood catalog tables. User builds run 100% inside the single native Blood binary in milliseconds.
* **Zero `minijinja-cli` subprocesses or CLI JSON escaping at build time:** Pure Blood functions build typed `Artifact` strings directly using Blood’s inline 24-byte `str` + `view str`.

---

### 2. Package & Dependency Inversion (`workspace.blood`)

Strict separation between silicon truth and target toolchains:

```text
pkg/
  esp32gorge.core/          (caps: [] — zero Rust/Cargo/esp-hal concepts)
  esp32gorge.backend.esphal/ (caps: [] — lowers SystemIR -> Vec<Artifact> for esp-hal)
  esp32gorge.cli/           (caps: [Fs, Env, Process, Stdio] — arg parse, env load, atomic sync)
```

**One `data/drivers.toml`, projected into two Blood catalogs by `just generate`:**
* Core projection -> `DriverContract` in `core`: `bus: BusKind`, valid `addresses`, `blocking: bool`, `async: bool`, `requires_cs: bool`, `kind: DriverKind` (an `enum`). **Zero crate names or versions.**
* Backend projection -> `EspHalDriverSpec` in `backend.esphal`: maps `DriverKind` -> `crate_name`, `version`, `async_feature`.

---

### 3. Stage 2 Core Design: Linear Silicon Tokens + Diagnostic Sink

Instead of building `SystemIR` first and running O(N²) post-hoc checks in `validate_ir` (which also lose `SourcePos`), **make invalid hardware graphs unrepresentable at construction time**:

#### A. Linear Silicon Allocator (`board.blood`)
* `pub linear struct PinToken { priv pin: u8 }` (cannot be copied, cloned, or dropped unused; must be `move`d into a peripheral/device; `linear` also seals construction to the home package)
* `pub linear struct BlockToken { priv block: PeripheralId }` (can be `move`d exclusively, `.split(...)` into sub-tokens like `LedcTimerToken` / `LedcChannelToken`, or `.into_shared()` returning copyable `BusRef` handles)
* `pub linear struct DmaToken { priv channel: u8 }`
* Note: `@sealed` seals a `struct`, `trait`, or non-extern `service` to its home package (no foreign construction, `..` update, destructuring, trait impl, or layer). It does not stop `.clone()`, so the silicon tokens use `linear`, not `@sealed`. Keep token fields `priv`.
* `ChipBoard` loads the target chip’s generated capability table (from `esp-metadata`: valid pins, input-only mask, flash/PSRAM reserved pins, strapping warnings, ADC1/2 channel map, peripheral counts).
* Calling `board.claim_pin(pin, PinCap.Output, span)` checks chip bounds, flash-reserved pins, capability match, and uniqueness in **O(1)**—returning a `PinToken` or recording an exact `line:column` error.

#### B. Multi-Error `Ledger` Service (`service` + `layer`)
* Instead of threading 5 `mut Vec<...>` arguments through every helper and aborting on the first error:
  ```blood
  service Ledger {
      fn emit_error(at: SpanId, kind: ResolveErrorKind, msg: str)
      fn emit_warning(at: SpanId, msg: str)
  }
  ```
* Every resolver function (`resolve_gpio`, `resolve_buses`, `resolve_pwm`, `resolve_adc`, `resolve_devices`) simply declares `needs { Ledger }` and continues validating the rest of the `.espf.txt` so users see **all** wiring errors in one run with exact `SpanId` locations.
* `layer LedgerCollect` writes into a `std.sync.Shared<std.sync.Mutex<Vec<Diagnostic>>>` store that the caller creates and passes to the layer. A caller runs resolvers inside `provide { LedgerCollect(store) }` and reads diagnostics through the `LedgerRead` control service before the block ends. A `layer` rejects `mut` captures and its own state is read-only inside ops, so the store uses a mutex.

#### C. Unified `SystemIR` (No Split `AppSurface`)
* `SystemIR` holds:
  * `policy: SystemPolicy` (`runtime: Blocking | Async`, `console`, `logger`, `panic`, `alloc`, `hal_unstable`)
  * `components: Vec<Component>` — a closed algebraic `enum` (`Gpio`, `I2cBus`, `SpiBus`, `UartBus`, `PwmTimer`, `PwmChannel`, `AdcChannel`, `BusDevice`, `Wifi`, …) indexed by `@derive(Copy) NodeId { pub id: u32 }` (Blood has no tuple structs)
  * `edges: Vec<DepEdge>` (`from: NodeId, to: NodeId` — e.g. `BusDevice -> I2cBus`, `PwmChannel -> PwmTimer`, `Wifi -> Async + Alloc`)
  * `exports: Vec<ContextExport>` — **one unified list** of everything exposed as a public `Context` field `ctx.<id>` (LEDs, buttons, raw pins, I2C/SPI/UART devices, PWM channels, ADC readers)

---

### 4. Stage 3 & 4 Backend Design: Tiny Rigid Contract + Topological `InitDag`

#### A. The "Eurorack Contract" (`ComponentEmission`)
Every peripheral or device module (`emit_i2c.blood`, `emit_pwm.blood`, `emit_adc.blood`, `emit_driver.blood`) implements a pure function returning one small, fixed struct—never touching a global mega-template:

```blood
pub struct ContextField {
    pub name: str,
    pub rust_type: str,
    pub imports: Vec<str>,          // imports required only by this context field
    pub doc: str,                   // ESPF declaration shown in rustdoc/IDE hover
}

pub struct ComponentEmission {
    pub id: str,
    pub deps: Vec<CargoDep>,        // deduplicated & version-conflict checked!
    pub imports: Vec<str>,
    pub static_decls: Vec<str>,     // e.g. StaticCell for shared buses
    pub pre_console_stmts: Vec<str>, // e.g. heap init emitted before console bring-up
    pub init_stmts: Vec<str>,       // uses __gorge_<id> internal names (zero shadowing!)
    pub context_field: Option<ContextField>,
    pub extra_files: Vec<Artifact>, // e.g. src/adc.rs or src/drivers/tmp123.rs emitted only if used
}
```

#### B. Compiler-Enforced Exhaustiveness (Zero Silent Fallbacks)
* The component dispatch in `lower.blood` and `emit_bus_device(kind: DriverKind, ...)` use exhaustive `match` on Blood `enum`s.
* If you add a new peripheral or driver to TOML without adding its emitter arm, **`blood check` fails immediately**. Silent `tmp1x2` fallbacks become impossible.

#### C. Unifying Blocking & Async Without Duplication
* `platform.rs` is emitted **once** from a single `emit_platform(dag, mode)` builder:
  * Topological Kahn’s sort orders `InitDag`: `HalInit -> RtosStart (if Async) -> Dma -> Buses/Timers -> SharedCells -> Devices/Channels -> Context::new`.
  * Each peripheral emitter takes `mode: ExecutionModel` and branches *only* on the 1–2 lines that differ (`.into_async()` + `Mutex` vs `RefCell`, `.await` vs blocking).
  * Raw driver files (`src/drivers/tmp123.rs`, `src/drivers/mhz19b.rs`) are parameterized cleanly via a shared core helper + thin async/blocking wrapper trait, emitted into `src/drivers/` only when referenced.

#### D. Zero Variable Shadowing & Zero Sentinel Values
* All compiler-generated locals inside `platform::run()` use reserved prefixes (`__hal_periph`, `__hal_timg0`, `__bus_i2c0`, `__dev_temp_a`). User `id`s only become public `Context` field names (`ctx.temp_a`).
* `Option<u8>` / `Option<u64>` stay `Option` all the way to Rust emission (`Some(...)` vs `None`), eliminating the `cs = 0` vs `gpio0` sentinel bug.

#### E. Multi-Backend via `service Backend` + `layer`
```blood
service Backend {
    fn lower(ir: view SystemIR) -> Vec<Artifact> fails { LowerError }
}
```
* `esp32gorge.cli` currently provides `EspHalBackend.Layer` for `--backend esp-hal`; a future backend adds its own package implementing the same service and is selected in `cli` with **zero `dyn` dispatch** and zero changes to `core`.

---

### 5. Host Realization & IDE-Friendly Workspace (`Pass 5`)

* **Atomic, Clean `build/` Sync:** `Pass 5` writes new/changed `Artifact`s and deletes any stale files in `build/` that aren't in `Vec<Artifact>`, keeping incremental `cargo build` caches (`target/`) intact while guaranteeing zero orphaned source files.
* **First-Class `rust-analyzer` DX:** Keep `Cargo.toml` / workspace wiring clean so `examples/<name>/` (or user projects) can point `rust-analyzer` at the generated `Context` crate without manual copy-paste confusion.

---

### 6. Verification Pyramid (Fast Feedback + Zero Drift)

1. **`just verify` (fast, pure Blood plus offline codegen check):**
   * **Freshness check:** verifies `data/*.toml` and generated `*.blood` tables match.
   * **Static checks:** `blood check` and `blood lint`.
   * **Pure unit tests:** parser, linear `Board` allocator (flash pins, strapping, peripheral counts, DMA exhaustion), multi-error diagnostics with exact `line:column`.
   * **In-memory `Vec<Artifact>` golden snapshot tests:** diffs rendered `Cargo.toml`, `platform.rs`, and `context.rs` strings directly in Blood for blocking, async, shared SPI/I2C, PWM, ADC, WS2812, Wi-Fi, and drivers—catching codegen bugs instantly without invoking `cargo` or `espemu`.
2. **`just e2e` (Hardware-in-the-loop WASM co-simulation):**
   * `test_examples.py` verifies bootloader/startup across all examples once.
   * Per-example tests in `e2e/examples/*` only assert actual peripheral/driver behavior against `espemu` + WASM parts.

---

### The Organic Growth Rule (The Payoff)

Under this architecture, adding anything new follows one predictable, minimal path:
* **New Chip:** Add an entry to `data/chips.toml` and `data/esphal_targets.toml` -> `just generate`. Zero `.blood` logic changes.
* **New I2C/SPI Sensor Crate:** Add 1 entry to `data/drivers.toml` -> `just generate` -> add 1 `match` arm in `emit_drivers.blood` (compiler-enforced) -> add 1 snapshot assertion.
* **New Peripheral Family (e.g., `LEDC/PWM` or `ADC`):** Add 1 `Component` variant in `ir.blood` -> 1 `family_<x>.blood` resolver claiming linear tokens -> 1 router line in `resolve.blood` -> 1 `emit_<x>.blood` returning `ComponentEmission` -> 1 dispatch arm in `lower.blood`. **No existing family resolver, emitter, global scaffold, or template is touched.**
