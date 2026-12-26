export BLOOD_CPU := "generic"

default:
    @just --list

check:
    blood check

test:
    blood test

lint:
    blood lint

verify: check lint test

release:
    blood build --opt 3
