# Refactor plan: seams exposed by the ES8311 work (revised)

This plan fixes the weak points found while adding the ES8311 audio codec.
Do the items in order. Each item is small and can be checked on its own.

Rules that still apply:
- `just verify` must pass after every item.
- Do not change `README.md`.
- Keep `esp32gorge.core` pure (`caps: []`).
- Do not add IR data that no pass checks.

---

## 1. Map IR edges to DAG nodes explicitly

**Problem.** In `pkg/esp32gorge.backend.esphal/03_lower/lower.blood`, an IR edge
`from.id` is used as an index into `comp_nodes`. This works only because every
component currently adds one DAG node, in order. An edge with a bad ID is
silently skipped (`if from_index < comp_nodes.len() && to_index <
comp_nodes.len()`), and `InitDag.topo_order` in `02_schedule/init_dag.blood`
also ignores out-of-range node IDs. The init order can silently fall back to
insertion order and still build and run.

**Plan.**
- Add `node_by_component: Vec<Option<u32>>` in `lower.blood`, pre-populated as
  each component in `ir.components` is lowered.
- Each component arm stores its DAG node at its own component index.
- For every IR edge, look up both `from` and `to` nodes. If either is missing or
  out of bounds or `Option.None`, fail with `LowerError.EdgeTargetMissing`
  in `pkg/esp32gorge.core/05_backend/backend.blood`. Adding the variant is
  cheap: `esp32gorge.cli/main.blood` prints `${err}` with `std.Show`, and
  `esp_hal_backend.blood` only forwards the error.
- Remove the `from_index < comp_nodes.len()` skip.
- Make `InitDag.topo_order` return `None` for an edge whose node ID is out of
  range (it ignores them today), so no bad edge is silently dropped.
- Add a unit test in `esphal` that passes an IR edge with a bad node ID and
  expects `LowerError.EdgeTargetMissing`.
- Add an `InitDag` test that pins both: an edge that reverses insertion order
  is followed, and an edge to a missing node returns `None`.

**Done when.** No silent edge skips exist. The bad-edge test fails before the
fix and passes after it.

---

## 2. Give families a single post-resolve hook

**Problem.** `validate_codec_buses` and `link_ws2812_edges` are called by name
at the bottom of `pkg/esp32gorge.core/04_resolve/resolve.blood`. Each new
cross-component check or wiring pass means editing `resolve.blood` again.

**Plan.**
- Add `pub fn post_resolve(mut ir: SystemIR) needs { Ledger }` in a new
  `pkg/esp32gorge.core/04_resolve/post_resolve.blood`.
  - Note: `mut ir: SystemIR` is required because `link_ws2812_edges(mut ir)`
    adds `DepEdge`s to `ir`.
- Have `post_resolve` call `link_ws2812_edges(mut ir)` and
  `validate_codec_buses(ir)`.
- Keep the check/wiring bodies in `family_ws2812.blood` and
  `family_es8311.blood`.
- Make `resolve.blood` call only `post_resolve(mut ir)`.
- Do not add a trait system or dynamic registry unless a third caller needs it.
- Add a resolver test confirming both `link_ws2812_edges` and
  `validate_codec_buses` still fire through `post_resolve`.

**Done when.** `resolve.blood` has one post-resolve call after the section
loops, and no family-specific validation or edge-linking names.

---

## 3. Clean up the section tag router

**Problem.** `resolve.blood` already routes each section through one central
`if/else` chain, while `prepare_pwm` in `family_pwm.blood` independently
pre-scans raw sections for `ledc` and `pwm` tags, and `lower.blood` has its
own `match`. The `esp32gorge` section is routed separately in
`resolve_policy.blood` and already reports `UnknownTag`; keep that router as is.

**Plan.**
- Extract one helper per section in `resolve.blood`:
  `resolve_peripheral_element`, `resolve_device_section_element`, and
  `resolve_service_element`.
- Keep error messages identical to today so existing tests do not change.
- Leave the `lower.blood` `match` as is (exhaustive compiler checking on
  `Component` is a strength, and function-pointer tables add complexity for
  little gain).
