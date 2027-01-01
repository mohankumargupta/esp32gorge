# Planning: a new architecture for esp32gorge

Status: draft for discussion. No code changes yet.

This document records my review of `feedback/newarchitecture.md`, the parts I
would keep, the parts I would drop, examples of extension-friendly architectures
from other projects, and a concrete target shape for esp32gorge.

The goal is simple: make it a delight to add a peripheral, add a driver, and add
a backend. Use Blood's real features to get that, and avoid magic.

---

## 1. What I like in the feedback

### Arch 4: one module per peripheral family, direct Rust emission

This is the biggest win.

Today one driver lives in four places:

- `data/drivers/manifest.toml` (metadata)
- `pkg/esp32gorge/lower.blood` (shared-bus crates, plan fields)
- `templates/rust_generated/src/context.rs.j2` (types, raw drivers)
- `templates/rust_generated/src/platform.rs.j2` (constructors, wrappers)

The templates dispatch on strings (`d.driver == "sht31"`, `bus.kind == "i2c"`).
Jinja cannot prove that all cases are covered. A missing case can fall into a
silent default, or into a late runtime failure. We already had both problems.

If the manifest generates a Blood `enum Driver`, then `match` is exhaustive.
Adding a driver makes `blood check` point to every missing site. That is real
Blood leverage: the compiler enforces completeness.

Blood has no `dyn`. This is not a limitation here. An enum plus `match` is the
right shape for a closed set of drivers and peripherals.

### Arch 5: pure lowering to `Vec<Artifact>`, thin host sync

Each backend should be a pure function:

```blood
pub fn lower_esp_hal(ir: esp32gorge.core.SystemIR) -> Vec<Artifact>
```

with `caps: []`. An `Artifact` is one output file:

```blood
pub struct Artifact {
    pub path: str,
    pub content: str,
}
```

Then `emit` only writes files and serves as the only host IO code. A new backend
(host simulator, another HAL) becomes one new file. No change to `core`, and no
change to other backends.

This also removes four `minijinja-cli` processes and all JSON string building per
build. Golden tests become plain `blood test` string comparisons.

### Small Blood features that pay off now

- `@derive(Copy)` ids and handle structs.
- `view str` for zero-copy attribute lookups.
- `const` tables generated from TOML for chip and driver catalogs.
- 24-byte inline `str` for building source text.

Use these where they fit. Do not make them a rewrite goal on their own.

---

## 2. What I would drop or defer

### Arch 3: linear tokens for Stage 2

Blood has `linear`, `move`, and `@sealed` (added in 0.0.29). `@sealed` seals a `struct`, `trait`, or non-extern `service` to its home package: other packages cannot construct, update, or destructure it, impl a sealed trait, or provide a layer for a sealed service. A `pub linear struct` / `pub linear enum` type is consumed once, and its construction is always sealed to the home package.

More important: linear types prove things about Blood code. They cannot prove
things about user input. Whether a pin is claimed twice depends on the
`.espf.txt` file. So you still need a runtime check with a `SourcePos` and an
error kind.

Keep one claim path plus a small validation pass. Do not add tokens.

### Arch 2: `service`/`layer` for compiler passes

Services exist in Blood, but they model effects and capability authority. Roots
wire them with `provide`, and layers hold state. Our passes are pure functions
over data. Typed structs plus `mut` parameters are simpler.

Services might fit a future backend seam. I would not build them first.
`VISION.md` also says: avoid new layers without a demonstrated need.

### Arch 1: full flat arenas with `u32` handles

Projects are small. O(N^2) scanning is not the cost today. Take only the useful
part: put `at: SourcePos` on every IR node (`BusDecl`, `DeviceDecl`, `AppHandle`,
driver parameters). Today some errors from `validate_ir` fall back to the
`<esp-generate>` position. That is a real defect, not speed.

---

## 3. What makes an architecture delightful to extend

From the examples below, the same rules repeat. Use this as a checklist.

1. **Separate description from behavior.**
   Data says what exists (metadata, capabilities, schemas). Code says how it
   works. A new entry is mostly a data row plus one small code arm.

2. **Make dispatch total.**
   The compiler must report a missing case. No silent fallbacks, no string
   dispatch that fails at runtime.

3. **One extension = one place.**
   A driver or a backend should be added in one folder or one file. Registration
   is one line, not several scattered edits.

4. **A small, stable interface between core and extension.**
   The core knows a tiny contract. The extension knows the core types. Neither
   knows the other's internals.

5. **Explicit ordering, declared by the extension.**
   Where order matters (init steps, hooks), the extension states it. The core
   does not guess.

6. **Pure plan first, side effects last.**
   Plan and apply are separate steps. A plan is data and can be tested without
   IO.

