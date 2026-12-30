export BLOOD_CPU := "generic"
set no-cd

default:
    @just --list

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


