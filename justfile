export BLOOD_CPU := "generic"
set no-cd

default:
    @just --list

generate:
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/templates/chips.blood.j2 {{justfile_directory()}}/data/chips.toml -o {{justfile_directory()}}/pkg/esp32gorge/core/chips.blood
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/templates/esp-generate-options.blood.j2 {{justfile_directory()}}/data/esp-generate-options.toml -o {{justfile_directory()}}/pkg/esp32gorge/core/esp-generate-options.blood
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/templates/drivers.blood.j2 {{justfile_directory()}}/data/drivers/manifest.toml -o {{justfile_directory()}}/pkg/esp32gorge/core/drivers.blood

check:
    blood check

run *ARGS:
    blood run esp32gorge.main -- {{ARGS}}

test:
    blood test

lint:
    blood lint

check-templates:
    bash {{justfile_directory()}}/scripts/check-templates.sh {{justfile_directory()}}

verify: check lint test check-templates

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