7. **Loud errors with location and fix hint.**
   Unknown extension, bad configuration, and missing capability fail early. They
   never turn into a wrong default.

8. **Escape hatches are explicit and quarantined.**
   A raw pin or a raw template is allowed, but it is named as such and still
   checked for conflicts.

9. **Do not over-generalize.**
   A generic mega-model that fits every hardware case becomes hard to read and
   hard to type-check. Keep domain types.

---

## 4. Examples from software

### 4.1 Build systems: Nix and Bazel

**Nix** separates pure evaluation from realization. Evaluation produces a
derivation (data). Realization writes the store output. The evaluator has no IO.

**Bazel** separates the analysis phase from the execution phase. Analysis
produces an action graph. Execution runs the actions. Starlark rules declare
inputs and outputs; the build system schedules them.

**What to take:** the pure plan and the IO sink are separate. Our
`SystemIR -> Vec<Artifact>` and `emit` are exactly this shape. Artifacts are
deterministic data, so golden tests need no filesystem.

**What not to take:** Bazel's full action graph is heavy for our size. A simple
ordered list of artifacts is enough.

### 4.2 Infrastructure: Terraform plan and apply

Terraform has a provider protocol with a schema. Providers register resource
types and implement create/read/update/delete. `terraform plan` is a pure
comparison and `terraform apply` executes it.

**What to take:** a plan you can inspect before you apply it. This supports the
idea that lowering produces a readable artifact list. Also, an unknown provider
in the configuration is a hard error at plan time, not silently ignored.

**What not to take:** the RPC plugin boundary. We are in one process and one
language. Blood functions are enough.

### 4.3 Editor and web tooling: VS Code, Vite

**VS Code** has `contributes` in one manifest. An extension declares commands,
languages, and settings as data, then implements them. One folder defines one
extension.

**Vite/Rollup** define a small set of named plugin hooks (`resolveId`, `load`,
`transform`, `generateBundle`) with explicit order (`enforce: 'pre' | 'post'`).
A plugin is one object with a few methods.

**What to take:** small, named hooks. One extension, one place. Explicit order.
This maps well to our emitter: each family emits named pieces (types, init,
deps), and the emitter joins them in a fixed order.

**What not to take:** Vite's loose, untyped hook object. Our dispatch should be
exhaustive enums, not optional string hooks.

### 4.4 Embedded tooling: the closest analogies

**Zephyr devicetree bindings** describe hardware as data (YAML). The
devicetree declares which hardware exists; drivers bind with `DT_DRV_COMPAT`.
The build knows the pin and peripheral layout from the data.

**Linux devicetree** uses a `compatible` string to bind a node to a driver. If
no driver matches, the device stays unbound; it does not run with a wrong
default.

**PlatformIO `boards/` JSON** describes boards and frameworks as data.

**LiteX** builds SoCs from cores. A core declares its interfaces (streams,
Wishbone) and registers control/status registers. The generator joins cores by
matching interfaces.

**ESPHome** defines components with a schema (validation of config) and a code
generator. It is the closest product analogy to esp32gorge.

**What to take:** declarative device and board data, a small driver contract,
and a no-match is a clear error. A raw escape hatch (raw SPI/UART/GPIO) stays
explicit.

**What not to take:** ESPHome's Python code generator with string templates.
We can do better with typed Blood emission, which is checked by the Blood
compiler.

### 4.5 Compilers: GCC machine descriptions, LLVM targets

**GCC** keeps instruction patterns and constraints in machine description files.
A backend describes the target instead of copying the compiler.

**LLVM** registers targets and passes in explicit registries and table-driven
records. The IR stays target-independent.

**What to take:** the IR stays backend-agnostic; each backend owns all target
specifics. That matches `VISION.md` invariant 2.

**What not to take:** dozens of small passes and a registry of names. We do not
have the scale to need that.

### 4.6 Databases: PostgreSQL and SQLite extensions

SQLite virtual tables and PostgreSQL extensions register a small interface
(tables, operators, functions) and leave the engine unchanged.

**What to take:** a tiny stable interface lets many extensions live outside the
core.

### 4.7 Data pipelines: dbt adapters

dbt keeps one model language and puts database differences behind an adapter.
A new database is one adapter package.

**What to take:** the same separation for backends: one model (`SystemIR`), many
adapters (lowering backends).

---

## 5. Examples outside software

### Shipping containers

The container is a standard box with standard corners. Trucks, ships, cranes,
and trains all fit it. Nobody changes the cargo; everyone changes the carrier.

**Lesson:** a small stable interface lets an ecosystem grow without changing the
core. `SystemIR` is our container.

### The 19-inch rack and Eurorack synthesizers

Rack rails, power connectors, and CV/gate voltages are fixed. A new module can
join the system without permission from the other modules.

