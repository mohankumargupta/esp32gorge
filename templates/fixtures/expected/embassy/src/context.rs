use embassy_time::{Duration, Timer};

pub struct Delay;

impl Delay {
    pub(crate) fn new() -> Self {
        Self
    }

    pub async fn sleep_ms(&self, ms: u32) {
        Timer::after(Duration::from_millis(ms as u64)).await;
    }
}
#[allow(unused_imports)]
use esp_hal::gpio::{Input, Output};
// Raw SPI temperature sensor (TMP121/TMP123): 16-bit word, bits 15..3 hold
// the temperature as 13-bit two's complement at 0.0625 °C per count.
#[allow(async_fn_in_trait)]
pub trait Tmp123Bus {
    type Error;
    async fn read_bytes(&mut self, buf: &mut [u8]) -> Result<(), Self::Error>;
}
impl Tmp123Bus for esp_hal::spi::master::Spi<'static, esp_hal::Async> {
    type Error = esp_hal::spi::Error;
    async fn read_bytes(&mut self, buf: &mut [u8]) -> Result<(), Self::Error> {
        self.transfer_in_place_async(buf).await
    }
}
impl Tmp123Bus for embassy_embedded_hal::shared_bus::asynch::spi::SpiDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::spi::master::Spi<'static, esp_hal::Async>, esp_hal::gpio::Output<'static>> {
    type Error = embassy_embedded_hal::shared_bus::SpiDeviceError<esp_hal::spi::Error, core::convert::Infallible>;
    async fn read_bytes(&mut self, buf: &mut [u8]) -> Result<(), Self::Error> {
        embedded_hal_async::spi::SpiDevice::transaction(self, &mut [embedded_hal_async::spi::Operation::Read(buf)]).await
    }
}

pub struct Tmp123<B: Tmp123Bus> {
    bus: B,
    cs: Option<esp_hal::gpio::Output<'static>>,
}

impl<B: Tmp123Bus> Tmp123<B> {
    pub(crate) fn new(bus: B, cs: Option<esp_hal::gpio::Output<'static>>) -> Self {
        Self { bus, cs }
    }
    pub async fn read_raw(&mut self) -> Result<u16, B::Error> {
        if let Some(cs) = &mut self.cs {
            cs.set_low();
        }
        let mut buf = [0u8; 2];
        let result = self.bus.read_bytes(&mut buf).await;
        if let Some(cs) = &mut self.cs {
            cs.set_high();
        }
        result?;
        Ok(u16::from_be_bytes(buf))
    }

    pub async fn read_temperature(&mut self) -> Result<f32, B::Error> {
        let word = self.read_raw().await?;
        Ok((((word as i16) >> 3) as f32) * 0.0625)
    }
}
// Raw UART CO2 sensor (MH-Z19B): 9600 baud 8N1, send a 9-byte read command
// and read a 9-byte frame with the concentration in ppm.
#[derive(Debug)]
pub enum Mhz19bError {
    Tx(esp_hal::uart::TxError),
    Rx(esp_hal::uart::RxError),
    Frame,
}

pub struct Mhz19b {
    uart: esp_hal::uart::Uart<'static, esp_hal::Async>,
}

impl Mhz19b {
    const READ_CO2: [u8; 9] = [0xFF, 0x01, 0x86, 0x00, 0x00, 0x00, 0x00, 0x00, 0x79];

    pub(crate) fn new(uart: esp_hal::uart::Uart<'static, esp_hal::Async>) -> Self {
        Self { uart }
    }

    fn checksum(frame: &[u8]) -> u8 {
        let mut sum: u8 = 0;
        let mut i = 1usize;
        while i < 8 {
            sum = sum.wrapping_add(frame[i]);
            i += 1;
        }
        0u8.wrapping_sub(sum)
    }

