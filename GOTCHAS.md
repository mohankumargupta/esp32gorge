# Gotchas

Notes about pitfalls found while adding devices and running tests.

## Builds on Raspberry Pi 4

- Use `BLOOD_CPU=generic blood` instead of `blood`.
- Run other Blood commands through `justfile` targets (for example `just verify`, `just generate`).

## Generated Rust emitter templates

- `just verify` only checks text snapshots. After you change a driver template
  (for example `emit_es8311.blood`, `emit_onewire.blood`, `emit_ws2812.blood`,
  or `raw_drivers.blood`), run `just check-generated`. It generates blocking and
  async projects and runs `cargo check` on them.

## INA219 (I2C)

- The `ina219` 0.2.0 crate accepts addresses `0x40`–`0x4F` (`Address::from_byte`).
  The emitter builds the address with `ina219::address::Address::from_byte(N).unwrap()`.
- Default crate features include `sync`, `async`, and `paranoid`, so both
  `SyncIna219` and `AsyncIna219` are available without a Cargo feature.
- `new()` resets the device and, with `paranoid`, checks calibration, current,
  power, and voltage registers. The virtual part models that reset sequence.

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

## ES8311 Audio Codec

- ES8311 uses a dedicated family (`Component.Es8311`, `family_es8311.blood`,
  `emit_es8311.blood`), not `data/drivers.toml`, because it needs two buses
  (`$i2s0` and `$i2c0`) and optional `pa` pin.
- The I2S bus format is fixed: TDM Philips, 16-bit stereo slots
  (`Data16Channel16`, `Channels::STEREO`), signal loopback so TX and RX share
  BCLK/WS, default sample rate 16 kHz.
- ES8311 requires an exclusive I2C bus (`I2cBusConflict` otherwise), and one
  I2S bus holds only one codec (`I2sBusFull`).
- Generated driver API: `play(&[i16])` duplicates mono samples into left/right
  stereo slots; `record(&mut [i16])` extracts the left channel. `set_volume(f32)`
  uses half-dB steps where `0.0` maps to register `0xBF` (0 dB).
- `DmaTxBuf`/`DmaRxBuf` are created with `dma_tx_buffer!(2048)` /
  `dma_rx_buffer!(2048)` per codec and stored back after each transfer. Do not
  swap these for stream-buffer macros without checking static descriptor reuse.
- The virtual part `e2e/parts/es8311.wasm` reports `playing=true` only after a
  full 100 ms level window, and reports `level-dbfs=-99` before that. E2E tests
  poll `part codec state` until `playing=true` instead of counting log lines.
- `play` and `record` move the I2S TX/RX handles and DMA buffers into the
  transfer and restore them on normal and `Err` return paths. In async projects,
  never cancel or drop a `play(...).await` or `record(...).await` future
  mid-transfer (for example with `select` or a timeout): dropping it drops the
  in-flight transfer and loses the handle and buffer.
- `record(&mut [i16])` reads at most one DMA buffer per call: 512 stereo frames
  (2048 bytes).
- `part codec input set:tone-hz=880` makes its microphone emit a -12 dBFS test
  tone in place of host audio; `0` turns the tone off.
- Pin `gpio8` is a strapping pin on esp32c3 (resolver warning). Use a
  non-strapping pin such as `gpio1` for `pa` in examples.

## SSD1680 E-Paper (SPI, epdsi)

- `<ssd1680>` needs `cs`, `dc`, `rst`, and `busy` pins and a `panel` attribute.
  Supported panels are `gdem0213b74` (default, 122x250 mono), `gdey0213b74`
  (122x250 mono), `gdey0266z90` (152x296 tri-color), `gdey0266t90`
  (152x296 mono), and `waveshare29v2` (128x296 mono).
- `waveshare29v2` is the Waveshare 2.9" e-Paper Module V2 (SSD1680Z8). epdsi
  does not ship this panel, so the emitter defines `Waveshare29V2` in
  `src/drivers/ssd1680.rs`. It sends no custom LUT; full refresh relies on the
  controller OTP waveform, like GxEPD2_290_T94_V2. The Waveshare vendor demo
  uploads a host LUT at init, so check real hardware.
- The driver is blocking only (the epdsi `blocking` feature). The generated
  wrapper in `src/drivers/ssd1680.rs` does `epd.init(...)` in `new()` and keeps
  an internal `esp_hal::delay::Delay` for `refresh()`/`sleep()`.
- `write_frame` resets the full-panel window and cursor before writing. Frame
  rows are byte-aligned: 122 px panels use 16 bytes per row (4000 bytes total),
  152 px panels use 19 bytes per row.
- The virtual part `e2e/parts/ssd1680.wasm` uses CS=GPIO7, SCK=GPIO6,
  MOSI=GPIO10, DC=GPIO5, RST=GPIO4, BUSY=GPIO3. It holds BUSY low (idle). Its
  geometry follows the RAM window from `0x44`/`0x45`: a 296-row window selects
  the 128x296 Waveshare 2.9 V2, any other window the 122x250 2.13 panel.
- `part epd render` returns 4000 bytes for 122x250 or 4736 bytes for 128x296,
  in 16-byte rows. Black pixel `(x, y)` is bit `7 - (x % 8)` of byte
  `y * 16 + (x / 8)`, 1 = black.
- The 122x250 example sets black pixels `(0,0)`, `(1,0)`, and `(121,249)`.
  That gives first byte `0xC0`, last byte `0x40`, and byte sum `0x100`.
- The 128x296 example sets black pixels `(0,0)`, `(1,0)`, and `(127,295)`.
  That gives first byte `0xC0`, last byte `0x01`, and byte sum `0xC1`.

## Virtual OLED E2E (`e2e/examples/ssd1306_i2c`)

- The virtual part `e2e/parts/ssd1306.wasm` uses SCL=GPIO6 and SDA=GPIO5.
- `part oled render` returns 1024 bytes in 16-byte rows. Pixel `(x, y)`
  is bit `7 - (x % 8)` of byte `y * 16 + (x / 8)`.
- The example sets pixels `(0,0)`, `(1,0)` and `(127,63)`. That gives
  first byte `0xC0`, last byte `0x01`, and byte sum `0xC1`.