- Add/verify an unknown-tag test for every section (`esp32gorge`,
  `peripherals`, `devices`, `services`). The `esp32gorge` test already exists
  (`rejects retired esp-generate and options policy tags`).

**Done when.** `resolve()` reads cleanly at the section level without inline
tag chains, and every section's unknown-tag error path is covered by tests.

---

## 4. Share helpers for cross-emitter local names

**Problem.** `__gorge_<id>` local names are constructed independently by string
interpolation across emitters (`emit_i2s`, `emit_es8311`, `emit_buses`,
`emit_drivers`, `emit_pwm`, `emit_onewire`, `emit_wifi`, `emit_ntp`,
`emit_gpio`, `emit_adc`, `emit_ws2812`) and in `emit_platform.blood`
(`Context::new(...)`). A rename in one emitter breaks consumers only when
`cargo build` runs.

**Plan.**
- Add helpers in `pkg/esp32gorge.backend.esphal/03_lower/emission.blood`
  (alongside `espf_ref_text`) whose names match `emit_buses.blood`:
  - `component_local(id)` -> `__gorge_${id}`
  - `bus_static_local(id)` -> `__gorge_bus_${id}`
  - `bus_ref_local(id)` -> `${component_local(id)}_bus`
  - `onewire_local(id)` -> `__gorge_onewire_${id}`
  - `timer_local(id)` -> `__gorge_timer_${id}`
  - `ledc_local()` -> `__gorge_ledc`
  - `rmt_local()` -> `__gorge_rmt`
- Use these helpers in `emit_platform.blood`, `emit_i2s.blood`,
  `emit_es8311.blood`, and every other emitter that defines or consumes a
  cross-emitter `__gorge_*` local.
- Add a snapshot test that generates an I2S + ES8311 pair and verifies the
  codec init statement and `Context::new` arguments reference the exact local
  declared by the bus init.

**Done when.** No emitter builds cross-component `__gorge_` names by hand
outside `emission.blood`.

---

## 5. Add a compile check for generated drivers (blocking + async)

**Problem.** Driver bodies such as `emit_es8311.blood`, `emit_onewire.blood`,
`emit_ws2812.blood`, and `raw_drivers.blood` are Rust string emitters.
`just verify` only checks text snapshots, so Rust type errors in either the
blocking or async branch surface only during `cargo build` or `just e2e`.
In particular, there is currently no checked-in async ES8311 example, so the
async ES8311 path is never compiled at all.

**Plan.**
- Add a `just check-generated` target that builds and runs `cargo check` (not
  `--release`, to keep it fast) on:
  - `examples/es8311_audio` (blocking ES8311 + I2S + I2C),
  - an async ES8311 case (e.g., generating a temporary `.espf.txt` + stub
    `src/app.rs` in `mktemp -d` and running `blood run ... build` +
    `cargo check`), so `@ASYNC@` / `write_async` / `wait_async().await` are
    type-checked too,
  - one blocking + one async example with raw/custom drivers (e.g.,
    `examples/tmp123_spi` and `examples/tmp123_spi_async`).
- Each case must run `just run build <project.espf.txt>` (generate `build/`)
  before `cargo check`, and the temporary async `app.rs` must call the async
  methods (`play(...).await`, `record(...).await`, `set_volume(...).await`)
  so the async signatures are type-checked.
- Keep `just check-generated` separate from `just verify` so `just verify`
  remains fast on Raspberry Pi 4 (`BLOOD_CPU=generic`); run `check-generated`
  in CI and when touching Rust emitter templates.
- Add a short note to `GOTCHAS.md`: driver template changes need
  `just check-generated`.

**Done when.** `just check-generated` passes on a clean tree (covering both
blocking and async ES8311) and fails on a deliberate type error in either branch
of the ES8311 template.

---

## 6. Document DMA handle ownership, async cancellation, and buffer limits

