# The ESPF File Format

An `.espf.txt` file is a small, line-oriented declarative document that describes
the hardware a project uses, its system policies, and the software services it
runs. It is *not* XML or YAML: it combines Markdown-style `#` section headers
with XML-style self-closing tags.

ESPF is strictly declarative. It never contains executable application code;
application behavior belongs in `src/app.rs` (see [`../VISION.md`](../VISION.md)).

## Examples

### Minimal runnable example

```xml
====================
MINIMAL EXAMPLE
====================

# esp32gorge
  <project name="minimal"
           chip="esp32c3"
           runtime="blocking" />

# peripherals

# devices

# services
```

### Full hardware example

```xml
====================
SENSOR STATION EXAMPLE
====================

# esp32gorge
  <project name="sensor_station"
           chip="esp32c3"
           runtime="blocking" />
  <console output="uart" />
  <logger format="log" />
  <memory alloc="false" />

# peripherals
  <i2c id="i2c0" sda="gpio6" scl="gpio7" frequency="400kHz" />
  <ledc id="ledc0" frequency="1kHz" duty_bits="8" />

# devices
  <led id="status" gpio="gpio4" /> // optional trailing comment
  <pwm id="backlight" timer="$ledc0" gpio="gpio5" channel="0" duty="25" />
  <sht31 id="env" bus="$i2c0" address="0x44" />

# services
```

Every file requires all four sections. A section may be empty, but its `#` header
must be present.

---

## 1. Document Syntax (Stage 1 — Implemented)

Stage 1 (`pkg/esp32gorge.core/01_syntax/espf.blood`) parses raw document syntax
into `RawESP32Project`. Everything in this section is implemented and enforced.

### Sections

A section header is a line containing `#`, optional horizontal whitespace
(` ` or `\t`), and one section name:

```text
#esp32gorge
# peripherals
#   devices
# services      // <- not allowed (E0102): nothing may follow the name
```

- A section name begins with an ASCII letter or `_`, followed by ASCII letters,
  digits, or `_` (`-` is not permitted in section names).
- The four valid sections are `esp32gorge`, `peripherals`, `devices`, and
  `services`. Their order is free, but each must appear **exactly once**:
  - Missing section → `E0104` (`MissingSection`)
  - Repeated section → `E0103` (`DuplicateSection`)
  - Any other section name (such as `# components`) → `E0105` (`UnknownSection`)
- Everything after a section header, up to the next header or end of file,
  belongs to that section.

| Section | Purpose |
|---|---|
| `# esp32gorge` | Project identity, execution model, console/diagnostic policies, and memory/HAL guarantees. |
| `# peripherals` | On-chip hardware blocks and radios: `<i2c>`, `<spi>`, `<uart>`, `<i2s>`, `<onewire>`, `<ledc>`, and `<wifi>`. Individual pins are not peripherals: declare pins with `gpioN` names on attributes in `# peripherals` and `# devices`, never as bare numbers. |
| `# devices` | GPIO devices (`<led>`, `<button>`, raw `<gpio>`), PWM (`<pwm>`), ADC (`<adc>`), addressable LEDs (`<ws2812>`), 1-Wire sensors (`<ds18b20>`), audio codecs (`<es8311>`), and bus devices from `data/drivers.toml`. |
| `# services` | Higher-level software built atop devices/radios: `<ntp>` (an SNTP client over the Wi-Fi stack). |

### Elements

An element is a self-closing tag and must stand on its own line(s) (leading
indentation is ignored):

```xml
  <spi id="spi2" sclk="gpio8" mosi="gpio7" mode="0" frequency="4000kHz" />
```

- Blank lines between elements are ignored.
- An element must end with `/>`. End tags (`</led>`), nested tags, and text
  bodies are rejected (`E0101`).
- Attributes may span multiple lines inside the same tag:

  ```xml
  <wifi id="wifi"
      network1.ssid="boo" network1.password="123"
      network2.ssid="moo" network2.password="" />
  ```

- After `/>`, only spaces/tabs, a newline, or an inline `//` comment may follow
  on that line. Any other trailing text is a syntax error (`E0101`).
- Tag names begin with an ASCII letter or `_`, followed by ASCII letters,
  digits, `_`, or `-`.

### Attributes

An attribute is `key="value"`, or `key+="value"` for a list entry. Attribute
keys are one or more name segments joined by `.`. The `=` or `+=` operator must
immediately follow the key, and the value must be enclosed in double quotes:

```xml
<uart id="uart1" tx="gpio20" rx="gpio21" baud_rate="9600" />
<wifi id="radio"
      net.ssid="env:WIFI_SSID"
      net.pass="env:WIFI_PASS" />
```

- Every segment of `attr_key` begins with an ASCII letter or `_`, followed by
  ASCII letters, digits, `_`, or `-`.
