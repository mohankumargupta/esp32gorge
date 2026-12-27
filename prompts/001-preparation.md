# 001 — Preparation decisions

Settled during init Q&A on 2026-12-27.

## Format

- Four sections required in fixed order: `esp32gorge`, `peripherals`, `devices`, `services` (even if empty). No components section.
- `# esp32gorge` allows only `<project>`, `<chip>`, `<runtime>` for now; console/options come later via descriptors.
- `peripherals` = bus/controller configs (i2c, spi, uart, pwm); `devices` = attached parts; `services` = system/connectivity layers.
- Old grammar rules carry over: flat self-closing elements, string-only double-quoted attributes, `====` title blocks, `//` comments only at element ends.
- GPIO pins are bare (`gpio="gpio6"`); references to declared elements keep `$` (`i2c="$i2c0"`).
- Validation fails closed on the first violation with a clear location; no output written.

## Architecture

- Generated projects are separate, self-contained output dirs; source stays `<project>.espf.txt` + `src/app.rs`.
- Default output is `./out/<project>`; `--out DIR` overrides.
- `runtime/` is the Rust crate `esp32gorge-runtime`, vendored into output as `runtime/` and referenced via `path = "runtime"`.
- Every build overwrites all known generated files (including `app.rs` copied from source); unknown extras in output are preserved.
- `app.rs` keeps the fixed two-function contract per runtime (blocking sync / embassy async).
- `versions.json` is the central pin table, emitted as exact pins.
- `chips.blood` from `esp32chiplist` is committed into core; regeneration is explicit.
- Descriptors are executable Blood: built-ins compiled into the generator; project-local `descriptors/` packages run via a subprocess request/response protocol.
- `examples-generated/` stays as historical espforge reference until regenerated for esp32gorge.
- Verification is compile-check driven; golden diffs limited to `Cargo.toml` and `generated.rs`.
- First code milestone: parser + descriptor-driven validator only. CLI beyond `build`, plus `new`/catalog/kitchensink, come later.

## Naming

- Binary/CLI `esp32gorge`; crate `esp32gorge-runtime`; metadata dir `.esp32gorge/` with manifest + source snapshot; user project source named `<project>.espf.txt`; example source files in `examples/` are always `example.espf.txt` (copied to `<project>.espf.txt` when seeded into a user's folder).

## Cleanup notes

- `examples/01.Basics/blink/src/app.rs` uses `let logger = ctx.logger;` whereas the old generated app called `ctx.logger.info(...)` directly.