**Lesson:** a small shared interface plus independent modules gives fast growth.
The bus abstraction (I2C/SPI/UART) and the `embedded-hal` traits play this role.

### USB and USB-C

A standard connector and a device class description let any device talk to any
host. The host asks the device what it is.

**Lesson:** declare capabilities, do not guess them. Our capability model and
the explicit `<esp-generate>` profile work the same way.

### Standard parts libraries in engineering

Civil and mechanical engineers use standard sections, bolts, and bearings.
Designs specify standard parts with checked properties. A new supplier for the
same bolt needs no design change.

**Lesson:** catalogs as data with stable keys. Our chip catalog and driver
manifest are this idea.

### Cooking: a recipe versus a menu

A menu lists dishes; a recipe describes steps. Adding a dish to the menu does
not change the kitchen.

**Lesson:** description (ESPF, manifest) stays separate from execution (emitter,
build). This keeps both easy to change.

---

## 6. Target shape for esp32gorge

```text
pkg/esp32gorge/
  core/                 pure, caps: []
    parse.blood           RawESP32Project
    resolve.blood         SystemIR
    ir.blood              IR types, validation
    drivers.blood         generated Driver enum + metadata from manifest
    chips.blood           generated chip catalog
    peripherals/
      bus.blood           parse and plan for i2c/spi/uart
      gpio.blood          led/button/raw gpio
      pwm.blood           (future)
      ...
  backends/
    esp_hal/
      lower.blood         SystemIR -> Vec<Artifact>
      rust/               static .rs files (raw drivers) copied when used
      emit_*.blood        per-family Rust fragments
    sim/                  (future) SystemIR -> Vec<Artifact>
  emit.blood            host IO only: write Artifacts to build/
```

### 6.1 The driver descriptor

Data stays in TOML. It holds facts that do not need code: crate name, version,
bus kind, valid addresses, runtime support, async feature.

```toml
[drivers.tmp102]
crate = "tmp1x2"
version = "1.1.0"
bus = "i2c"
addresses = [72, 73, 74, 75]
blocking = true
async = true
async_feature = "async"
```

`just generate` turns this into a Blood enum and metadata table.
The enum replaces stringly `driver: str` fields in plans.

### 6.2 Exhaustive emitter

Sketch:

```blood
pub enum Driver {
    Tmp102,
    Sht31,
    Ads1115,
    Bq27220,
    Tmp123,
    Mhz19b,
}

pub fn driver_supports_async(driver: Driver) -> bool {
    match driver {
        Driver.Tmp102 => true,
        Driver.Sht31 => false,
        Driver.Ads1115 => true,
        Driver.Bq27220 => true,
        Driver.Tmp123 => true,
        Driver.Mhz19b => true,
    }
}
```

Add a driver, and `blood check` names every `match` that is now incomplete.
The compiler does the coordination work for us.

The manifest check from `scripts/check-templates.sh` stays useful: it proves the
generated Blood matches the TOML. But the templates and minijinja can go.

### 6.3 Per-driver Rust pieces

Rust that is unique to one driver (for example the raw `Tmp123` or `Mhz19b`
driver code) is large and fixed. Do not hide it inside Blood string literals.

Options, in order of preference:

1. Keep it as a `.rs` file under `backends/esp_hal/rust/` and copy it into the
   output only when that driver is used.
2. For short, pattern-based wiring (constructor call, Cargo dependency,
   `Context` field and accessor), emit from Blood with plain string building.

Either way, no Jinja and no JSON encoding.

### 6.4 Bus kinds and peripheral kinds are enums

The same rule applies to buses: `BusKind { I2c, Spi, Uart }`, not
`bus.kind == "spi"`. Validation in resolve and lowering both `match` on the
enum. A new bus (for example PWM or I2S) adds an enum variant and the compiler
finds every site.

### 6.5 Backend seam

```blood
pub struct Artifact {
    pub path: str,
    pub content: str,
}

pub struct Plan {
    pub artifacts: Vec<Artifact>,
    pub warnings: Vec<str>,
}
```

`lower_esp_hal(ir: SystemIR) -> Plan` is pure. `lower_sim(ir: SystemIR) -> Plan`
is pure. `main` picks the backend (a CLI flag), then calls one host function
`write_plan(out_dir, plan)`.

Rules:

- `core` never imports backend types. `SystemIR` stays as it is.
- `backend_hints` stays quarantined and is only read by the esp-hal backend.
- Golden tests compare artifacts as strings in `blood test`, with no temp dirs.

### 6.6 Init order from a plan, not templates

Today `InitStep` exists in `lower.blood`, but the templates hardcode the real
order. When Blood generates the code, `InitStep` becomes the one source of
truth. A simple ordered list is enough now. Add dependency fields when DMA or
radio needs them (for example `after: Vec<InitStepId>`).