    fn parse(frame: &[u8]) -> Result<u16, Mhz19bError> {
        if frame[0] != 0xFF || frame[1] != 0x86 || frame[8] != Self::checksum(frame) {
            return Err(Mhz19bError::Frame);
        }
        Ok(u16::from_be_bytes([frame[2], frame[3]]))
    }
    pub async fn read_co2(&mut self) -> Result<u16, Mhz19bError> {
        let mut sent = 0usize;
        while sent < Self::READ_CO2.len() {
            let n = self.uart.write_async(&Self::READ_CO2[sent..]).await.map_err(Mhz19bError::Tx)?;
            sent += n;
        }
        self.uart.flush_async().await.map_err(Mhz19bError::Tx)?;
        let mut frame = [0u8; 9];
        let mut got = 0usize;
        while got < frame.len() {
            let n = self.uart.read_async(&mut frame[got..]).await.map_err(Mhz19bError::Rx)?;
            got += n;
        }
        Self::parse(&frame)
    }
}

pub struct Context {
    delay: Delay,
    status_led: Output<'static>,
    mode_button: Input<'static>,
    temp_a: tmp1x2::Tmp1x2<embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::i2c::master::I2c<'static, esp_hal::Async>>, tmp1x2::marker::mode::Continuous>
,
    adc: embedded_ads111x::ADS111x<embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::i2c::master::I2c<'static, esp_hal::Async>>>
,
    gauge: bq27220_async::Bq27220<embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::i2c::master::I2c<'static, esp_hal::Async>>>
,
    spi_temp: Tmp123<embassy_embedded_hal::shared_bus::asynch::spi::SpiDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::spi::master::Spi<'static, esp_hal::Async>, esp_hal::gpio::Output<'static>>>
,
    co2: Mhz19b
,
}

impl Context {
    pub(crate) fn new(
        status_led: Output<'static>,
        mode_button: Input<'static>,
        temp_a: tmp1x2::Tmp1x2<embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::i2c::master::I2c<'static, esp_hal::Async>>, tmp1x2::marker::mode::Continuous>
,
        adc: embedded_ads111x::ADS111x<embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::i2c::master::I2c<'static, esp_hal::Async>>>
,
        gauge: bq27220_async::Bq27220<embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::i2c::master::I2c<'static, esp_hal::Async>>>
,
        spi_temp: Tmp123<embassy_embedded_hal::shared_bus::asynch::spi::SpiDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::spi::master::Spi<'static, esp_hal::Async>, esp_hal::gpio::Output<'static>>>
,
        co2: Mhz19b
,
    ) -> Self {
        Self {
            delay: Delay::new(),
            status_led,
            mode_button,
            temp_a,
            adc,
            gauge,
            spi_temp,
            co2,
        }
    }

    pub fn delay(&self) -> &Delay {
        &self.delay
    }

    pub fn status_led(&mut self) -> &mut Output<'static> {
        &mut self.status_led
    }

    pub fn mode_button(&mut self) -> &mut Input<'static> {
        &mut self.mode_button
    }

    pub fn temp_a(&mut self) -> &mut tmp1x2::Tmp1x2<embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::i2c::master::I2c<'static, esp_hal::Async>>, tmp1x2::marker::mode::Continuous>
 {
        &mut self.temp_a
    }

    pub fn adc(&mut self) -> &mut embedded_ads111x::ADS111x<embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::i2c::master::I2c<'static, esp_hal::Async>>>
 {
        &mut self.adc
    }

    pub fn gauge(&mut self) -> &mut bq27220_async::Bq27220<embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::i2c::master::I2c<'static, esp_hal::Async>>>
 {
        &mut self.gauge
    }

    pub fn spi_temp(&mut self) -> &mut Tmp123<embassy_embedded_hal::shared_bus::asynch::spi::SpiDevice<'static, embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, esp_hal::spi::master::Spi<'static, esp_hal::Async>, esp_hal::gpio::Output<'static>>>
 {
        &mut self.spi_temp
    }

    pub fn co2(&mut self) -> &mut Mhz19b
 {
        &mut self.co2
    }
}