**Problem.** `play` and `record` in `emit_es8311.blood` take `tx`/`tx_buf` and
`rx`/`rx_buf` out of `Option` fields and restore them at the end. In `no_std`
with `esp-backtrace`, panics halt the chip anyway, and all normal/`Err` return
paths already restore the fields. Moreover, `tx.write(buf)` / `rx.read(buf)`
move ownership into the `transfer` value, so a simple Drop guard holding
`(tx, tx_buf)` cannot hold them during the transfer. The real hazard is **async
cancellation**: dropping a `play(...).await` or `record(...).await` future
mid-transfer (e.g., via `select` or a timeout) drops the in-flight transfer and
loses the handle and buffer.

**Plan.**
- Do not add a broken or complex RAII wrapper around `tx`/`rx`.
- Document clearly in both the generated `src/drivers/es8311.rs` doc comments
  and `GOTCHAS.md`:
  - In `async` projects, do not cancel/drop `play` or `record` futures
    mid-transfer; doing so drops the in-flight I2S transfer and DMA buffer.
  - `record(&mut [i16])` reads at most one DMA buffer per call (512 stereo
    frames / 2048 bytes).
- Keep the existing `Err` restoration paths intact and verify them with
  `just check-generated`.

**Done when.** Async cancellation behavior and the 512-sample `record` limit
are documented in both `GOTCHAS.md` and the emitted `es8311.rs` module.

---

## 7. Stabilize the E2E wait

**Problem.** `e2e/examples/es8311_audio/test_es8311_audio.py` waits for a
second `es8311 playing` log line because `e2e/parts/es8311.wasm` needs a full
100 ms level window before reporting `playing=true`. That couples the test to
log wording and tick count.

**Plan.**
- Keep one startup log check (`dut.expect("es8311 ready")`).
- Replace the duplicate `dut.expect("es8311 playing")` wait with a helper that
  polls `dut.espemu.control_command("part codec state")` until `"playing=true"`
  appears or a deadline expires.
- Check the remaining tests under `e2e/examples/` to confirm none rely on
  counting repeated log lines.

**Done when.** The ES8311 E2E test no longer waits for a second
  `es8311 playing` log line; it polls `part codec state` until `playing=true`
  or a deadline expires.

---

## 8. Lock in the multi-bus device model (Option B)

**Problem.** `BusDeviceComponent` models a single `bus_id`, while ES8311 needs
an I2S bus (including `I2sBusComponent` pin details for building `i2s_tx`/
`i2s_rx`), an exclusive I2C control bus, optional `pa` pin, and DMA buffers.

**Decision: Option B (dedicated family for multi-bus devices).**
- Keep `Component.Es8311`, `family_es8311.blood`, and `emit_es8311.blood` as a
  dedicated family rather than forcing two-bus state into `DriverContract` and
  `BusDeviceComponent`. Pushing ES8311 into the generic device path would bloat
  `DriverContract` and `family_devices.blood` while still requiring a custom
  `lower.blood` arm to access `I2sBusComponent`.
- Revisit generalizing only when a second two-bus device exists and shows what
  needs to be shared.
- Document this in `VISION.md` (and bring `VISION.md` §8 "Established Baseline"
  up to date with `ds18b20`, `ili9341`, `ssd1306`, `es8311`, and `psram`).

**Done when.** `VISION.md` reflects the dedicated multi-bus family pattern and
the current baseline.

---

## Order and checkpoints

1. Item 1 (edge mapping) — core safety, no user-visible change.
2. Item 2 (`post_resolve` hook) — small, fixes `mut ir` signature.
3. Item 4 (shared local-name helpers in `emission.blood`) — small, covers all cross-emitter locals.
4. Item 5 (`just check-generated`) — catches Rust type errors in blocking and async drivers early.
5. Item 7 (E2E polling wait) — test stability.
6. Item 3 (section router cleanup) — readability and unknown-tag test coverage.
7. Item 6 (DMA async-cancellation & buffer-limit docs) — accurate contract documentation.
8. Item 8 (multi-bus model decision in `VISION.md`) — alignment with current baseline.

Run `just verify` after items 1–4, 6, and 8.
Run `just verify`, `just check-generated`, and `just e2e-case es8311_audio` after items 5 and 7.