- Attribute values are raw text between `"` and `"`:
  - A value cannot span lines (`E0101`), and the next `"` always terminates it.
  - **No escape sequences:** `\"` is a literal backslash followed by the end
    of the value, and `&quot;` is literal text. A value cannot contain `"`.
  - Single quotes (`'`), backslashes, `$`, `//`, `#`, `>`, and `=` are ordinary
    characters inside quotes.
  - `//` inside a quoted value is literal text, not a comment.
- Stage 1 preserves all attributes as strings plus `is_list: bool` (`=` vs `+=`).
  Type interpretation, duplicate/conflict checks, and schema validation happen
  in Stage 2.

### Comments & Section Titles

A **block comment** is delimited by lines of `=`:

```text
====================
NTP CLIENT EXAMPLE

Connects to Wi-Fi, then synchronises the clock.
====================
```

- **Opening line:** after optional indentation, starts with `=`. Any non-`=`
  text after the leading `=`s (trimmed of surrounding spaces/tabs) is captured
  as a title line.
- **Body lines:** all subsequent lines up to the closing line (blank lines
  allowed). An unterminated block comment runs to EOF and is accepted.
- **Closing line:** begins in **column 1** and contains only `=` characters
  (optional trailing spaces/tabs allowed).
- **Title attachment:** a block comment immediately preceding a `# section`
  header (with no element in between) attaches its captured lines to that
  section's `title`. Block comments placed between elements, between a header
  and its first element, or after the last element are treated as trivia and
  discarded.

An **inline comment** starts with `//` and is valid **only** after an element's
closing `/>`:

```xml
  <spi id="spi2" sclk="gpio6" mosi="gpio7" /> // displays generally omit miso
```

`//` on a `# section` header (`E0102`), inside an attribute value (literal text),
or on its own line inside a section (`E0101`) is **not** a comment.

### Grammar

This EBNF matches Stage 1 (`pkg/esp32gorge.core/01_syntax/espf.blood`):

```ebnf
document        = { trivia | section } ;
trivia          = blank_line | comment_block ;

section         = section_header , line_end , { trivia | element } ;
section_header  = "#" , hspace , section_name ;

element         = hspace , "<" , element_name ,
                  { whitespace , attribute } ,
                  [ whitespace ] , "/>" ,
                  [ hspace , inline_comment ] ,
                  line_end ;
element_name    = name ;

attribute       = attr_key , ( "=" | "+=" ) , string ;
attr_key        = name , { "." , name } ;
string          = '"' , { any_char - ( '"' | newline ) } , '"' ;

comment_block   = hspace , "=" , { any_char - newline } , line_end ,
                  { comment_line } ,
                  "=" , { "=" } , line_end ;
comment_line    = { any_char - newline } , line_end ;

inline_comment  = "//" , { any_char - newline } ;

section_name    = name_start , { name_start | digit } ;
name            = name_start , { name_start | digit | "-" } ;
name_start      = ascii_letter | "_" ;

whitespace      = hspace | newline ;        (* separates attributes *)
blank_line      = hspace , newline ;
hspace          = { " " | "\t" } ;
line_end        = hspace , ( newline | end_of_file ) ;
newline         = "\r\n" | "\n" | "\r" ;
end_of_file     = ? end of input ? ;
any_char        = ? any UTF-8 character except the excluded ones ? ;
```

`<led/>`, `<led />`, and files without a trailing newline are all accepted.

---

## 2. Schema & Semantics (Stage 2 — Implemented)

Stage 2 (`pkg/esp32gorge.core/04_resolve/resolve.blood`) interprets
`RawESP32Project` into validated intermediate form (`SystemIR`). A central tag
router dispatches each section element to its hardware-family resolver.

### 2.1 Attribute Shapes & Element IDs

Every element's attribute list is validated before tag-specific resolution:

| Written as | Meaning | Example |
|---|---|---|
| `key="v"` | scalar string | `gpio="gpio18"` |
| `key+="v"` | array element | `servers+="0.pool.ntp.org"` |
| `a.b="v"` | nested object `{ a: { b: "v" } }` | `network1.ssid="boo"` |

- An array must use `+=` on every entry, including the first; `=` and `+=`
  cannot be mixed at the same key path.
- A scalar key may appear at most once per element; repeating a `+=` key appends.
- A key path cannot be both a scalar/list entry and a nested object
  (`a="1"` + `a.b="2"`).
- Keys are case-sensitive.

Element IDs and `$id` references:

- Any element may declare `id="..."`; IDs must be Rust-safe identifiers, must
  not be Rust keywords or start with `__gorge`, and must be unique across all
  sections.
- Attribute values beginning with `$` are references (`$id`). Every reference
  must name an element ID declared in the document.
- Physical silicon resources are linear singletons: claiming the same GPIO pin
  or peripheral block more than once fails in Stage 2.

### 2.2 System Policies (`# esp32gorge`)

#### `<project>` *(required, at most one)*
- `name` *(required)* — crate/package-safe identifier: non-empty ASCII letters,
  digits, `_`, and `-`; starts with a letter.
