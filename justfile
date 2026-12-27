export BLOOD_CPU := "generic"
set no-cd

default:
    @just --list

check:
    blood check

run:
    blood run

#[no_cd]
test:
    blood test

lint:
    blood lint

pkg *ARGS:
    blood pkg {{ARGS}}

verify: check lint test

chips:
    blood run esp32chiplist.main
    sed 's/^namespace esp32chiplist.chips$/namespace esp32gorge.core/' tools/esp32chiplist/out/chips.blood > core/chips.blood

render-minimal:
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf out/minimal
    mkdir -p out/minimal
    while IFS= read -r template; do
        rel="${template#templates/blocking/}"
        dest="out/minimal/${rel%.j2}"
        mkdir -p "$(dirname "$dest")"
        minijinja-cli --strict --autoescape none "$template" templates/context/minimal.json > "$dest"
    done < <(find templates/blocking -type f -name '*.j2' | sort)
    echo "rendered out/minimal"

release:
    blood build --opt 3
