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


