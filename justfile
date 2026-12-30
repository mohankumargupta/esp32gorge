export BLOOD_CPU := "generic"
set no-cd

default:
    @just --list

check:
    blood check

run:
    blood run

test:
    blood test

lint:
    blood lint

pkg *ARGS:
    blood pkg {{ARGS}}


