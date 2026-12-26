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

release:
    blood build --opt 3