- `chip` *(required)* — must match an entry in [`data/chips.toml`](../data/chips.toml).
- `runtime` *(required)* — `"blocking"` or `"async"` (`"embassy"` is accepted
  as a compatibility alias for `"async"`).

#### `<console>` *(optional, at most one; defaults to `usb-serial-jtag`)*
- `output` *(required if tag is present)* — `"uart"` or `"usb-serial-jtag"`.

#### `<logger>` *(optional)*
- `format` *(required)* — `"log"`, `"defmt"`, or `"none"` (default `"log"`).

#### `<panic>` *(optional)*
- `handler` *(required)* — `"backtrace"`, `"rtt"`, or `"halt"` (default `"backtrace"`).

#### `<memory>` *(optional)*
- `alloc` *(required)* — `"true"` or `"false"` (default `"false"`).
- `psram` *(optional)* — `"true"` or `"false"` (default `"false"`). Adds external PSRAM to the heap at startup. Requires `alloc="true"` and a PSRAM-capable chip such as `esp32s3`.
- `psram_size` *(optional)* — `"2MB"`, `"4MB"`, `"8MB"`, or `"16MB"`. Default is auto-detect. Requires `psram="true"`.
- `psram_mode` *(optional)* — `"auto"`, `"quad"`, or `"octal"`. Default is `"auto"`. Requires `psram="true"`.

PSRAM projects must be built in release mode, as required by `esp-hal`. PSRAM is
slower than internal RAM; do not use it for `Atomic*` types on ESP32, ESP32-S2,
or ESP32-S3.

#### `<hal>` *(optional)*
- `unstable` *(required)* — `"true"` or `"false"` (default `"true"`).

### 2.3 GPIO Pin Naming Rules (Hard Rules)

These rules are enforced in Stage 2 for every section, and each has a test in
`resolve_tests.blood`:

- **No `<gpio>` elements in `# peripherals`.** Pins are not peripherals. A
  `<gpio>` element in `# peripherals` is rejected with `UnknownTag`. The raw
  `<gpio>` escape hatch lives in `# devices` instead.
- **Every pin attribute is written `gpioN`, for example `gpio6`.** A bare
  number such as `gpio="6"` is rejected with `InvalidValue`.
- **There is no `pin` attribute.** `pin` is a property of the board, not of the
  chip. `pin="N"` is rejected as an unknown attribute.
- **GPIO names are checked against the chip catalog.** `gpioN` must exist on
  the target chip (see `data/chips.toml`, `esp32c3`, `esp32c6`, and `esp32s3` today), or
  Stage 2 fails with the pin number and chip name. Pins reserved for integrated
  SPI flash or PSRAM are rejected too.
- Pins are linear singletons: claiming the same `gpioN` twice fails Stage 2
  with both owner IDs in the diagnostic.

### 2.4 Buses (`# peripherals`): `<i2c>`, `<spi>`, `<uart>`, `<i2s>`

Buses claim their pins linearly and claim their silicon block (`I2C0`, `SPI2`,
`UART1`, `I2S0`). The `id` names the hardware instance: `i2c0` -> `I2C0`,
`spi2` -> `SPI2`, `uart1` -> `UART1`, `i2s0` -> `I2S0`.

- `<i2c id="i2c0" sda="gpio6" scl="gpio7" frequency="400kHz" />` — `id`, `sda`, `scl`, `frequency` are required.
- `<spi id="spi2" sclk="gpio6" mosi="gpio7" miso="gpio8" mode="0" frequency="4MHz" />` — `id`, `sclk`, `mosi`, `mode` (`0`–`3`), and `frequency` are required; `miso` is optional.
- `<uart id="uart1" tx="gpio20" rx="gpio21" baud_rate="9600" />` — `id`, `tx`, `rx`, and `baud_rate` are required.
- `<i2s id="i2s0" bclk="gpio4" ws="gpio5" dout="gpio10" din="gpio3" sample_rate="16kHz" />` — `id`, `bclk`, `ws`, and `dout` are required; `din`, `mclk`, and `sample_rate` (default `16kHz`) are optional. An I2S bus claims one DMA channel and holds only one codec.
- Frequencies accept `Hz`, `kHz`, or `MHz` suffixes. Pin attributes follow the same `gpioN` rules.
- Two buses cannot claim the same pin or the same hardware peripheral block.
- A bus instance must exist on the target chip. For example, `i2c1` on
  `esp32c3` fails Stage 2 because that chip has only one I2C block.
- A bus with zero devices still owns its peripheral block exclusively.
- A bus with one device is owned exclusively; a bus with two or more devices is shared. The backend lowers shared I2C buses to `embedded-hal-bus` (`RefCellDevice`) for blocking or `embassy-embedded-hal` (`Mutex` + `I2cDevice`) for async. Shared SPI buses use the same wrappers with `RefCellDevice` or `SpiDevice` and a chip-select pin per device. A UART bus holds only one device; a second device on the same UART fails Stage 2.

