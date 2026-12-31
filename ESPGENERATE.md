Your instinct is spot-on. `<esp-generate profile="..." />` in `.espf.txt` feels out of place because **`esp-generate` is a Stage 3 build tool, not user hardware or system intent.** Putting it in `.espf.txt` leaks an implementation detail into the configuration language and creates redundancy—right now `helloworld.espf.txt` has to state `embassy` twice (`runtime="embassy"` and `profile="embassy"`), and `resolve.blood` has to catch when they disagree.

Given your Zen (**explicit over implicit**, `VISION.md` §8.2), there is a much cleaner pattern than either `<esp-generate>` or silent magic inference.

---

### 1. Why Pure Implicit Inference Breaks Your Zen

Suppose a user writes:
```xml
<project name="sensor" chip="esp32c6" runtime="blocking" />
# peripherals
  <wifi id="radio" />
```

If the compiler **implicitly** upgrades `runtime` to `async` and silently turns on a heap allocator (`alloc`) just because `<wifi>` is present:
- Reading `# esp32gorge` now **lies** to the human (`runtime="blocking"` in the file actually compiles as async!).
- `src/app.rs` unexpectedly has to be `async fn run`, even though the file never asked for async.
- Heap allocation gets silently enabled on a `no_std` microcontroller without the developer knowing why RAM disappeared.

In embedded systems, **silent capability escalation is a trap.**

---

### 2. The Sweet Spot: **Explicit Intent + Requirement Checking**

Instead of **implicit inference** (*"using X silently enables Y"*), use **explicit intent + constraint validation** (*"using X **requires** Y; fail loudly if the user hasn't enabled Y"*):

1. **The user declares system intent explicitly in domain terms** (no mention of `esp-generate`):
   - **Execution model:** `runtime="blocking"` or `runtime="async"` (in `# esp32gorge`)
   - **Memory / heap policy:** `<memory alloc="false" />` or `<memory alloc="true" />`
   - **Observability / diagnostics:** `<logger format="log" />` (or `"defmt"` / `"none"`), `<panic handler="backtrace" />` (or `"rtt"` / `"halt"`)
   - **Console transport:** `<console output="uart" />` or `"usb-serial-jtag"`
   - **Hardware & connectivity:** `<wifi>`, `<ble>` in `# peripherals` / `# services`

2. **The compiler (`resolve` / `validate_ir`) checks requirements rather than mutating intent:**
   - `<wifi>` declares a requirement: `needs [AsyncExecutor, HeapAlloc, UnstableHal]`.
   - If the user wrote `runtime="blocking"` or `alloc="false"`, compilation fails at Stage 2 with a clear diagnostic:
     > `error: <wifi id="radio"> requires runtime="async" and <memory alloc="true" /> (currently runtime="blocking", alloc="false").`
   - Every capability active in the binary is **explicitly written in `.espf.txt`**, and nothing sneaks in behind the user's back.

Notice how well this aligns with `docs/003-espf-format.md`, which already listed `<console>`, `<logger>`, and `<options>` in `# esp32gorge`!

---

### 3. Every `esp-generate` Option Maps Cleanly to Either Hardware, Policy, or Tooling

If you look at `data/esp-generate-options.toml`, every single feature falls into one of three buckets—and **none** of them need the user to say `esp-generate`:

| `esp-generate` option | What it really is | Where it belongs in `.espf.txt` |
|---|---|---|
| `embassy` | Execution model | `runtime="async"` (or `"embassy"`) on `<project>` |
| `wifi` | Hardware peripheral / service | `<wifi>` in `# peripherals` |
| `ble-trouble` | Hardware peripheral / service | `<ble>` in `# peripherals` |
| `alloc` | Memory policy | `<memory alloc="true" />` in `# esp32gorge` |
| `log` / `defmt` | Logging policy | `<logger format="log" />` or `"defmt"` |
| `esp-backtrace` / `panic-rtt-target` | Panic policy | `<panic handler="backtrace" />` or `"rtt"` |
| `unstable-hal` | HAL API stability policy | `<hal unstable="true" />` (or required explicitly when using an unstable peripheral) |
| `probe-rs`, `embedded-test`, `stack-smashing-protection` | Build/debug/hardening tooling | `<toolchain runner="probe-rs" stack-protection="true" />` or `<options ... />` |

Now look at how Stage 3 (`EspHalPlan` lowering) works:
- `SystemIR` carries abstract fields: `execution: Async`, `alloc: false`, `logger: Log`, `panic: Backtrace`, `hal_unstable: true`.
- The **`EspHal` backend** deterministically synthesizes `["unstable-hal", "log", "esp-backtrace", "embassy"]` and feeds them to `esp-generate`—completely invisibly to the `.espf.txt` author.
- A future **`Sim` backend** reads the exact same `SystemIR` (`execution: Async`, `logger: Log`) and ignores `esp-generate` completely.

---

### 4. Avoiding Boilerplate Without Becoming Implicit

A fair concern with "explicit over implicit" is: *"Does a hello-world `.espf.txt` now need 6 tags?"*

You have two clean ways to keep `.espf.txt` concise while honoring the Zen:

1. **Explicit defaults documented on `<project>` / `# esp32gorge`:**
   Just as `<console>` already defaults to `usb-serial-jtag` when omitted, `<logger>`, `<panic>`, and `<memory>` can have documented, conservative defaults (e.g., `alloc="false"`, `logger="log"`, `panic="backtrace"`). Conservative defaults (`alloc="false"`, `blocking`) are safe because *opting into* heap or async still requires explicit declaration.
2. **Or a domain-named `<system>` / `<profile>` attribute (not tool-named):**
   If you want shorthand presets, name them after **system guarantees**, not `esp-generate`:
   ```xml
   <project name="helloworld" chip="esp32c3" runtime="async" />
   <console output="uart" />
   <logger format="log" />
   <panic handler="backtrace" />
   ```
   Even without any `<profile>` tag at all, that `helloworld.espf.txt` is **4 lines**, completely readable, 100% explicit, and has zero coupling to `esp-generate`.

---

### 5. Practical Transition Strategy

You don't have to break existing examples today to move in this direction:

1. **Keep `<esp-generate>` as an optional compatibility/escape-hatch element** during the `SystemIR` refactor so `examples/minimal` and `examples/helloworld` stay untouched and green.
2. **Introduce the domain elements** (`<logger>`, `<panic>`, `<memory>`, `<hal>`, and `runtime="async"` as a synonym/successor for `"embassy"`) in Stage 2 (`resolve.blood`), populating `SystemIR.capabilities` directly.
3. **Require-don't-infer check:** When hardware elements like `<wifi>` arrive in M2/M3, check `SystemIR.capabilities` and reject missing prerequisites (`async`, `alloc`) with an exact remediation hint rather than silently enabling them.
4. Once domain tags cover all options you care about, deprecate `<esp-generate>` (or keep only `<options>` for rare build-flag overrides like `stack-smashing-protection`).
