export BLOOD_CPU := "generic"
set no-cd

default:
    @just --list

generate:
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/codegen/chips.blood.j2 {{justfile_directory()}}/data/chips.toml -o {{justfile_directory()}}/pkg/esp32gorge.core/02_catalog/chips.blood
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/codegen/drivers_core.blood.j2 {{justfile_directory()}}/data/drivers.toml -o {{justfile_directory()}}/pkg/esp32gorge.core/02_catalog/drivers_core.blood
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/codegen/esphal_targets.blood.j2 {{justfile_directory()}}/data/esphal_targets.toml -o {{justfile_directory()}}/pkg/esp32gorge.backend.esphal/01_catalog/targets.blood
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/codegen/drivers_esphal.blood.j2 {{justfile_directory()}}/data/drivers.toml -o {{justfile_directory()}}/pkg/esp32gorge.backend.esphal/01_catalog/drivers_esphal.blood

generate-check:
    @tmp="$(mktemp -d)"; status=0; \
    check_gen() { \
        if ! minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks "{{justfile_directory()}}/$1" "{{justfile_directory()}}/$2" -o "$tmp/gen.blood"; then \
            echo "FAIL: cannot render $1"; return 1; \
        fi; \
        if ! diff -u "{{justfile_directory()}}/$3" "$tmp/gen.blood"; then \
            echo "FAIL: $3 is stale; run 'just generate'"; return 1; \
        fi; \
    }; \
    check_gen codegen/chips.blood.j2 data/chips.toml pkg/esp32gorge.core/02_catalog/chips.blood || status=1; \
    check_gen codegen/drivers_core.blood.j2 data/drivers.toml pkg/esp32gorge.core/02_catalog/drivers_core.blood || status=1; \
    check_gen codegen/esphal_targets.blood.j2 data/esphal_targets.toml pkg/esp32gorge.backend.esphal/01_catalog/targets.blood || status=1; \
    check_gen codegen/drivers_esphal.blood.j2 data/drivers.toml pkg/esp32gorge.backend.esphal/01_catalog/drivers_esphal.blood || status=1; \
    rm -rf "$tmp"; exit $status

check:
    blood check

run *ARGS:
    blood run esp32gorge.cli.main -- {{ARGS}}

test:
    ESP32GORGE_REPO_ROOT="{{justfile_directory()}}" blood test

lint:
    blood lint

verify: check lint test generate-check

check-generated:
    @set -e; \
    for espf in examples/es8311_audio/es8311_audio.espf.txt examples/tmp123_spi/tmp123_spi.espf.txt examples/tmp123_spi_async/tmp123_spi_async.espf.txt examples/ina219_i2c/ina219_i2c.espf.txt examples/ssd1680_spi/ssd1680_spi.espf.txt examples/ssd1680_ws29_spi/ssd1680_ws29_spi.espf.txt; do \
        echo "check-generated: $espf"; \
        blood run esp32gorge.cli.main -- build "$espf"; \
        (cd "$(dirname "$espf")/build" && cargo check); \
    done; \
    tmp="$(mktemp -d)"; \
    trap 'rm -rf "$tmp"' EXIT; \
    mkdir -p "$tmp/src"; \
    printf '%s\n' \
        '# esp32gorge' \
        '<project name="es8311_async_check" chip="esp32c3" runtime="async" />' \
        '<console output="uart" />' \
        '# peripherals' \
        '<i2c id="i2c0" sda="gpio6" scl="gpio7" frequency="400kHz" />' \
        '<i2s id="i2s0" bclk="gpio4" ws="gpio5" dout="gpio10" din="gpio3" sample_rate="16kHz" />' \
        '# devices' \
        '<es8311 id="codec" bus="$i2s0" i2c="$i2c0" address="0x18" pa="gpio1" />' \
        '# services' \
        > "$tmp/es8311_async_check.espf.txt"; \
    printf '%s\n' \
        'use crate::Context;' \
        '' \
        'pub async fn run(mut ctx: Context) -> ! {' \
        '    let block = [0i16; 16];' \
        '    let mut recorded = [0i16; 16];' \
        '    let _ = ctx.codec.play(&block).await;' \
        '    let _ = ctx.codec.record(&mut recorded).await;' \
        '    let _ = ctx.codec.set_volume(0.0).await;' \
        '    let _ = ctx.codec.mute(false).await;' \
        '    ctx.codec.set_amplifier(true);' \
        '    loop {' \
        '        ctx.delay.sleep_ms(1000).await;' \
        '    }' \
        '}' \
        > "$tmp/src/app.rs"; \
    echo "check-generated: async es8311"; \
    blood run esp32gorge.cli.main -- build "$tmp/es8311_async_check.espf.txt"; \
    (cd "$tmp/build" && cargo check); \
    mkdir -p "$tmp/ina219/src"; \
    printf '%s\n' \
        '# esp32gorge' \
        '<project name="ina219_async_check" chip="esp32c3" runtime="async" />' \
        '<console output="uart" />' \
        '# peripherals' \
        '<i2c id="i2c0" sda="gpio6" scl="gpio7" frequency="400kHz" />' \
        '# devices' \
        '<ina219 id="monitor" bus="$i2c0" address="0x40" />' \
        '# services' \
        > "$tmp/ina219/ina219_async_check.espf.txt"; \
    printf '%s\n' \
        'use crate::Context;' \
        '' \
        'pub async fn run(mut ctx: Context) -> ! {' \
        '    loop {' \
        '        let _ = ctx.monitor.bus_voltage().await;' \
        '        let _ = ctx.monitor.shunt_voltage().await;' \
        '        ctx.delay.sleep_ms(1000).await;' \
        '    }' \
        '}' \
        > "$tmp/ina219/src/app.rs"; \
    echo "check-generated: async ina219"; \
    blood run esp32gorge.cli.main -- build "$tmp/ina219/ina219_async_check.espf.txt"; \
    (cd "$tmp/ina219/build" && cargo check)

pkg *ARGS:
    blood pkg {{ARGS}}

e2e-venv:
    @if [ ! -x .venv/bin/pytest ]; then \
        uv venv .venv --python python3; \
        uv pip install --python .venv/bin/python \
            -e junk/pytest-embedded/pytest-embedded \
            -e junk/pytest-embedded/pytest-embedded-espemu \
            esptool; \
    fi

e2e: generate e2e-venv
    .venv/bin/pytest e2e

e2e-example example: e2e-venv
    .venv/bin/pytest e2e/test_examples.py -k {{example}}

e2e-case case: e2e-venv
    .venv/bin/pytest e2e/examples/{{case}}