### 2.5 PWM (`# peripherals` `<ledc>`, `# devices` `<pwm>`)

- `<ledc id="ledc0" frequency="1kHz" duty_bits="8" />` declares an LEDC timer.
  `id` and `frequency` are required; `duty_bits` is optional (`1`–`14`,
  default `8`).
- `<pwm id="led" timer="$ledc0" gpio="gpio4" channel="0" duty="25" />` binds a
  PWM channel to a timer. `id`, `timer` (`$id` reference), `gpio` (output pin),
  and `channel` are required; `duty` is optional (`0`–`100`, default `0`).
- The LEDC block is split into shared timers and exclusive channels; each
  channel owns its own output pin and channel number. A channel links to its
  timer with a dependency edge so timers initialize first.
- The device is exposed on `Context` as the field `ctx.<id>` of type `Pwm`.
  `set_duty(percent)` accepts `0`–`100` and returns `Result<(), PwmError>` with
  a project-local error type, so application code does not import esp-hal
  traits.
- The chip catalog bounds the number of LEDC timers and channels.

### 2.6 ADC (`# devices` `<adc>`)

- `<adc id="light" gpio="gpio4" />` — `id` and `gpio` are required.
- The pin must expose an ADC1 or ADC2 channel on the target chip.
- Only one ADC channel per ADC unit is supported; a second channel on the same
  unit fails with `PeripheralConflict`.
- ADC2 conflicts with Wi-Fi on silicon that exposes it; the resolver rejects
  that combination with `Adc2WifiConflict`.
- The device is exposed on `Context` as the field `ctx.<id>` with a `read()`
  method for both blocking and async runtimes.

### 2.7 Addressable LEDs (`# devices` `<ws2812>`)

- `<ws2812 id="strip" gpio="gpio8" length="8" />` — `id`, `gpio` (output pin),
  and `length` (`1`–`256`) are required.
- Each strip claims an RMT transmit channel and owns its pin. The generated
  driver emits a wrapper with `set_pixel`, `clear`, `pixels`, and `show`.

### 2.8 1-Wire and DS18B20 (`# peripherals` `<onewire>`, `# devices` `<ds18b20>`)

- `<onewire id="ow0" gpio="gpio4" />` declares a 1-Wire bus on one
  input/output-capable pin. `id` and `gpio` are required. The pin is configured
  open-drain with its pull-up enabled; the bus claims no on-chip peripheral
  block, so several DS18B20 sensors can share it.
- `<ds18b20 id="room" bus="$ow0" />` binds a DS18B20 sensor to a declared
  `<onewire>` bus. `id` and `bus` (`$id` reference) are required.
- Sensors on the same bus are numbered in declaration order and matched to
  addresses found by a Search ROM at startup. If fewer sensors are found than
  declared, initialization panics.
- The device is exposed on `Context` as the field `ctx.<id>` with `read_data()`
  and `read_temperature()` (`f32` degrees Celsius), using the `ds18b20` and
  `one-wire-bus` crates. Both methods return a per-device `Result` error type.
  Conversion waits are blocking (`Delay`) in blocking projects and use an
  `embassy-time` timer in async projects; the short 1-Wire bit slots remain a
  critical-section exchange.

### 2.9 Wi-Fi (`# peripherals` `<wifi>`)

- `<wifi id="radio" net.ssid="env:WIFI_SSID" net.pass="env:WIFI_PASS" />` —
  `id`, `net.ssid` (1–32 bytes), and `net.pass` (at most 64 bytes, empty for
  open networks) are required.
- Wi-Fi requires explicit prerequisites: `runtime="async"` and
  `<memory alloc="true" />`. Missing prerequisites produce actionable
  diagnostics rather than silently changing policy.
- The device is exposed on `Context` as the field `ctx.<id>` of type
  `WifiStation`. The
  generated station owns an `embassy-net` DHCP stack; `wait_connected().await`
  waits for link and an address, and `stack()` exposes the stack to services.

### 2.10a SPI Displays (`# devices` `<ili9341>`)

- `<ili9341 id="lcd" bus="$spi2" cs="gpio7" dc="gpio5" rst="gpio4" width="240" height="320" />`
  binds an ILI9341 TFT to an `<spi>` bus.
- `id`, `bus`, `cs`, and `dc` are required. `rst` is optional: when absent the
  driver uses the software reset command.
- `width` and `height` are optional panel sizes (default `240` x `320`, max
  `240` x `320`). The pin attributes are claimed exclusively like any other pin.
- The device uses the `mipidsi` crate (model `ILI9341Rgb565`) and is exposed on
  `Context` as the field `ctx.<id>` of type `mipidsi::Display`. The display is
  initialized during startup. Use the `embedded-graphics` `DrawTarget` API
  (`clear`, `fill_solid`, `set_pixel`, `size`) with `Rgb565` colors. The
  generated `Cargo.toml` includes `mipidsi` and `embedded-graphics`.
