# ESP32GORGE templates

Jinja/MiniJinja templates used by Stage 3 emit through `minijinja-cli`.

## Layout

- `blocking/` — templates for `runtime="blocking"` projects.
- `embassy/` — reserved for embassy runtime templates (not started yet).
- `context/minimal.json` — fixture for the committed minimal example. It mirrors
  the JSON shape produced from `ResolvedESP32Project`:

```json
{
  "name": "minimal",
  "title": ["MINIMAL EXAMPLE"],
  "chip": {
    "name": "esp32c3",
    "arch": "riscv",
    "target": "riscv32imc-unknown-none-elf"
  },
  "runtime": "blocking",
  "cargo_config_flags": ["-C", "force-frame-pointers"],
  "versions": { "esphal": "1.3.0" }
}
```

`name`, `title`, `chip`, `runtime`, and `cargo_config_flags` come from
`ResolvedESP32Project` (via `std.json.encode`). `versions` is the pin table from
`versions.json`.

## Template mapping

Each `templates/blocking/<path>.j2` renders to `<output>/<path>`. The `.j2`
suffix is stripped.

Non-template output handled by Stage 3 code, not MiniJinja:

- `src/app.rs` — copied untouched from the source project.
- `runtime/` — vendored `esp32gorge-runtime` crate.
- `.esp32gorge/source.espf.txt` — source snapshot.
- `.esp32gorge/manifest.json` — generated file list/hashes.

## Preview

```sh
just minimal
```

This runs the Blood pipeline (`esp32gorge.minimal.main`): parse
`examples/01.Basics/minimal/example.espf.txt`, resolve it, then emit all
blocking templates with the resolved context plus `versions.json` into
`out/minimal`. `templates/context/minimal.json` is kept as a fixture showing
the same context shape.
