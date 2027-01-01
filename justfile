export BLOOD_CPU := "generic"
set no-cd

default:
    @just --list

generate:
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/templates/chips.blood.j2 {{justfile_directory()}}/data/chips.toml -o {{justfile_directory()}}/pkg/esp32gorge.core/chips.blood
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/templates/esp-generate-options.blood.j2 {{justfile_directory()}}/data/esp-generate-options.toml -o {{justfile_directory()}}/pkg/esp32gorge.core/esp-generate-options.blood
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/templates/drivers_core.blood.j2 {{justfile_directory()}}/data/drivers.toml -o {{justfile_directory()}}/pkg/esp32gorge.core/drivers_core.blood
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/templates/esphal_targets.blood.j2 {{justfile_directory()}}/data/esphal_targets.toml -o {{justfile_directory()}}/pkg/esp32gorge.backend.esphal/targets.blood
    minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks {{justfile_directory()}}/templates/drivers_esphal.blood.j2 {{justfile_directory()}}/data/drivers.toml -o {{justfile_directory()}}/pkg/esp32gorge.backend.esphal/drivers_esphal.blood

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
    check_gen templates/chips.blood.j2 data/chips.toml pkg/esp32gorge.core/chips.blood || status=1; \
    check_gen templates/esp-generate-options.blood.j2 data/esp-generate-options.toml pkg/esp32gorge.core/esp-generate-options.blood || status=1; \
    check_gen templates/drivers_core.blood.j2 data/drivers.toml pkg/esp32gorge.core/drivers_core.blood || status=1; \
    check_gen templates/esphal_targets.blood.j2 data/esphal_targets.toml pkg/esp32gorge.backend.esphal/targets.blood || status=1; \
    check_gen templates/drivers_esphal.blood.j2 data/drivers.toml pkg/esp32gorge.backend.esphal/drivers_esphal.blood || status=1; \
    rm -rf "$tmp"; exit $status

check:
    blood check

run *ARGS:
    blood run esp32gorge.cli.main -- {{ARGS}}

test:
    blood test

lint:
    blood lint

verify: check lint test generate-check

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