---

## 7. Adding a new driver, after the change

Example: add a new I2C sensor `sht4x`.

1. Add one block to `data/drivers/manifest.toml`.
2. Run `just generate`. Now `Driver.Sht4x` exists.
3. Run `just verify`. `blood check` lists each missing match arm:
   - accept the new driver in resolve (attributes it accepts)
   - emit the `Context` type and accessor
   - emit the constructor and any init step
   - add the Cargo dependency if the manifest does not cover it
4. If the driver needs custom Rust, copy it into `backends/esp_hal/rust/` and
   list it in the artifact plan.
5. Add one example or test fixture. `just verify` checks the generated output.

No template edits. No silent default. Missing code cannot compile.

## 8. Adding a new backend, after the change

Example: host simulator.

1. Add `backends/sim/lower.blood` with `lower(ir: SystemIR) -> Plan`.
2. Implement the same artifacts needed by the app (`Context`, `platform`,
   simulated bus objects).
3. Add one CLI branch to select the backend.
4. Write golden tests over `Vec<Artifact>`. They run in milliseconds.

`core`, parse, resolve, validation, and the esp-hal backend do not change.

---

## 9. Migration order

Each step must keep current output identical or improve it with proof.

### Step 1: source positions on IR nodes

Add `at: SourcePos` to `BusDecl`, `DeviceDecl`, `AppHandle`, and driver params.
Remove the fallback to the esp-generate position in `resolve`. Check with
`just verify`.

### Step 2: replace enum-free string plumbing

Introduce `Driver` and `BusKind` enums (generated) and match on them in
validate and lower. Delete string comparisons. Check with `just verify`.

### Step 3: Blood emitter returning artifacts

Move `context.rs.j2`, `platform.rs.j2`, and `main.*.rs` generation into Blood
functions that return `Vec<Artifact>`. Keep output byte-identical and prove it
with golden tests. Make `emit.blood` a small file writer.

### Step 4: one place per driver

Move raw driver Rust to static files. Move constructor and type snippets into
per-family Blood modules with exhaustive matches.

### Step 5: simulator backend

Add the `sim` backend on the artifact seam. This also proves the backend
boundary is real.

`esp-generate` stays in step 3 for now. Moving to an owned Cargo scaffold is a
separate, later step, as `feedback/brittleseams.md` suggests.

---

## 10. Anti-patterns to avoid

- **Stringly kinds.** `driver: str` and `kind == "spi"` hide missing cases from
  the compiler.
- **Silent template defaults.** `{% else %}` in a generator must be a hard error
  or not exist.
- **One generic node type for all hardware.** A `HwNode` with many optional
  fields is hard to validate and read. Keep `BusDecl`, `DeviceDecl`, `PwmDecl`.
- **Tiny services for everything.** Blood `service` is for effect authority.
  Do not use it as a general DI container.
- **Jinja plus JSON as the emitter interface.** It loses types and spawns four
  processes per build.
- **Multiple edit sites per driver.** If a driver needs changes in four files,
  the architecture failed the "delightful" test.

---

## 11. Open questions

1. Should the `Driver` enum be the single source of truth for metadata too, or
   stay separate TOML plus generated Blood? (I lean to TOML + generated Blood.)
2. Should peripheral families live in one package namespace or separate Blood
   files that share a namespace? Blood allows one namespace across files, so
   separate files with no imports can stay simple.
3. Where should backend selection live: CLI flag, or an `<esp32gorge>` field?
   (Backend is a build choice, not project intent, so a CLI flag is likely
   better.)
4. When does `InitStep` need real dependency ordering? Only when DMA, radio, or
   timers share resources.
5. Do we keep `minijinja-cli` for any user-facing step, or remove it fully?
   (I prefer remove fully.)

---

## 12. Summary

Keep:

- Pure lowering to `Vec<Artifact>` (Arch 5).
- One Blood module per peripheral family with direct emission (Arch 4).
- Exhaustive enums for drivers, buses, and runtimes.
- Source positions on every IR node.
- The existing explicit escape hatches and validation.

Drop or defer:

- Linear tokens for Stage 2 (Arch 3): cannot check user input. `@sealed`
  (0.0.29) and `linear` can enforce construction and consume-once, but the
  `.espf.txt` conflict itself still needs a runtime check with a `SourcePos`.
- `service`/`layer` for compiler passes (Arch 2): extra machinery, no need.
- Full flat arenas (Arch 1): size does not need it.

The result: a new driver is one TOML row plus match arms the compiler asks for.
A new backend is one pure file. Both stay fast to test and impossible to leave
half-done without a compiler error.
