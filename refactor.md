# Refactor plan: seams exposed by the ES8311 work

This plan fixes the weak points found while adding the ES8311 audio codec.
Do the items in order. Each item is small and can be checked on its own.

Rules that still apply:
- `just verify` must pass after every item.
- Do not change `README.md`.
- Keep `esp32gorge.core` pure (`caps: []`).
- Do not add IR data that no pass checks.

---

## 1. Map IR edges to DAG nodes explicitly

**Problem.** In `lower.blood`, an IR edge `from.id` is used as an index into
`comp_nodes`. This works only because every component adds one DAG node, in
order. An edge with a bad ID is silently skipped. A skipped edge does not
fail. The init order then falls back to insertion order, so a wrong schedule
can still build and run.

**Plan.**
- Add a `node_by_component: Vec<Option<u32>>` (or a map) in `lower.blood`.
- Each component arm stores its DAG node at its own component index.
- For every IR edge, look up both nodes. If either is missing, fail with
  `LowerError.UnsupportedComponent` (or a new `LowerError.EdgeTargetMissing`).
- Remove the `from_index < comp_nodes.len()` skip.
- Add a unit test in `esphal` that passes an IR edge with a bad node ID and
  expects a failure.
- Add an `InitDag` test that shows insertion order cannot hide a missing edge.

**Done when.** No silent edge skips exist. The bad-edge test fails before the
fix and passes after it.

---

## 2. Give families a registered post-resolve check

**Problem.** `validate_codec_buses` is called by name in `resolve.blood` and
only knows ES8311. `link_ws2812_edges` is another one-off call. Each new
cross-component rule means editing `resolve.blood`.

**Plan.**
- Pick one simple shape, not a trait system. For example: one `pub fn
  validate_cross(ir: SystemIR) needs { Ledger }` in a new
  `04_resolve/cross_validate.blood`. It calls family checks:
  `validate_codec_buses(ir)`, `link_ws2812_edges(mut ir)`, plus any future
  ones.
- Keep the check bodies in their own family files.
- Move the `link_ws2812_edges` call into that file too.
- Make `resolve.blood` call only `validate_cross`.
- Do not add a registry or dynamic list unless a third caller needs it.
- Add a resolver test that shows both checks still fire.

**Done when.** `resolve.blood` has one call after the section loops, and no
family-specific validation names.

---

## 3. Make the tag router data-driven or at least one table

**Problem.** Adding a device means editing an `if/else` chain in
`resolve.blood` and an arm in `lower.blood`.

**Plan.**
- Start with the resolver. Replace the device and peripheral `if/else`
  chains with one helper per section:
  `resolve_section_element(tag, el, subs, mut board, mut ir)` that routes by
  tag. Keep it as one `if/else` in one place, or use a small `match`.
  The goal is one place to add a tag, not two.
- Check that the router rejects unknown tags with the same error text as
  today, so existing tests do not change.
- Leave the `lower.blood` match as is. A list of function pointers in Blood
  adds complexity for little gain right now.
- Add a test for an unknown tag in each section.

**Done when.** Adding a device tag touches one routing function, not the main
`resolve` body. Existing error messages and tests are unchanged.

---

## 4. One shared helper for emitter local names

**Problem.** `emit_i2s` writes `__gorge_<id>` and `emit_es8311` writes the
same string itself. A rename in one emitter breaks the other only when
`cargo build` runs.

**Plan.**
- Add `fn component_local(id: str) -> str { "__gorge_${id}" }` in a shared
  esphal emitter helper file.
- Use it in `emit_i2s`, `emit_es8311`, and any other emitter that builds the
  same name.
- Add a snapshot test that fails if the two emitters disagree.
  For example, generate an I2S + ES8311 pair and assert the codec init
  contains the exact local declared by the bus init. Read the bus `let`
  statement and search for its name in the codec statement.

**Done when.** No emitter builds `__gorge_` by string join outside the helper.

---

## 5. Add a compile check for generated drivers

**Problem.** The ES8311 driver body is a raw Rust string. `just verify` only
checks text snapshots. Rust errors in the driver appear only at
`cargo build` of a generated crate.

**Plan.**
- Add a `just check-generated` target. It builds `examples/es8311_audio` and
  one blocking + one async example (or a generated blocking/async pair) with
  `cargo check` (not `--release`, to keep it fast).
- Wire it into `just verify` only if it stays under a small time limit.
  If it is slow, keep it as a separate target and run it in CI.
- Keep the snapshot tests. They catch text drift; the compile check catches
  type errors. Both are needed.
- Add a short note to `GOTCHAS.md`: driver template changes need
  `just check-generated`.

**Done when.** `just check-generated` passes on a clean tree and fails on a
deliberate type error in the ES8311 template.

---

## 6. Make the DMA handle restore panic-safe

**Problem.** `play` and `record` take `tx`, `tx_buf`, `rx`, `rx_buf` out of
`Option` fields and put them back at the end. A panic in between loses the
handle.

**Plan.**
- Limit the scope. Do not use a full RAII guard unless the code stays simple.
- At minimum, document the risk in the generated driver comment and in
  `GOTCHAS.md`.
- Better: restore the handles through a small helper struct that holds the
  taken values and puts them back on drop. Check that this compiles in both
  blocking and async modes.
- Also document the `record` limit: one buffer, 512 samples per call.

**Done when.** A panic during a transfer cannot leave the driver without its
handles, or the limit is clearly documented and tested.

---

## 7. Stabilize the E2E wait

**Problem.** The ES8311 E2E test waits for a second `es8311 playing` log
because the virtual part needs 100 ms of playback. The test depends on log
text and count.

**Plan.**
- Add a wait helper in the e2e test that polls `part codec state` until
  `playing=true` or a timeout, instead of counting log lines.
- Keep one log check for `es8311 ready`, because that shows startup.
- Do the same for any other test that counts logs.
- If the emulator part can show the level window in state instead, prefer
  that over sleeps.

**Done when.** The test passes with the example's log text changed, as long as
playback still happens.

---

## 8. Decide the multi-bus device model

**Problem.** `BusDeviceComponent` has one `bus_id`. ES8311 needed a full
special component, resolver, and emitter. A second two-bus device copies all
of it.

**Plan.**
- Do this last. Wait until a second multi-bus device is planned, or do it
  only if items 1–7 are done.
- Option A: add `control_bus_id: Option<str>` or a small `buses` list to
  `BusDeviceComponent`, and teach the device resolver to require bus kinds.
  Then move ES8311 into the normal device path.
- Option B: keep `Component.Es8311` and write a short note in `VISION.md`
  that two-bus devices are a family pattern for now.
- Pick A only if it removes code. Pick B if A grows the resolver more than it
  removes.
- Do not start this item without a written decision.

**Done when.** The code and `VISION.md` agree on one model.

---

## Order and checkpoints

1. Item 1 (edge mapping) — core safety, no user-visible change.
2. Item 2 (cross validation hook) — small, keeps tests.
3. Item 4 (local name helper) — small.
4. Item 5 (compile check) — catches late failures early.
5. Item 7 (E2E wait) — test stability.
6. Item 3 (router) — cleanup.
7. Item 6 (DMA handles) — driver robustness.
8. Item 8 (multi-bus model) — design decision, do last.

Run `just verify` after items 1–4, 6, and 8.
Run `just verify` and the ES8311 E2E case after items 5 and 7.