- The driver is blocking only, matching `mipidsi`. It supports exclusive and
  shared SPI buses. An exclusive bus is wrapped in an `ExclusiveDevice` with
  the `cs` pin; a shared bus uses a `RefCellDevice`. A 512-byte static buffer is
  allocated per display for batched pixel writes.

### 2.10b I2C OLED Displays (`# devices` `<ssd1306>`)

- `<ssd1306 id="oled" bus="$i2c0" address="0x3C" width="128" height="64" />`
  binds an SSD1306 OLED to an `<i2c>` bus.
- `id`, `bus`, and `address` are required. `address` must be `0x3C` or `0x3D`.
- `width` and `height` select the panel geometry. Supported sizes are `128x64`
  (default), `128x32`, `96x16`, `72x40`, `64x48`, and `64x32`; other sizes fail
  Stage 2 with `InvalidValue`.
- The device uses the `ssd1306` crate in buffered graphics mode and is exposed on
  `Context` as the field `ctx.<id>` of type `ssd1306::Ssd1306` (or
  `ssd1306::Ssd1306Async` in async projects). The display is initialized during
  startup. Use the `embedded-graphics` `DrawTarget` API with `BinaryColor`, then
  call `flush()` to send the framebuffer. The generated `Cargo.toml` includes
  `ssd1306` and `embedded-graphics`.
- The driver supports blocking and async runtimes, on exclusive or shared I2C
  buses. Async projects enable the `ssd1306` crate's `async` feature.

### 2.10d SPI E-Paper Displays (`# devices` `<ssd1680>`)

- `<ssd1680 id="epd" bus="$spi2" cs="gpio7" dc="gpio5" rst="gpio4" busy="gpio3" panel="gdem0213b74" />`
  binds an SSD1680 e-paper panel to an `<spi>` bus.
- `id`, `bus`, `cs`, `dc`, `rst`, and `busy` are required. All four pins are
  claimed exclusively. `busy` is an input with a pull-down; SSD1680 BUSY is
  active high.
- `panel` selects the epdsi panel model and its geometry. Supported panels are
  `gdem0213b74` (default, 122 x 250 monochrome), `gdey0213b74` (122 x 250
  monochrome), `gdey0266z90` (152 x 296 tri-color), `gdey0266t90`
  (152 x 296 monochrome), and `waveshare29v2` (Waveshare 2.9" e-Paper Module
  V2, 128 x 296 monochrome, SSD1680Z8). Other values fail Stage 2 with
  `InvalidValue`. epdsi does not ship the Waveshare 2.9 V2 panel, so the
  emitter defines its `EpdPanel` type in `src/drivers/ssd1680.rs` with no
  custom LUT; full refresh uses the controller OTP waveform, matching
  GxEPD2_290_T94_V2. The vendor demo writes a host LUT at init; epdsi does not
  do that for this panel, so check full refresh and refresh timing on real
  hardware.
- The device uses the `epdsi` crate and is exposed on `Context` as the field
  `ctx.<id>` of type `Ssd1680_<id>` from the generated `src/drivers/ssd1680.rs`.
  It is initialized during startup with the full refresh mode. Methods are
  `clear_frame(channel, pattern)`, `write_frame(channel, &[u8])` (resets the
  full-panel window and cursor first), `display_frame(channel, &[u8])` (write
  then refresh), `refresh()`, and `sleep()`. Draw into an `epdsi::PageBuffer`
  (with `embedded-graphics`) and pass its byte slice to `write_frame`. The
  generated `Cargo.toml` includes `epdsi`, `embedded-graphics`, and
  `embedded-hal-bus`.
- The driver is blocking only, matching the epdsi `blocking` feature. It
  supports exclusive and shared SPI buses; an exclusive bus is wrapped in an
  `ExclusiveDevice`, and a shared bus in a `RefCellDevice`.

### 2.10c I2S Audio Codec (`# peripherals` `<i2s>`, `<es8311>`)

- `<i2s id="i2s0" bclk="gpio4" ws="gpio5" dout="gpio10" din="gpio3" sample_rate="16kHz" />`
  declares an I2S master bus. `id`, `bclk`, `ws`, and `dout` are required
  output pins; `din` is an optional input pin for recording, `mclk` is an
  optional output pin, and `sample_rate` is an optional frequency (default
  `16kHz`). The bus claims `I2S<index>` and one DMA channel. Data format is
  fixed to 16-bit stereo TDM Philips mode with signal loopback so TX and RX
  share BCLK and WS.
- `<es8311 id="codec" bus="$i2s0" i2c="$i2c0" address="0x18" pa="gpio8" />`
  binds an ES8311 codec. `id`, `bus` (`$id` reference to an `<i2s>` bus), and
  `i2c` (`$id` reference to an `<i2c>` bus) are required. `address` is optional
  (`0x18` default, or `0x19`); `pa` is an optional amplifier-enable output pin.
