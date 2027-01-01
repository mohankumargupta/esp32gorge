In `esp32gorge`, `src/app.rs` currently feels clunky compared to your `espforge` example for two reasons:
1. `emit_context.blood` makes all `Context` fields private behind `&mut self` getters (`ctx.room()`, `ctx.strip()`), which prevents disjoint field borrows (e.g. holding `let room = ...` alongside `ctx.delay`) and forces `ctx.<id>()` on every call.
2. Nothing in `src/app.rs` gives you a fast, local view of what `.espf.txt` declared (`id`, bus/pin, or type) without reopening `.espf.txt` or digging through `build/`.

Here are **5 low-burden solutions implemented in Blood** inside `esp32gorge` (no changes to `esp32gorge.core` needed unless noted):

---

### 1. Make `Context` Fields `pub` (+ a `pub logger` ZST)
**Where in Blood:** `pkg/esp32gorge.backend.esphal/03_lower/emit_context.blood` (~10 lines)

Change `emit_context` to emit `pub` fields on `Context` (keeping `Delay` `Copy` or `&`-shared, and optionally adding a zero-sized `pub logger: Logger` wrapper around `log::{info, warn, error}`):

```blood
// emit_context.blood
out.push("\npub struct Context {\n    pub delay: Delay,\n    pub logger: Logger,\n")
for em in emissions {
    if em.context_field is .Some(field) {
        out.push("    pub ${field.name}: ${field.rust_type},\n")
    }
}
```

**What `ds18b20/src/app.rs` becomes:**
Because `app::run(ctx: Context)` already takes `Context` **by value**, you can move or destructure ESPF items once before `loop`:
```rust
use crate::Context;

pub fn run(ctx: Context) -> ! {
    let Context { mut room, delay, logger } = ctx;
    loop {
        match room.read_temperature() {
            Ok(t) => logger.info(&format_args!("ds18b20 t={}", (t * 10.0 + 0.5) as i32)),
            Err(_) => logger.error(&format_args!("ds18b20 read failed")),
        }
        delay.sleep_ms(1000);
    }
}
```
* **Why it’s light:** Tiny change in one Blood file. Destructuring `Context { ... }` immediately checks at compile time that you listed every ESPF `id` (or use `..` to ignore unused ones).

---

### 2. Emit `device!` / `use_espf!` Macros + a `pub mod espf` Reference Mirror
**Where in Blood:** `pkg/esp32gorge.backend.esphal/03_lower/emit_context.blood` & `emit_scaffold.blood` (~25 lines)

