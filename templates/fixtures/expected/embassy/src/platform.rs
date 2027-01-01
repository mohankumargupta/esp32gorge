use embassy_executor::Spawner;
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;

use crate::{app, Context};
#[allow(unused_imports)]
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig};
use crate::context::Tmp123;
use crate::context::Mhz19b;

pub(crate) async fn run(spawner: Spawner) -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_log::init_uart!(peripherals);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);
    let i2c0 = esp_hal::i2c::master::I2c::new(
        peripherals.I2C0,
        esp_hal::i2c::master::Config::default().with_frequency(esp_hal::time::Rate::from_hz(400000)),
    )
    .unwrap()
    .with_sda(peripherals.GPIO6)
    .with_scl(peripherals.GPIO7)
    .into_async();
    static BUS_I2C0: static_cell::StaticCell<embassy_sync::mutex::Mutex<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::i2c::master::I2c<'static, esp_hal::Async>>> = static_cell::StaticCell::new();
    let i2c0_bus = BUS_I2C0.init(embassy_sync::mutex::Mutex::new(i2c0));
    let spi2 = esp_hal::spi::master::Spi::new(
        peripherals.SPI2,
        esp_hal::spi::master::Config::default()
            .with_frequency(esp_hal::time::Rate::from_hz(1000000))
            .with_mode(esp_hal::spi::Mode::_3),
    )
    .unwrap()
    .with_sck(peripherals.GPIO8)
    .with_mosi(peripherals.GPIO11)
    .with_miso(peripherals.GPIO2)
    .into_async();
    static BUS_SPI2: static_cell::StaticCell<embassy_sync::mutex::Mutex<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::spi::master::Spi<'static, esp_hal::Async>>> = static_cell::StaticCell::new();
    let spi2_bus = BUS_SPI2.init(embassy_sync::mutex::Mutex::new(spi2));
    let uart1 = esp_hal::uart::Uart::new(
        peripherals.UART1,
        esp_hal::uart::Config::default().with_baudrate(9600),
    )
    .unwrap()
    .with_tx(peripherals.GPIO20)
    .with_rx(peripherals.GPIO21)
    .into_async();
    let temp_a = tmp1x2::Tmp1x2::new(
embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice::new(i2c0_bus),
tmp1x2::SlaveAddr::Default,
    );
    let mut adc = embedded_ads111x::ADS111x::new(
embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice::new(i2c0_bus),
        73,
        embedded_ads111x::ADS111xConfig::default(),
    )
    .unwrap();
    let _ = adc.write_config(None).await;
    let gauge = bq27220_async::Bq27220::new(
embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice::new(i2c0_bus),
        85,
    );
    let spi_temp = Tmp123::new(
        embassy_embedded_hal::shared_bus::asynch::spi::SpiDevice::new(
            spi2_bus,
            Output::new(peripherals.GPIO12, Level::High, OutputConfig::default()),
        ),
        None,
    );
    let co2 = Mhz19b::new(uart1);
    let status_led = Output::new(peripherals.GPIO4, Level::Low, OutputConfig::default());
    let mode_button = Input::new(peripherals.GPIO9, InputConfig::default());

    let _ = spawner;
    let ctx = Context::new(status_led, mode_button, temp_a, adc, gauge, spi_temp, co2);
    app::run(ctx).await
}

