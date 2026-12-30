export BLOOD_CPU := "generic"
set no-cd

default:
    @just --list

generate:
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/templates/chips.blood.j2 {{justfile_directory()}}/data/chips.toml -o {{justfile_directory()}}/pkg/esp32gorge/core/chips.blood
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/templates/esp-generate-options.blood.j2 {{justfile_directory()}}/data/esp-generate-options.toml -o {{justfile_directory()}}/pkg/esp32gorge/core/esp-generate-options.blood

check:
    blood check

run *ARGS:
    blood run esp32gorge.main -- {{ARGS}}

test:
    blood test

lint:
    blood lint

verify: check lint test

pkg *ARGS:
    blood pkg {{ARGS}}

build-minimal: generate
    just run build prompts/m1/minimal/minimal.espf.txt
    cd prompts/m1/minimal/build && cargo build
    cd prompts/m1/minimal/build && espflash save-image --chip esp32c3 --merge target/riscv32imc-unknown-none-elf/debug/minimal espemu_image.bin

e2e-venv:
    @if [ ! -x .venv/bin/pytest ]; then \
        uv venv .venv --python python3; \
        uv pip install --python .venv/bin/python \
            -e junk/pytest-embedded/pytest-embedded \
            -e junk/pytest-embedded/pytest-embedded-espemu \
            esptool; \
    fi

e2e: e2e-venv build-minimal
    .venv/bin/pytest e2e