- An ES8311 needs an exclusive I2C control bus. Sharing its I2C bus with any
  other device fails Stage 2 with `I2cBusConflict`. Putting two ES8311 codecs
  on one I2S bus fails with `I2sBusFull`. The codec adds dependency edges to
  both buses, so both initialize first.
- The codec is exposed on `Context` as the field `ctx.<id>` of type
  `Es8311_<id>` from the generated `src/drivers/es8311.rs`. Methods are
  `play(&[i16])` (mono samples written to both stereo slots), `record(&mut [i16])`
  (left channel samples, returns the count), `mute(bool)`, `set_volume(f32)`
  (half-dB steps, `0.0` is full codec gain), and `set_amplifier(bool)`. Play and
  record return a per-device `Result` error type. Methods are blocking in
  blocking projects and `async` in async projects.
- The driver uses one-shot `DmaTxBuf`/`DmaRxBuf` buffers of 2048 bytes for each
  direction and stores them back after every transfer for reuse. The generated
  `Cargo.toml` needs no extra crates beyond `esp-hal` with `unstable`.

### 2.10 Bus Drivers (`# devices`)

Devices from [`data/drivers.toml`](../data/drivers.toml) are bound to a bus with
`bus="$bus_id"`. I2C devices use `address` (decimal or `0x`-prefixed hex); SPI
devices use a chip-select pin with `cs`:

```xml
<tmp102 id="temp_a" bus="$i2c0" address="0x48" />
<tmp102 id="temp_b" bus="$i2c0" address="0x49" />
<sht31 id="env" bus="$i2c0" address="0x44" />
<ads1115 id="adc" bus="$i2c0" address="0x48" />
<ina219 id="monitor" bus="$i2c0" address="0x40" />
<bq27220 id="gauge" bus="$i2c0" address="0x55" />
<tmp123 id="temp" bus="$spi2" cs="gpio7" />
<mhz19b id="co2" bus="$uart1" />
```

- `id` and `bus` are required. Add `address` for I2C drivers, or `cs` (a `gpioN`
  pin) for SPI drivers. UART drivers take no extra attribute.
- `bus` must reference a bus in `# peripherals` whose kind matches the driver
  contract.
- `address` must be valid for the driver (TMP102 and ADS1115 accept
  `0x48`–`0x4B`; SHT31 accepts `0x44`–`0x45`; INA219 accepts `0x40`–`0x4F`;
  BQ27220 accepts `0x55`; SSD1306 accepts `0x3C`–`0x3D`).
- `cs` claims an exclusive pin. An SPI bus may have more than one device, each
  with its own `cs` pin. A UART bus may have only one device.
- A device requires a driver that supports the project runtime. SHT31 and
  ILI9341 are blocking only, BQ27220 is async only, and TMP102, ADS1115,
  INA219, SSD1306, TMP123, and MH-Z19B support both.
- Each I2C or display device adds its driver crate to the generated
  `Cargo.toml`, plus shared-bus wrapper crates when a bus is shared. TMP123 is a
  raw SPI driver and MH-Z19B is a raw UART driver: the generated `Context`
  talks to them over `esp-hal` SPI and UART, so they add no crate.
- The device is exposed on `Context` as the field `ctx.<id>`. TMP123 exposes
  `read_temperature()` (`f32`) and `read_raw()` (`u16`). MH-Z19B exposes
  `read_co2()` (`u16`, ppm). INA219 exposes `ina219::SyncIna219` (or
  `ina219::AsyncIna219` in async projects) with its measurement methods, such
  as `bus_voltage()` and `shunt_voltage()`.

### 2.11 GPIO Devices (`# devices`)

#### `<led>` and `<button>`
- `id` *(required)* — unique Rust-safe identifier; also names the generated
  `Context` field (`ctx.<id>`).
- `gpio` *(required)* — the physical pin name, for example `gpio="gpio6"`.
  Bare numbers, `pin`, and `$id` references are rejected.
- `<led>` requires an output pin and is exposed on `Context` as a `Led`
  wrapper. It provides `toggle()`, `set_high()`, `set_low()`, and `is_high()`.
- `<button>` requires an input pin and is exposed on `Context` as a `Button`
  wrapper. Buttons are active-low: the backend enables the internal pull-up, so
  a button wired to ground reads low when pressed. Blocking projects can use
  `is_pressed()` and `is_released()`. Async projects also get
  `wait_for_press().await` (falling edge), `wait_for_release().await` (rising
  edge), and `wait_for_change().await` (either edge).
- The wrappers live in the generated crate's `gpio` module and are re-exported
  at its root (`Button`, `Led`), so `src/app.rs` does not import esp-hal.
- A device consumes that pin's exclusive ownership; binding two devices to the
  same pin fails Stage 2 with both owners named.

#### `<gpio>` *(raw pin escape hatch)*
- `id` *(required)* — unique Rust-safe identifier; names the generated
  `Context` field (`ctx.<id>`).
