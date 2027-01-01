# Gotchas

Notes about pitfalls found while adding devices and running tests.

## Builds on Raspberry Pi 4

- Use `BLOOD_CPU=generic blood` instead of `blood`.
- Run other Blood commands through `justfile` targets (for example `just verify`, `just generate`).

## SSD1306 (I2C)

- `ssd1306` 0.10.0 does not accept a generic size. The resolver accepts only
  these width/height pairs: `128x64` (default), `128x32`, `96x16`, `72x40`,
  `64x48`, `64x32`. Other pairs fail to resolve.
- Addresses are limited to `0x3C` (60, default) and `0x3D` (61).
  The emitter uses `I2CDisplayInterface::new_custom_address`.
- The display uses buffered graphics mode. Drawing calls change the RAM
  buffer only. Call `flush()` before you expect pixels on the panel.
- Rotation is fixed to `Rotate0` in the generated init code.
- Async dependency conflict: `ssd1306` 0.10.0 pins
  `maybe-async-cfg =0.2.4`, while async `tmp1x2` and `embedded-ads111x`
  need `^0.2.5`. Do not put async `ssd1306` and async `tmp102`/`ads1115`
  on the same board until one of these crates relaxes its pin.
  Async `ssd1306` works with async `bq27220`.
- Do not downgrade to `ssd1306` 0.9.0 to work around that conflict:
  its async feature fails to compile under `maybe-async-cfg` 0.2.5.

## ILI9341 (SPI, mipidsi)

- `mipidsi` expects an `SpiDevice`. For an exclusive SPI bus the emitter
  wraps the bus in `embedded_hal_bus::spi::ExclusiveDevice` with
  `new_no_delay`. For a shared bus it uses `RefCellDevice` with a delay.
- The display needs a 512-byte `StaticCell` buffer and a DC pin.
  `rst` is optional; without it the type uses `mipidsi::NoResetPin`.

## Virtual OLED E2E (`e2e/examples/ssd1306_i2c`)

- The virtual part `e2e/parts/ssd1306.wasm` uses SCL=GPIO6 and SDA=GPIO5.
- `part oled render` returns 1024 bytes in 16-byte rows. Pixel `(x, y)`
  is bit `7 - (x % 8)` of byte `y * 16 + (x / 8)`.
- The example sets pixels `(0,0)`, `(1,0)` and `(127,63)`. That gives
  first byte `0xC0`, last byte `0x01`, and byte sum `0xC1`.