Have `emit_lib_rs` (or `emit_context.blood`) emit two small helpers directly from `emissions` / `ir`:
1. **`macro_rules! device` / `bind!`:**
   ```rust
   #[macro_export]
   macro_rules! device {
       ($ctx:expr, $id:ident) => { &mut $ctx.$id };
   }
   ```
   (Requires `pub` fields from #1, or `paste`-free field matching.)
2. **`pub mod espf` (re-exported in `src/lib.rs`):**
   Generated from `ir.exports` + `emissions`, emitting doc-commented type aliases and constants for every ESPF declaration:
   ```blood
   // In lower.blood / emit_context.blood
   // Emits into src/espf.rs:
   /// Declared in .espf.txt as <ds18b20 id="room" bus="$ow0" />
   pub type room = crate::drivers::ds18b20::Ds18b20_room;
   pub const CHIP: &str = "esp32c3";
   ```

**What `src/app.rs` becomes:**
```rust
use crate::{Context, device, espf};

pub fn run(mut ctx: Context) -> ! {
    let room = device!(ctx, room);
    // Typing `espf::` in rust-analyzer shows every ESPF id + its ESPF tag doc comment
    ...
}
```
* **Why it’s light:** Zero changes to `esp32gorge.core`, and gives instant IDE autocomplete/hover docs of your `.espf.txt` inside `src/app.rs`.

---

### 3. Support `setup` + `forever` Lifecycle in `emit_platform.blood`
**Where in Blood:** `pkg/esp32gorge.backend.esphal/03_lower/emit_platform.blood` (~15 lines; optionally a 1-attribute toggle in `resolve_policy.blood`)

`emit_platform` already branches on `ExecutionModel.Async` vs `Blocking`. You can emit your exact `espforge` lifecycle (`app::setup(&mut __gorge_ctx)` once, then `loop { app::forever(&mut __gorge_ctx) }` with `.await` in async mode):

```blood
// emit_platform.blood
if runtime == esp32gorge.core.ExecutionModel.Async {
    out.push("    app::setup(&mut __gorge_ctx).await;\n")
    out.push("    loop {\n        app::forever(&mut __gorge_ctx).await;\n    }\n")
} else {
    out.push("    app::setup(&mut __gorge_ctx);\n")
    out.push("    loop {\n        app::forever(&mut __gorge_ctx);\n    }\n")
}
```

*(If you don't want to rewrite all 21 existing examples at once, `pkg/esp32gorge.cli/main.blood` already loads `app_source` via `load_source(app_path)`—you can pass a flag or check `<project>` policy / `app_source.contains("fn setup(")` to pick `setup`/`forever` vs `run` cleanly.)*

**What `ws2812/src/app.rs` becomes:**
Pair with #1 and #2 and it matches your `espforge` snippet almost line-for-line:
```rust
pub fn setup(ctx: &mut Context) {
    let strip = device!(ctx, strip);
    ...
}

pub fn forever(ctx: &mut Context) {
    ctx.delay.sleep_ms(500);
}
```

---

### 4. Split `Sys` (Runtime) from `Hw` / `Espf` (Declared Hardware)
**Where in Blood:** `pkg/esp32gorge.backend.esphal/03_lower/emit_context.blood` & `emit_platform.blood` (~20 lines)

Right now `Context` mixes runtime services (`delay`) with `.espf.txt` hardware (`room`, `strip`, `radio`). Instead, emit two structs in `src/context.rs`:
- `pub struct Sys { pub delay: Delay, pub logger: Logger }`
- `pub struct Espf { pub room: crate::drivers::ds18b20::Ds18b20_room, ... }` (containing **only** what was declared in `.espf.txt`)

And pass `(sys, espf)` to `app::run(sys: &Sys, espf: &mut Espf)` (or nest `pub sys: Sys` and `pub espf: Espf` inside `Context`).

**What `ds18b20/src/app.rs` becomes:**
```rust
use crate::{Espf, Sys};

pub fn run(sys: Sys, mut espf: Espf) -> ! {
    loop {
        match espf.room.read_temperature() {
            Ok(t) => sys.logger.info(...),
            Err(_) => sys.logger.error(...),
        }
        sys.delay.sleep_ms(1000);
    }
}
```
* **Why it helps you reference ESPF:** `espf.` in autocomplete lists **strictly** the items from `# peripherals` / `# devices` / `# services` with no runtime clutter, and `espf.room` never collides with `sys.delay` in the borrow checker.

---

### 5. Add an `esp32gorge refs` / Auto-Stub Subcommand in `esp32gorge.cli`
**Where in Blood:** `pkg/esp32gorge.cli/main.blood` (~30 lines, using `outcome.ir` already produced by `resolve_project`)

Without changing generated firmware types at all (or alongside #1–#4), add a `refs` (or `init`) mode in `main.blood` that walks `outcome.ir.components` / `outcome.ir.exports` and prints a ready-to-paste `src/app.rs` reference block or writes a starter `src/app.rs` if missing:

```blood
// In pkg/esp32gorge.cli/main.blood
fn print_espf_refs(ir: esp32gorge.core.SystemIR) needs { std.sys.Stdio } {
    for exp in ir.exports {
        std.sys.Stdio.println("  ${exp.id}: ${exp.kind}")
    }
}
```
Extended slightly with `emissions` from `esp32gorge.backend.esphal`, `just run refs examples/ds18b20/ds18b20.espf.txt` can print the exact copy-paste `let` bindings and Rust types:
```text
// ESPF exports for ds18b20_read (esp32c3, blocking):
//   let mut room = ctx.room;   // Ds18b20_room (<ds18b20 id="room" bus="$ow0" />)
//   let delay = ctx.delay;     // Delay
```
* **Why it’s light:** Purely additive in `cli/main.blood`, zero risk to existing snapshots or `e2e` tests, and gives you an instant cheat sheet for any `.espf.txt` when writing `src/app.rs`.

---

### Recommended Low-Burden Combo
If you want the quickest win with minimal Blood code: do **#1 (`pub` fields + `pub logger`)** + **#2 (`device!` macro + `pub mod espf`)** — roughly ~35 lines of Blood total in `emit_context.blood` and `emit_scaffold.blood`, preserving `app::run` compatibility while giving you `let room = device!(ctx, room);` and `espf::` IDE lookup immediately. Add **#3** if you also prefer `setup`/`forever` over `run`.


another option


Splitting into **three objects — `ctx`, `devices`, and `services`** — is a very natural fit for `esp32gorge` because it maps 1:1 to your `.espf.txt` structure:

| `.espf.txt` section | Rust object | Contents |
|---|---|---|
| `# esp32gorge` | `ctx` (`Context`) | `delay`, `logger`, runtime utilities |
| `# peripherals` + `# devices` | `devices` (`Devices`) | `room`, `strip`, `status_led`, `radio`, etc. |
| `# services` | `services` (`Services`) | `clock` (`<ntp>`), future MQTT/HTTP clients |

### What `src/app.rs` looks like

For **`ds18b20`** (with `pub` fields on all three structs):
```rust
use crate::{Context, Devices, Services};

pub fn run(ctx: Context, mut devices: Devices, _services: Services) -> ! {
    loop {
        match devices.room.read_temperature() {
            Ok(t) => log::info!("ds18b20 t={}", (t * 10.0 + 0.5) as i32),
            Err(_) => log::error!("ds18b20 read failed"),
        }
        ctx.delay.sleep_ms(1000);
    }
}
```

For **`ntp_client`** (where all three are actually used):
```rust
use crate::{Context, Devices, Services};

pub async fn run(ctx: Context, devices: Devices, services: Services) -> ! {
    devices.radio.wait_connected().await;
    loop {
        match services.clock.sync().await {
            Ok(time) => log::info!("ntp synced: {} s", time.unix_seconds),
            Err(e) => log::warn!("ntp sync failed: {:?}", e),
        }
        ctx.delay.sleep_ms(60_000).await;
    }
}
```

Or with `setup` / `forever` (`setup(&mut ctx, &mut devices, &mut services)`):
```rust
pub fn setup(ctx: &mut Context, devices: &mut Devices, _services: &mut Services) {
    ctx.logger.info("WS2812 RGB strip example");
    devices.strip.set_pixel(0, 32, 0, 0);
    let _ = devices.strip.show();
}

pub fn forever(ctx: &mut Context, _devices: &mut Devices, _services: &mut Services) {
    ctx.delay.sleep_ms(500);
}
```

---

### Why it works so well (and two small nuances)

**Strengths:**
1. **Zero borrow-checker collisions:** `devices.room`, `services.clock`, and `ctx.delay` are completely independent structs, and `pub` fields inside `Devices` allow disjoint borrows (`&mut devices.temp_a` and `&mut devices.temp_b` at the same time).
2. **Instant ESPF lookup in IDE autocomplete:** Typing `devices.` lists *only* hardware you declared in ESPF; `services.` lists *only* services; `ctx.` lists *only* system tools (`delay`, `logger`).
3. **Zero RAM overhead when empty:** If `# services` is empty, `pub struct Services;` is a zero-sized type (0 bytes).

**Nuances to decide up front:**
1. **Empty `Services` parameter noise:** In projects like `blinky` or `ds18b20` with no `# services`, passing 3 arguments forces `_services: Services` (or `#![allow(unused_variables)]` like `espforge`).
   * *Alternative:* Keep **one** `Context` parameter containing 3 `pub` sub-structs (`ctx.sys`, `ctx.devices`, `ctx.services`). Then `blinky` ignores `ctx.services` with zero unused-arg warnings, while `ntp_client` can do `let Context { sys, devices, services } = ctx;` to get the exact 3 locals.
2. **Where `<wifi>` goes:** `<wifi>` is declared in `# peripherals` (alongside `i2c0`, `spi2`, `ow0`). Buses aren't exported to app code (`context_field = None`), whereas `<wifi>` *is* exported (`WifiStation`). Putting `<wifi>` into `Devices` keeps it at 3 objects rather than needing a 4th `peripherals` object (`devices.radio` waits for link, `services.clock` uses it).

---

### How small the Blood change is

You don't even have to touch `esp32gorge.core` or any existing device emitter (`emit_gpio`, `emit_pwm`, `emit_adc`, `emit_onewire`, `emit_ws2812`, `emit_wifi`, `emit_drivers`):

1. **`pkg/esp32gorge.backend.esphal/03_lower/emission.blood`** — add a 2-variant `ContextGroup`:
   ```blood
   @derive(Copy, std.Eq, std.Show)
   pub enum ContextGroup {
       Device,
       Service,
   }
   ```
   Add `pub group: ContextGroup` to `ContextField`, with `ContextField.new(...)` defaulting to `ContextGroup.Device` and adding `ContextField.service(name, rust_type)` for services.
2. **`04_families/emit_ntp.blood`** — change `ContextField.new(...)` to `ContextField.service(...)` (the *only* family emitter that changes).
3. **`03_lower/emit_context.blood`** — emit `pub struct Context { pub delay: Delay, ... }`, `pub struct Devices { pub ... }`, and `pub struct Services { pub ... }` by filtering `emissions` on `field.group`.
4. **`03_lower/emit_platform.blood`** — build `__gorge_ctx`, `__gorge_devices`, `__gorge_services` and pass them to `app::run(...)` (or `setup`/`forever`).
5. **`03_lower/emit_scaffold.blood`** — update `emit_lib_rs` to `pub use context::{Context, Delay, Devices, Services};`.

Total Blood diff is ~40 lines across those 5 files (plus updating `esphal_snapshot_tests.blood` and the `examples/*/src/app.rs` signatures).