- `gpio` *(required)* — the physical pin name, for example `gpio="gpio4"`.
- `direction` *(required)* — `"input"` or `"output"`.
- Exposes a raw linearly-owned pin on `Context` as a hardware escape hatch:
  `Output<'static>` or `Input<'static>` from esp-hal for applications that
  deliberately need direct pin control.

### 2.12 Services (`# services`)

#### `<ntp>`
- `<ntp id="clock" server="pool.ntp.org" port="123" timeout_ms="5000" />` —
  `id` is required. `server` is any non-empty host name or IPv4 address
  (default `"pool.ntp.org"`); `port` is `1`–`65535` (default `123`); and
  `timeout_ms` is a positive number of milliseconds covering DNS plus the UDP
  exchange (default `5000`).
- NTP is a service over Wi-Fi: it requires a valid `<wifi>` in `# peripherals`
  (and therefore its `runtime="async"` and `<memory alloc="true" />`
  prerequisites). Declaring `<ntp>` without a valid radio fails Stage 2 with
  `NtpRequiresWifi`; the resolver never invents a Wi-Fi configuration.
- Init ordering follows the dependency edge: the Wi-Fi station is constructed
  before the NTP client receives its `stack()`.
- The service is exposed on `Context` as the field `ctx.<id>` (`NtpClient`):
  - `sync().await` queries the configured server and, on success, anchors the
    reported Unix time to the monotonic clock;
  - `now()` reads the last synced time plus elapsed monotonic time with no I/O;
  - `get_time().await` and `get_time_from(server, port).await` query without
    updating the clock;
  - `clock()` returns the underlying `Clock` handle.
- Errors are typed (`NtpError::{Dns, Socket, Timeout, Protocol}` and
  `ClockError::{NotSynced, Overflow}`); a failed or timed-out query leaves the
  previous clock anchor untouched.
- The generated module adds `embassy-net` (`dns`, `udp`) and `sntpc` to the
  project's `Cargo.toml`.

### 2.13 Cross-Cutting Rules

#### Context Fields
- Every exported component becomes a public field on the generated `Context`
  named after its `id` (for example `ctx.room`, `ctx.strip`, `ctx.clock`), with
  a rustdoc comment showing the `.espf.txt` declaration it came from.
- Fields are independently borrowable (`ctx.room` can be held mutably while
  `ctx.delay` is used), and `ctx.delay` is the built-in millisecond delay
  helper (`Clone + Copy`). The identifier `delay` is reserved and cannot be
  used as an element `id`.
- Async projects also expose `pub spawner: Spawner` on `Context` for spawning
  Embassy tasks. Blocking projects have no spawner field.
- Async projects include `embassy-sync = "0.8.0"` in the generated
  `Cargo.toml`, so `src/app.rs` can use `Signal`, `Channel`, and other
  synchronization primitives directly.

#### Async Tasks and embassy-sync
`Context` is owned by `app::run(ctx: Context) -> !`. To run multiple tasks,
destructure `Context` and move each hardware handle or service into the task
that owns it; do not try to share `&'static Context` or put handles behind
locks just to access them. Coordinate tasks with ordinary Embassy statics:

```rust
use crate::{Button, Context, Delay, Led};
use embassy_executor::task;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;

static BUTTON_PRESSED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

#[task]
async fn button_task(mut button: Button) {
    loop {
        button.wait_for_press().await;
        BUTTON_PRESSED.signal(());
    }
}

#[task]
async fn led_task(mut led: Led, delay: Delay) {
    loop {
        BUTTON_PRESSED.wait().await;
        led.toggle();
        delay.sleep_ms(100).await;
    }
}

pub async fn run(ctx: Context) -> ! {
    let Context { spawner, button, status_led, delay, .. } = ctx;
    spawner.spawn(button_task(button).unwrap());
    spawner.spawn(led_task(status_led, delay).unwrap());
    loop {
        core::future::pending::<()>().await;
    }
}
```

`Signal` stores only the latest untaken value, so presses that arrive during
the LED task's delay coalesce into one. Use
`embassy_sync::channel::Channel<CriticalSectionRawMutex, (), N>` when every
event must be queued.

#### Explicit Over Implicit (Require, Don't Silently Infer)
- System policies in `# esp32gorge` are declared explicitly in domain terms:
  `runtime`, `<console>`, `<logger>`, `<panic>`, `<memory>`, and `<hal>`.
- Peripherals and services never silently escalate runtime or memory policy. For
  example, `<wifi>` requires `async` execution and `alloc="true"`; if either is
  disabled, Stage 2 fails with an actionable diagnostic rather than turning them
  on implicitly.
- Backend toolchain settings never appear in ESPF; the compiler emits the
  complete crate scaffold and Cargo manifests directly from `SystemIR`.

#### Linear Hardware Ownership & `$id` References
- Elements referenced by other elements declare a unique `id="..."`.
- References are written `"$id"` (e.g., `bus="$i2c0"`). Pins are not
  referenced this way: pin attributes always use the physical `gpioN` name.
