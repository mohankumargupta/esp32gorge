Yes—the overall 5-pass split (`core` → `backend.esphal` → `cli`) is clean, **but there are several genuinely brittle seams and a handful of items carrying structural weight by accident** rather than by contract.

Below are the concrete ones found in the code, ordered roughly from highest risk of surprise failure to lower-severity cleanup.

---

### Part 1: Brittle Seams (where passes or docs can silently disagree)

#### 1. Silent Stage 2 gaps that leak into Stage 4 or `rustc`
* **No unknown-attribute validation anywhere in `04_resolve/`:**
  `attr_shape_error` (`pkg/esp32gorge.core/01_syntax/attrs.blood`) only checks `=` vs `+=` and dotted names, and resolvers only query expected keys via `required_attr`/`optional_attr`.
  * Typos on optional attributes (`dutty="50"`, `timeout="100"`, `sample_rate_hz="44100"`, `addr="0x19"`) are **silently ignored** and fall back to defaults.
  * `docs/003-espf-format.md` §2.3 claims `pin="N"` is rejected as an unknown attribute, but `<led id="x" gpio="gpio4" pin="4" />` resolves with **zero errors**.
* **Missing `<project>` produces zero Stage 2 diagnostics:**
  In `pkg/esp32gorge.core/04_resolve/resolve_policy.blood`, `project_count` rejects `> 1` `<project>` tag, but never checks `project_count == 0`. In `resolve.blood`, `if chip.len() == 0 { return ir }` returns with an empty `Ledger`, so `esp32gorge.cli` proceeds to Stage 4 and fails with `error: lowering failed: UnknownTarget` instead of a source-located ESPF error.
* **Duplicate policy tags silently overwrite:**
  `<console>`, `<logger>`, `<panic>`, `<memory>`, and `<hal>` have no `> 1` check in `resolve_policy.blood`—a second tag quietly overwrites the first.
* **Hardcoded `SpanId { id: 0u32 }` on `UnknownChip` (`resolve.blood`):**
  `Ledger.emit_error(SpanId { id: 0u32 }, ResolveErrorKind.UnknownChip, ...)` assumes span `0` is `<project>`. Because `espf.blood` accepts sections in any order, putting `# services` first or `<console>` before `<project>` points the `UnknownChip` caret at the wrong element.
* **`spawner` is not reserved in `identifier_error` (`ir.blood` ↔ `emit_context.blood`):**
  `identifier_error` reserves `"delay"`, `"__gorge*"`, and Rust keywords, **not `"spawner"`**. Declaring `<led id="spawner" gpio="gpio4" />` in an `async` project passes Stage 2 and emits duplicate `spawner` fields/args in `Context` and `Context::new`.
* **Two `<wifi>` elements are not prevented:**
  `family_wifi.blood` does not claim a singleton `WIFI` block on `ChipBoard`, so two `<wifi>` declarations pass Stage 2 and fail `rustc` with a moved `peripherals.WIFI` error.

#### 2. `SystemPolicy` promises features that `backend.esphal` ignores
In `pkg/esp32gorge.core/03_ir/ir.blood`, `SystemPolicy` stores `logger`, `panic`, `alloc`, and `hal_unstable`, and `resolve_policy.blood` validates them—**but `esp32gorge.backend.esphal` never reads any of those four fields**:
* `emit_scaffold.blood` and `emit_main_rs` unconditionally emit `log-04`, `esp-backtrace` + `panic-handler`, and `esp-hal` feature `"unstable"`, ignoring `<logger format="defmt|none" />`, `<panic handler="rtt|halt" />`, and `<hal unstable="false" />`.
* `<memory alloc="true" />` without `<wifi>` or `psram="true"` emits no `esp-alloc` dependency or `heap_allocator!`.
* `ConsoleOutput.None` falls into the `else` branch of `emit_platform.blood` and emits `esp_log::init_usb!(peripherals);`.

#### 3. Hand-synchronized Cargo versions & opaque `CargoConflict`
* Even though `data/drivers.toml` centralizes driver crate versions, shared runtime crates are duplicated as raw string literals across emitters:
  * `static_cell = "2.1.1"` across **6 files** (`emit_scaffold`, `emit_buses`, `emit_drivers`, `emit_onewire`, `emit_pwm`, `emit_ws2812`)
  * `embassy-sync = "0.8.0"` across **3 files** (`emit_scaffold`, `emit_buses`, `emit_drivers`)
  * `embassy-net = "0.9.1"` (`emit_wifi`, `emit_ntp`)
  * `esp-alloc = "0.12.0"` and `esp-rtos = "0.5.0"` (`emit_scaffold`, `emit_wifi`)
  * `embedded-hal-bus = "0.3.0"` and `embassy-embedded-hal = "0.6.0"` (`emit_buses`, `emit_drivers`)
  * `embedded-graphics = "0.8.2"` twice in `emit_drivers`
* Updating one version without updating every copy triggers `LowerError.CargoConflict` at runtime, and `lower.blood` discards `CargoError { crate_name, detail }`, so the user gets no crate name in the error.

#### 4. Fragile `extra_files` merging & inner attribute in `emit_es8311.blood`
* In `pkg/esp32gorge.backend.esphal/03_lower/lower.blood`, colliding `extra_files` paths do:
  ```blood
  if extra_files[existing].content != extra.content {
      combined.push(extra.content)
  ```
  This works only under an unspoken invariant: every file path must emit **either** identical boilerplate (`gpio.rs`, `tmp123.rs`) **or** strictly unique per-`id` structs (`adc.rs`, `ds18b20.rs`, `ws2812.rs`). Mixing shared headers with per-device structs, or emitting chunks `A`, `B`, `A`, would duplicate Rust definitions.
