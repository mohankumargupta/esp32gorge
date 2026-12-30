Move the Rust overlay files out of `pkg/esp32gorge/emit.blood` into `templates/rust_generated/` and have `emit()` render every `*.j2` template under that folder with `minijinja-cli` (which the repo already uses in `justfile` for `templates/*.blood.j2`), keeping `main.blocking.rs` and `main.embassy.rs` as include-only partials beside `main.rs.j2`.

---

### 1. New files in `templates/rust_generated/`

```text
templates/rust_generated/
└── src/
    ├── lib.rs.j2
    ├── context.rs.j2
    ├── platform.rs.j2
    └── bin/
        ├── main.rs.j2
        ├── main.blocking.rs
        └── main.embassy.rs
```

Using `.j2` for top-level templates and `.rs` for the `main.*.rs` partials ensures:
- `emit.blood` only emits files ending in `.j2` (stripping `.j2`), so `main.blocking.rs` and `main.embassy.rs` are **not** copied into `<source-dir>/build/src/bin/`.
- `minijinja-cli` resolves `{% include "main.blocking.rs" %}` / `{% include "main.embassy.rs" %}` relative to `main.rs.j2` and expands `{{ crate_name }}` inside the included file.

#### `templates/rust_generated/src/bin/main.rs.j2`
```jinja
{% if runtime == "embassy" %}
{% include "main.embassy.rs" %}
{% else %}
{% include "main.blocking.rs" %}
{% endif %}
```

#### `templates/rust_generated/src/bin/main.blocking.rs`
```rust
#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![allow(
    renamed_and_removed_lints,
    reason = "nightly clippy renamed `large_stack_frames` to `large_unopt_stack_frames`; the old name works on both"
)]
#![deny(clippy::large_stack_frames)]

use esp_backtrace as _;
use esp_hal::main;
use {{ crate_name }}::__esp32gorge_entry;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[main]
fn main() -> ! {
    __esp32gorge_entry()
}
```

#### `templates/rust_generated/src/bin/main.embassy.rs`
Matches `esp-generate` 2.1.0 (`esp-hal` ~1.3.0 / `esp-rtos` 0.5.0) using `embassy_executor::Spawner` and `#[esp_rtos::main]`:
```rust
#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![allow(
    renamed_and_removed_lints,
    reason = "nightly clippy renamed `large_stack_frames` to `large_unopt_stack_frames`; the old name works on both"
)]
#![deny(clippy::large_stack_frames)]

use embassy_executor::Spawner;
use esp_backtrace as _;
use {{ crate_name }}::__esp32gorge_entry;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    __esp32gorge_entry(spawner).await
}
```

#### `templates/rust_generated/src/lib.rs.j2`
```rust
#![no_std]

mod context;
mod platform;
pub mod app;

pub use context::{Context, Delay};

// Called by the generated binary entrypoint. The application talks to
// Context/Delay instead of constructing runtime pieces itself.
#[doc(hidden)]
{% if runtime == "embassy" %}
pub async fn __esp32gorge_entry(spawner: embassy_executor::Spawner) -> ! {
    platform::run(spawner).await
}
{% else %}
pub fn __esp32gorge_entry() -> ! {
    platform::run()
}
{% endif %}
```

#### `templates/rust_generated/src/context.rs.j2`
```rust
use esp_hal::delay::Delay as HalDelay;

pub struct Delay {
    inner: HalDelay,
}

impl Delay {
    pub(crate) fn new() -> Self {
        Self {
            inner: HalDelay::new(),
        }
    }

    pub fn sleep_ms(&self, ms: u32) {
        self.inner.delay_millis(ms);
    }
}

pub struct Context {
    delay: Delay,
}

impl Context {
    pub(crate) fn new() -> Self {
        Self {
            delay: Delay::new(),
        }
    }

    pub fn delay(&self) -> &Delay {
        &self.delay
    }
}
```

#### `templates/rust_generated/src/platform.rs.j2`
In `embassy` mode, starts `esp_rtos::start(timg0.timer0)` after `esp_log::init_usb!(peripherals)`:
```rust
{% if runtime == "embassy" %}
use embassy_executor::Spawner;
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;

use crate::{app, Context};

pub(crate) async fn run(spawner: Spawner) -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_log::init_usb!(peripherals);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    let _ = spawner;
    let ctx = Context::new();
    app::run(ctx).await
}
{% else %}
use esp_hal::clock::CpuClock;

use crate::{app, Context};

pub(crate) fn run() -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_log::init_usb!(peripherals);

    let ctx = Context::new();
    app::run(ctx)
}
{% endif %}
```