- Physical silicon resources (pins, peripheral blocks, DMA channels) are linear
  singletons:
  - Two peripherals cannot claim the same pin.
  - Multiple devices may share a bus only via explicit shared-bus semantics
    (lowered by the backend to an appropriate sync/async wrapper).
  - A raw pin is exposed on `Context` with a `<gpio id="..." gpio="gpioN"
    direction="..." />` element in `# devices`, still consuming that resource
    linearly so nothing else can alias it.

#### Substitutions: `env:NAME`
Any attribute value written exactly `env:NAME` is resolved in a single pass
before validation from a `substitutions.env` file beside the `.espf.txt` or
from the process environment (process environment takes precedence). A value of
`env:` with no name or `env: NAME` with whitespace remains literal text. A
missing referenced variable fails with `MissingEnvVar`.

---

## 3. Diagnostics

### Stage 1 Syntax Errors (`espf.blood`)

| Code | `ParseErrorKind` | Meaning |
|---|---|---|
| `E0101` | `InvalidElementLine` | Malformed tag, unclosed element, unquoted/multi-line value, stray line in section, or invalid trailing text after `/>`. |
| `E0102` | `ExpectedSectionHeader` | Expected a `# section` header, invalid header name, or unexpected text after a section name. |
| `E0103` | `DuplicateSection` | The same section header appears more than once. |
| `E0104` | `MissingSection` | One of the four required sections (`esp32gorge`, `peripherals`, `devices`, `services`) is missing. |
| `E0105` | `UnknownSection` | A section name outside the four allowed sections (such as `# components`). |

### Stage 2 Resolution Errors (`resolve.blood`)

Stage 2 reports `ResolveError` diagnostics with source position (`line:column`),
a severity, and a `ResolveErrorKind` remediation hint:

| `ResolveErrorKind` | Meaning |
|---|---|
| `UnknownChip` | `chip` is not present in `data/chips.toml`. |
| `PinOutOfRange` | Pin number does not exist on the target chip. |
| `PinFlashReserved` | Pin is reserved for integrated SPI flash. |
| `PinPsramReserved` | Pin is reserved for PSRAM. |
| `PinInputOnly` | Output-capable pin requested from an input-only pin. |
| `PinCapabilityMismatch` | Pin does not expose the requested capability (for example ADC). |
| `PinConflict` | Pin was already claimed by another element. |
| `PeripheralExhausted` | The chip has no free instance of the requested peripheral. |
| `PeripheralConflict` | The peripheral block or channel is already claimed. |
| `DmaExhausted` | No free DMA channel remains. |
| `ChannelExhausted` | No free hardware channel remains. |
| `MissingAttribute` | Required attribute is absent on an element. |
| `InvalidValue` | Attribute fails type, enum, pin, range, or cross-attribute checks. |
| `InvalidIdentifier` | `id` or project name is not a valid safe identifier. |
| `DuplicateId` | Two elements declare the same `id`. |
| `AttributeShape` | Attributes mix `=`/`+=`, repeat a scalar, or have an invalid dotted key. |
| `MissingEnvVar` | An `env:NAME` reference has no matching substitution value. |
| `UnknownRuntime` | `runtime` is not a recognized execution mode. |
| `UnknownConsole` | `output` is not `"uart"` or `"usb-serial-jtag"`. |
| `UnknownLogger` | `format` is not `"log"`, `"defmt"`, or `"none"`. |
| `UnknownPanic` | `handler` is not `"backtrace"`, `"rtt"`, or `"halt"`. |
| `UnknownTag` | Tag is not supported in the section where it appears. |
| `UnknownAttribute` | Attribute is not defined for this tag. |
| `UnknownBus` | A `$id` bus reference does not match any declared bus. |
| `BusKindMismatch` | Driver requires a different bus kind than the referenced bus. |
| `InvalidAddress` | I2C address is malformed or not valid for the driver. |
| `UnsupportedDriverMode` | Driver does not support the project runtime. |
| `UartBusFull` | A UART bus already has a device. |
| `UnknownTimer` | A `$id` timer reference does not match a declared `<ledc>`. |
| `WifiRequiresAsync` | `<wifi>` was declared with a blocking runtime. |
| `WifiRequiresAlloc` | `<wifi>` was declared without `<memory alloc="true" />`. |
| `Adc2WifiConflict` | An ADC2 channel was declared together with `<wifi>`. |
| `NtpRequiresWifi` | `<ntp>` was declared without a valid `<wifi>` in `# peripherals`. |
| `PsramRequiresAlloc` | `<memory psram="true" />` was declared without `alloc="true"`. |
| `PsramUnsupported` | `psram="true"` was declared on a chip without PSRAM support. |
| `I2cBusConflict` | An ES8311 codec shared its I2C control bus with another device. |
| `I2sBusFull` | An I2S bus already holds an ES8311 codec. |
