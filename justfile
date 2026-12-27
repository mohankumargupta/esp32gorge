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

minimal:
    blood run esp32gorge.minimal.main

release:
    blood build --opt 3