*(Note: when using `runtime="embassy"`, the project's `<esp-generate profile="..." />` must include `"embassy"`—e.g. `profile="default"` rather than `profile="minimal"`—and `src/app.rs` must define `pub async fn run(ctx: Context) -> !`.)*

---

### 2. Updated `pkg/esp32gorge/emit.blood`

Replace the hardcoded `render_lib` / `render_context` / `render_platform` / `render_main` functions with template walking and `minijinja-cli` rendering:

```blood
namespace esp32gorge

// Stage 3 (host side): generate a standalone Rust project with esp-generate,
// overlay templates/rust_generated rendered via minijinja-cli, and write it
// into <source-dir>/build.

pub struct EmitOutput {
    pub out_dir: str,
    pub files: Vec<str>,
}

fn esp_generate_args(
    resolved: esp32gorge.core.ResolvedESP32Project,
    stage_root: str,
) -> Vec<str> {
    let args: Vec<str> = []
    args.push("--headless")
    args.push("--skip-update-check")
    args.push("-o")
    args.push(resolved.chip.name.clone())
    for option in resolved.esp_generate_options {
        // espflash is the default runner in esp-generate 2.1.0, not a -o option.
        if option != "espflash" {
            args.push("-o")
            args.push(option.clone())
        }
    }
    args.push("-O")
    args.push(stage_root.clone())
    args.push(resolved.name.clone())
    args
}

fn rust_crate_name(package_name: str) -> str {
    package_name.replace("-", "_")
}

fn runtime_name(runtime: esp32gorge.core.RuntimeKind) -> str {
    match runtime {
        esp32gorge.core.RuntimeKind.Blocking => "blocking",
        esp32gorge.core.RuntimeKind.Embassy => "embassy",
    }
}

fn template_output_rel(rel: str) -> Option<str> {
    if rel.ends_with(".j2") {
        Option.Some(rel[0..rel.len() - 3].clone())
    } else {
        Option.None
    }
}

fn minijinja_args(
    template_path: str,
    dest_path: str,
    crate_name: str,
    runtime: str,
) -> Vec<str> {
    [
        "--autoescape",
        "none",
        "--strict",
        "--trim-blocks",
        "--lstrip-blocks",
        "-D",
        "crate_name=${crate_name}",
        "-D",
        "runtime=${runtime}",
        "-o",
        dest_path,
        template_path,
    ]
}

fn find_rust_templates_dir(source_dir: str) -> str
needs { std.sys.Fs }
fails { std.sys.IoError } {
    let candidates: Vec<str> = [
        "templates/rust_generated",
        "../templates/rust_generated",
        "../../templates/rust_generated",
        "../../../templates/rust_generated",
        std.path.join(source_dir.clone(), "../../templates/rust_generated"),
        std.path.join(source_dir, "../../../templates/rust_generated"),
    ]
    for candidate in candidates {
        if std.sys.Fs.exists(candidate)? {
            return candidate.clone()
        }
    }
    "templates/rust_generated"
}

fn push_unique_file(files: Vec<str>, rel: str) -> Vec<str> {
    let out = files
    for existing in out {
        if existing == rel {
            return out
        }
    }
    out.push(rel)
    out
}

fn write_rust_file(out_dir: str, rel: str, contents: str) -> ()
needs { std.sys.Fs }
fails { std.sys.IoError } {
    let dest = std.path.join(out_dir, rel)
    let parent = std.path.parent(dest) ?? out_dir
    std.sys.Fs.make_dir_all(parent)?
    std.sys.write_text(dest, contents)?
}

pub fn emit(
    resolved: esp32gorge.core.ResolvedESP32Project,
    source_path: str,
) -> EmitOutput
needs { std.sys.Fs, std.sys.Process }
fails { std.sys.IoError, std.sys.Nonzero, std.Malformed } {
    let source_dir = std.path.parent(source_path) ?? "."
    let out_dir = std.path.join(source_dir.clone(), "build")
    let stage_root = std.path.join(source_dir.clone(), ".esp32gorge-stage")

    if std.sys.Fs.exists(stage_root)? {
        std.sys.Fs.remove_tree(stage_root)?
    }
    std.sys.Fs.make_dir_all(stage_root)?
    defer std.sys.Fs.remove_tree(stage_root)?

    let crate_name = rust_crate_name(resolved.name.clone())
    let runtime = runtime_name(resolved.runtime)
    let args = esp_generate_args(resolved.clone(), stage_root)
    let cmd = std.sys.Command {
        args: args,
        ..std.sys.command("esp-generate")
    }
    let _ = std.sys.Process.run(cmd)?

    let generated_dir = std.path.join(stage_root, resolved.name)
    std.sys.Fs.make_dir_all(out_dir)?

    let files: Vec<str> = []
    let entries = std.fs_ops.walk_dir(generated_dir)?
    for entry in entries {
        let rel = std.path.relative(generated_dir, entry.path)
        if rel == ".git" || rel.starts_with(".git/") {
            continue
        }
        let dest = std.path.join(out_dir.clone(), rel.clone())
        if entry.is_dir {
            std.sys.Fs.make_dir_all(dest)?
        } else {
            let parent = std.path.parent(dest) ?? out_dir
            std.sys.Fs.make_dir_all(parent)?
            let bytes = std.sys.Fs.read(entry.path)?
            std.sys.Fs.write(dest, bytes)?
            files = push_unique_file(files, rel.clone())
        }
    }

    let templates_dir = find_rust_templates_dir(source_dir.clone())?
    let template_entries = std.fs_ops.walk_dir(templates_dir)?
    for entry in template_entries {
        if entry.is_dir {
            continue
        }
        let rel = std.path.relative(templates_dir, entry.path)
        let Option.Some(out_rel) = template_output_rel(rel) else {
            continue
        }
        let dest = std.path.join(out_dir.clone(), out_rel.clone())
        let parent = std.path.parent(dest) ?? out_dir
        std.sys.Fs.make_dir_all(parent)?
        let render_cmd = std.sys.Command {
            args: minijinja_args(
                entry.path,
                dest,
                crate_name.clone(),
                runtime.clone(),
            ),
            ..std.sys.command("minijinja-cli")
        }
        let _ = std.sys.Process.run(render_cmd)?
        files = push_unique_file(files, out_rel)
    }

    let app_source = std.sys.Fs.read_text("${source_dir}/src/app.rs")?
    write_rust_file(out_dir.clone(), "src/app.rs", app_source)?
    files = push_unique_file(files, "src/app.rs")

    EmitOutput { out_dir: out_dir, files: files }
}
```

---

### 3. Updated `pkg/esp32gorge/emit_tests.blood`

Since the Rust file contents now live in `templates/rust_generated/` and `blood test` runs against an isolated in-memory filesystem (`std.sys.MemFs`), update `emit_tests.blood` to test the pure emit logic (`esp_generate_args`, `rust_crate_name`, `runtime_name`, `template_output_rel`, `minijinja_args`):

```blood
namespace esp32gorge

fn sample_resolved() -> esp32gorge.core.ResolvedESP32Project {
    esp32gorge.core.ResolvedESP32Project {
        name: "minimal",
        title: ["MINIMAL EXAMPLE"],
        chip: esp32gorge.core.ChipSpec {
            name: "esp32c3",
        },
        runtime: esp32gorge.core.RuntimeKind.Blocking,
        esp_generate_profile: "minimal",
        esp_generate_options: ["unstable-hal", "log", "esp-backtrace", "espflash"],
    }
}

test "builds esp-generate arguments for the minimal profile" {
    let args = esp_generate_args(sample_resolved(), "/tmp/stage")
    assert args == [
        "--headless",
        "--skip-update-check",
        "-o",
        "esp32c3",
        "-o",
        "unstable-hal",
        "-o",
        "log",
        "-o",
        "esp-backtrace",
        "-O",
        "/tmp/stage",
        "minimal",
    ]
}

test "normalizes package names into rust crate names" {
    assert rust_crate_name("minimal") == "minimal"
    assert rust_crate_name("my-project") == "my_project"
}

test "maps runtime kind to template runtime string" {
    assert runtime_name(esp32gorge.core.RuntimeKind.Blocking) == "blocking"
    assert runtime_name(esp32gorge.core.RuntimeKind.Embassy) == "embassy"
}

test "maps .j2 templates to output paths and skips include partials" {
    assert template_output_rel("src/lib.rs.j2") == Option.Some("src/lib.rs")
    assert template_output_rel("src/context.rs.j2") == Option.Some("src/context.rs")
    assert template_output_rel("src/platform.rs.j2") == Option.Some("src/platform.rs")
    assert template_output_rel("src/bin/main.rs.j2") == Option.Some("src/bin/main.rs")
    assert template_output_rel("src/bin/main.blocking.rs") == Option.None
    assert template_output_rel("src/bin/main.embassy.rs") == Option.None
}

test "builds minijinja-cli arguments for blocking and embassy" {
    let blocking_args = minijinja_args(
        "templates/rust_generated/src/bin/main.rs.j2",
        "build/src/bin/main.rs",
        "my_project",
        "blocking",
    )
    assert blocking_args == [
        "--autoescape",
        "none",
        "--strict",
        "--trim-blocks",
        "--lstrip-blocks",
        "-D",
        "crate_name=my_project",
        "-D",
        "runtime=blocking",
        "-o",
        "build/src/bin/main.rs",
        "templates/rust_generated/src/bin/main.rs.j2",
    ]

    let embassy_args = minijinja_args(
        "templates/rust_generated/src/bin/main.rs.j2",
        "build/src/bin/main.rs",
        "my_project",
        "embassy",
    )
    assert embassy_args == [
        "--autoescape",
        "none",
        "--strict",
        "--trim-blocks",
        "--lstrip-blocks",
        "-D",
        "crate_name=my_project",
        "-D",
        "runtime=embassy",
        "-o",
        "build/src/bin/main.rs",
        "templates/rust_generated/src/bin/main.rs.j2",
    ]
}
```

---

### Verification (not run in this environment)

After applying the files above locally, verify with:
1. `just verify` (`blood check`, `blood lint`, `blood test`)
2. Quick template smoke check for both runtimes:
   ```sh
   minijinja-cli --autoescape none --strict --trim-blocks --lstrip-blocks -D crate_name=my_project -D runtime=blocking templates/rust_generated/src/bin/main.rs.j2
   minijinja-cli --autoescape none --strict --trim-blocks --lstrip-blocks -D crate_name=my_project -D runtime=embassy templates/rust_generated/src/bin/main.rs.j2
   ```
3. `just e2e` (builds the example projects with `esp32gorge` + `cargo build` and boots them in `espemu`).
