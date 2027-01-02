Based on the current IR, resolvers, and `esp-hal` emitters, the hardest devices to add fall into a few clear categories where a device violates one or more assumptions baked into `DriverContract`, `BusDeviceComponent`, `ChipBoard`, and `ComponentEmission`.

The single best example of a "worst-case" device is an **SPI TFT/e-paper display** (e.g., ST7789, ILI9341, SSD1680) or an **I2S + I2C audio codec** (e.g., ES8311). Below is why those—and a few related device classes—hit multiple structural walls at once.

---

### 1. SPI Displays / E-Paper / LoRa Radios (Bus + Extra Control Pins + `SpiDevice` + DMA)
Adding a device like an **ST7789 display** or **SX1262 LoRa module** through `data/drivers.toml` runs into four separate gaps:

* **No extra pins or device-specific config in `DriverContract`:**
  `BusKind` (`pkg/esp32gorge.core/02_catalog/driver_catalog.blood`) only models `{ I2c, Spi, Uart }`, and `BusDeviceComponent` (`03_ir/ir.blood`) only has `address: Option<u8>` and `cs: Option<u8>`. `family_devices.blood` has no way to claim extra pins that displays/radios require—like `dc` (data/command), `rst` (reset), `busy`, `dio1`/`irq`—or device parameters like `width`, `height`, or `rotation`, or a `$pwm` reference for a backlight.
* **Unshared SPI buses do not implement `embedded-hal`'s `SpiDevice`:**
  In `pkg/esp32gorge.backend.esphal/04_families/emit_buses.blood`, a shared SPI bus is wrapped in `RefCellDevice` / `embassy_embedded_hal::...::SpiDevice` (which owns the CS pin and implements `SpiDevice`), **but an unshared SPI bus emits raw `esp_hal::spi::master::Spi`** (which only implements `SpiBus`, not `SpiDevice`, with no `ExclusiveDevice` wrapper).
  That is why `tmp123` (`04_families/raw_drivers.blood`) had to define a custom `Tmp123Bus` trait and take `Option<Output<'static>>` as a separate `cs` argument. Almost every crates.io SPI display/radio/SD-card driver expects `SpiDevice` regardless of whether the bus is shared.
* **DMA is modeled in `ChipBoard`, but disconnected from lowering:**
  `ChipBoard` has `claim_dma` (`03_ir/board.blood`) and `InitDag` has `InitStage.DmaAlloc` (`02_schedule/init_dag.blood`), yet `lower.blood` never creates DMA nodes and `emit_platform.blood` skips `InitStage.DmaAlloc` completely. Large SPI transfers (displays, SD cards) need DMA-capable SPI buffers.
* **Split/display-specific types on `Context`:**
  `emit_context.blood` assumes every device is a single owned field exposed as `&mut T`. Devices that need extra wrappers (like `display-interface-spi` + `mipidsi::Display`) or separate control pins cannot be expressed in `data/drivers.toml` without writing a custom wrapper module and a dedicated `Component` family.

---

### 2. Multi-Bus Devices (e.g., I2S Audio Codecs like ES8311 / WM8960, or Camera Modules)
A device that combines a control bus and a data bus still does not fit the generic
`DriverContract` model, though ES8311 now has a dedicated family.

* **Single `bus_id` per generic device:** `BusDeviceComponent` (`03_ir/ir.blood`) and `DriverContract` (`driver_catalog.blood`) assume every `data/drivers.toml` device belongs to **one** `bus="$..."`. ES8311 sidesteps this with its own `Component.Es8311` variant (`bus_id` + `i2c_id` + optional `pa`), `family_es8311.blood`, and `emit_es8311.blood`. A second multi-bus device still needs its own family or a generalized multi-bus contract.
* **Peripheral blocks:** `BlockKind` (`02_catalog/chips.blood`) now includes `I2s` alongside `Uart`, `I2c`, `Spi`, `Ledc`, and `Dma`, and `I2sBusComponent` allocates `I2S0` plus a DMA channel. Other blocks such as `Pcnt`, `Twai` (CAN), or `SpiSlave`/`I2cSlave` remain absent from `data/chips.toml`, `ChipBoard`, and emitters.

---

### 3. Multi-Channel Analog Devices (e.g., a 2-Axis Analog Joystick or RGB Color Sensor over ADC)
Even a seemingly simple **2-axis analog joystick** (two `<adc>` pins) cannot currently be expressed without refactoring ADC ownership:

* `pkg/esp32gorge.core/04_resolve/family_adc.blood` explicitly forbids more than one channel per ADC unit (`if ir.has_adc_unit(unit)` -> `PeripheralConflict`), and `emit_adc.blood` moves `peripherals.ADC1` directly into `Adc_<id>`.
* Because `esp32c3` and `esp32c6` in `data/chips.toml` have `adc2_pins = []`, **only one `<adc>` device can exist on the entire board** today. Supporting two analog inputs requires splitting the `Adc` peripheral ownership from individual `AdcPin` handles (similar to how `emit_pwm.blood` puts `Ledc` in a `StaticCell` and hands out channels).

---

### 4. Non-Standard-Bus / Timing-Sensitive GPIO Devices (e.g., DS18B20 1-Wire, DHT22, HX711, Quadrature Encoders)
* Because `BusKind` only covers `I2c`, `Spi`, and `Uart`, **1-Wire** (DS18B20) or **custom two-wire bit-banged protocols** (HX711 clock+data, TM1637, rotary encoders) cannot be added via `data/drivers.toml`.
* Unlike `<ws2812>` (which has its own `Component.Ws2812` variant, RMT channel allocator, and custom `emit_ws2812.blood` family), each such device would currently require adding a full new peripheral/device family across `ir.blood`, `resolve.blood`, `family_<x>.blood`, `lower.blood`, and `emit_<x>.blood`.

---

### 5. Devices Requiring Background `embassy` Tasks or Split Handles (e.g., BLE, MQTT/HTTP Stack, Interrupt-Driven Modems)
* `emit_platform.blood` accepts `spawner: Spawner` in async mode and immediately discards it (`let _ = spawner;`). `ComponentEmission` (`03_lower/emission.blood`) has no field for spawning background tasks (`#[embassy_executor::task]`), nor does `emit_context.blood` support returning split handles (such as a Wi-Fi `Stack` + `WifiController` + runner task, or split UART TX/RX streams).
* You can see this boundary already in `emit_wifi.blood`: it calls `connect_async().await` inline before `app::run` and exposes only `WifiController<'static>`—any higher-level networking device or service (MQTT, NTP, HTTP) or asynchronous interrupt-driven radio would require adding task-spawning support to `ComponentEmission` and `emit_platform.blood`.

---

### Summary
* **Easiest to add:** Another I2C sensor with 7-bit addressing and `embedded-hal` / `embedded-hal-async` traits (e.g., BME280 over I2C, SHT4x,INA219) — just `data/drivers.toml` + `just generate` + 1 arm in `emit_drivers.blood`.
* **Hardest to add:** An **I2S + I2C audio codec** or **SPI display with DC/RST/backlight + DMA** (or a **networked service/BLE device** needing background Embassy tasks), because each crosses multiple missing abstractions at once: multi-pin/multi-bus `DriverContract`, `SpiDevice` on unshared SPI, DMA allocation/lowering, and Embassy task spawning.