* `emit_es8311.blood` emits the **inner attribute** `#![allow(non_camel_case_types)]` in every codec chunk. That only compiles today because `chips.toml` currently defines only `I2S0`; on a chip with `I2S1` and two codecs, concatenating a second `#![...]` mid-file will fail `rustc`.
* `lower.blood` slices `"src/"` and `"src/drivers/"` with hardcoded byte offsets (`4`, `12`, `3`), and `emit_lib_rs` in `emit_scaffold.blood` still hardcodes `module == "gpio"` and `module == "pwm"` to emit `pub use` re-exports.

#### 5. Drift between catalogs and verification targets
* **`chips.toml` vs `esphal_targets.toml`:** `just generate-check` verifies each `.blood` file against its own `.toml`, not cross-file parity. Adding `chip_capabilities` for a 4th chip in `data/chips.toml` without adding it to `data/esphal_targets.toml` passes Stage 2 and fails Stage 4 (`LowerError.UnknownTarget`).
* **`emit_drivers.blood` internal bypass:** `let bus_expr = device_bus_expr(...)` at the top of `emit_bus_device` is dead/ignored for `Tmp123`, `Ili9341`, and `Ssd1306`, which each call separate helpers inside their `match` arms.
* **`check-generated` coverage (`justfile`):** compiles only `es8311_audio` (blocking + async) and `tmp123_spi` (blocking + async); `ws2812`, `ds18b20`, `adc_read`, `pwm_fade`, `wifi_station`, `ntp_client`, `ili9341_spi`, and `ssd1306_i2c` are only Rust-compiled during `just e2e` (and `adc_read`, `ili9341_spi`, `ntp_client`, `pwm_fade`, and `wifi_station` only have boot-smoke checks in `e2e/test_examples.py`).
* **`prune_stale` (`pkg/esp32gorge.cli/main.blood`):** calls `std.fs_ops.walk_dir(build_dir)` and filters `rel.starts_with("target/")` *after* traversal—meaning once `target/` exists, every build walks the entire Cargo target tree just to skip it.

---

### Part 2: Load-Bearing Items That Shouldn't Be

1. **Kahn's insertion-order tie-breaking for LEDC (`emit_pwm.blood` + `init_dag.blood`):**
   `emit_pwm.blood` only declares `let mut __gorge_ledc = ...` when `timer.timer == 0u8`. A second `<ledc>` timer (`timer == 1u8`) uses `__gorge_ledc`, **but there is no `DepEdge` from timer `1` to timer `0`**. Only `InitDag.topo_order` breaking ties by insertion order keeps timer `0` ahead of timer `1` and its `<pwm>` channels.

2. **LEDC linear tokens are discarded (`family_pwm.blood`), and channels are checked per-timer instead of per-LEDC block (`ir.blood`):**
   * `prepare_pwm` pre-scans the raw AST, splits `Ledc` into `LedcTimerToken` + `ChannelToken`, and **immediately consumes and drops all tokens** in `consume_ledc_tokens` instead of passing them to `resolve_ledc_element` / `resolve_pwm_element`.
   * Worse, `resolve_pwm_element` validates uniqueness via `ir.has_pwm_channel(timer_id, channel_value)`—which checks `item.timer_id == timer_id && item.channel == channel`. On ESP32 hardware, LEDC `Channel0..N` are global peripheral channels, not scoped per timer; two `<ledc>` timers with `<pwm channel="0">` on each will pass Stage 2 and emit two `Number::Channel0` bindings. (Meanwhile, `ChipBoard.claim_channel` in `board.blood` exists and is only used by unit tests.)

3. **`ir.exports` doing double duty as an internal ID registry (`ir.blood`):**
   `ir.exports` is documented as the unified list of `Context` exports, yet `family_buses`, `family_i2s`, `family_pwm` (timers), and `family_onewire` all push non-exported internal peripherals into `ir.exports` solely so `ir.has_id` can detect duplicate `id`s. `backend.esphal` ignores `ir.exports` entirely and derives `Context` from `ComponentEmission.context_field`. Any new backend that trusts `ir.exports` to mean "`Context` fields" will try to export `i2c0`, `ledc0`, and `ow0`.

4. **`ChipBoard.claim_dma` relying on contiguous `0, 1, 2` ordering in `data/chips.toml` (`board.blood`):**
   `claim_dma` returns `DmaToken { channel: slot.to_u8() }` (the count of DMA entries seen so far) instead of `board.capabilities.peripheral_blocks[i].id.index`. If a chip lists non-zero-based or non-contiguous DMA block indices, `claim_dma` will emit the wrong `DMA_CHn`.

5. **Implicit `u64` pin cap and overly strict `miso` capability (`board.blood`, `family_buses.blood`):**
   * `ChipBoard.used_pins` uses `1u64 << pin.to_u64()`, silently assuming no target chip ever has GPIO `>= 64`.
   * `resolve_spi` claims `miso` with `PinCap.InputOutput` instead of `PinCap.Input`, which will reject valid input-only pins once `esp32` (GPIO 34–39) is enabled.

6. **Pass-order coupling for `ADC2` + `Wi-Fi` (`family_adc.blood`):**
   Unlike `validate_codec_buses` and `link_ws2812_edges` (which were cleanly centralized in `post_resolve.blood`), `family_adc.blood` checks `ir.has_wifi()` mid-pass, silently depending on `# peripherals` running before `# devices` in `resolve.blood`.

7. **Doubled `$$` in generated doc comments (`emission.blood`, `emit_es8311.blood`, `esphal_snapshot_tests.blood`):**
   `espf_ref_text` returns `"$$"` (and `emit_es8311.blood` writes `"$$${...}"`), so generated `Context` rustdocs contain `bus="$$i2c0"` instead of `bus="$i2c0"`, and the snapshot tests currently lock in that quirk.
