use esp_hal::clock::CpuClock;

use crate::{app, Context};
#[allow(unused_imports)]
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig};
use crate::context::Tmp123;
use crate::context::Mhz19b;

pub(crate) fn run() -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_log::init_usb!(peripherals);
    let i2c0 = esp_hal::i2c::master::I2c::new(
        peripherals.I2C0,
        esp_hal::i2c::master::Config::default().with_frequency(esp_hal::time::Rate::from_hz(400000)),
    )
    .unwrap()
    .with_sda(peripherals.GPIO6)
    .with_scl(peripherals.GPIO7);
    static BUS_I2C0: static_cell::StaticCell<core::cell::RefCell<esp_hal::i2c::master::I2c<'static, esp_hal::Blocking>>> = static_cell::StaticCell::new();
    let i2c0_bus = BUS_I2C0.init(core::cell::RefCell::new(i2c0));
    let spi2 = esp_hal::spi::master::Spi::new(
        peripherals.SPI2,
        esp_hal::spi::master::Config::default()
            .with_frequency(esp_hal::time::Rate::from_hz(1000000))
            .with_mode(esp_hal::spi::Mode::_0),
    )
    .unwrap()
    .with_sck(peripherals.GPIO8)
    .with_mosi(peripherals.GPIO11)
    .with_miso(peripherals.GPIO2)
;
    static BUS_SPI2: static_cell::StaticCell<core::cell::RefCell<esp_hal::spi::master::Spi<'static, esp_hal::Blocking>>> = static_cell::StaticCell::new();
    let spi2_bus = BUS_SPI2.init(core::cell::RefCell::new(spi2));
    let uart1 = esp_hal::uart::Uart::new(
        peripherals.UART1,
        esp_hal::uart::Config::default().with_baudrate(9600),
    )
    .unwrap()
    .with_tx(peripherals.GPIO20)
    .with_rx(peripherals.GPIO21);
    let temp_a = tmp1x2::Tmp1x2::new(
embedded_hal_bus::i2c::RefCellDevice::new(i2c0_bus),
tmp1x2::SlaveAddr::Default,
    );
    let env = sht31::prelude::SHT31::new(
embedded_hal_bus::i2c::RefCellDevice::new(i2c0_bus),
        esp_hal::delay::Delay::new(),
    )
    .with_address(sht31::prelude::DeviceAddr::AD0)
    .with_unit(sht31::prelude::TemperatureUnit::Celsius);
    let mut adc = embedded_ads111x::ADS111x::new(
embedded_hal_bus::i2c::RefCellDevice::new(i2c0_bus),
        73,
        embedded_ads111x::ADS111xConfig::default(),
    )
    .unwrap();
    let _ = adc.write_config(None);
    let spi_temp = Tmp123::new(
        embedded_hal_bus::spi::RefCellDevice::new(
            spi2_bus,
            Output::new(peripherals.GPIO12, Level::High, OutputConfig::default()),
            esp_hal::delay::Delay::new(),
        ).unwrap(),
        None,
    );
    let co2 = Mhz19b::new(uart1);
    let status_led = Output::new(peripherals.GPIO4, Level::Low, OutputConfig::default());
    let mode_button = Input::new(peripherals.GPIO9, InputConfig::default());
    let scope = Input::new(peripherals.GPIO10, InputConfig::default());

    let ctx = Context::new(status_led, mode_button, scope, temp_a, env, adc, spi_temp, co2);
    app::run(ctx)
}

