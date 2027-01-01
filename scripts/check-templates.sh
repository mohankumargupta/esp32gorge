#!/usr/bin/env bash
# Fast Stage 3/4 check: render the Rust templates with fixtures, compare against
# saved golden files, verify unknown drivers fail rendering, and verify the
# generated Blood catalogs match data/*.toml.
set -uo pipefail

root="${1:-}"
update="${2:-}"
if [ -z "$root" ]; then
  echo "usage: $0 <repo-root> [--update]" >&2
  exit 2
fi

fixtures="$root/templates/fixtures"
expected="$fixtures/expected"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
status=0

render() {
  local runtime="$1" template="$2" out="$3"
  minijinja-cli --autoescape none --strict --trim-blocks --lstrip-blocks \
    "$template" "$fixtures/$runtime.json" -o "$out"
}

for runtime in blocking embassy; do
  mkdir -p "$tmp/$runtime/src/bin"
  for pair in \
    "src/context.rs.j2:src/context.rs" \
    "src/platform.rs.j2:src/platform.rs" \
    "src/bin/main.rs.j2:src/bin/main.rs"; do
    src="${pair%%:*}"
    dst="${pair##*:}"
    if ! render "$runtime" "$root/templates/rust_generated/$src" "$tmp/$runtime/$dst"; then
      echo "FAIL: template render failed: $runtime $src"
      status=1
      continue
    fi
    if [ "$update" = "--update" ]; then
      mkdir -p "$expected/$runtime/$(dirname "$dst")"
      cp "$tmp/$runtime/$dst" "$expected/$runtime/$dst"
    elif ! diff -u "$expected/$runtime/$dst" "$tmp/$runtime/$dst"; then
      echo "FAIL: golden mismatch: $runtime $dst (run: bash scripts/check-templates.sh . --update)"
      status=1
    fi
  done
done

# An unknown driver must fail template rendering, never silently emit tmp1x2.
for template in src/context.rs.j2 src/platform.rs.j2; do
  if minijinja-cli --autoescape none --strict --trim-blocks --lstrip-blocks \
      "$root/templates/rust_generated/$template" "$fixtures/unknown_driver.json" \
      -o "$tmp/unknown.rs" 2>"$tmp/err.txt"; then
    echo "FAIL: unknown driver rendered without error by $template"
    status=1
  fi
done

# Generated Blood catalogs must match data/*.toml.
check_generated() {
  local template="$1" data="$2" committed="$3"
  if ! minijinja-cli --format toml --autoescape none --strict --trim-blocks --lstrip-blocks \
      "$root/$template" "$root/$data" -o "$tmp/gen.blood"; then
    echo "FAIL: cannot render $template"
    status=1
    return
  fi
  if ! diff -u "$root/$committed" "$tmp/gen.blood"; then
    echo "FAIL: $committed is stale; run 'just generate'"
    status=1
  fi
}
check_generated templates/chips.blood.j2 data/chips.toml pkg/esp32gorge.core/chips.blood
check_generated templates/esp-generate-options.blood.j2 data/esp-generate-options.toml pkg/esp32gorge.core/esp-generate-options.blood
check_generated templates/drivers.blood.j2 data/drivers/manifest.toml pkg/esp32gorge.core/drivers.blood
check_generated templates/drivers_core.blood.j2 data/drivers_core.toml pkg/esp32gorge.core/drivers_core.blood
check_generated templates/esphal_targets.blood.j2 data/esphal_targets.toml pkg/esp32gorge.backend.esphal/targets.blood
check_generated templates/drivers_esphal.blood.j2 data/drivers_esphal.toml pkg/esp32gorge.backend.esphal/drivers_esphal.blood

exit $status
