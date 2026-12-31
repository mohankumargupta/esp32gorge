use crate::Context;
use embedded_ads111x::InputMultiplexer;
use sht31::prelude::Sht31Reader;

pub fn run(mut ctx: Context) -> ! {
    loop {
        match ctx.env().read() {
            Ok(reading) => {
                let t10 = (reading.temperature * 10.0 + 0.5) as i32;
                let h10 = (reading.humidity * 10.0 + 0.5) as i32;
                log::info!("sht31 t={} h={}", t10, h10);
            }
            Err(_) => log::error!("sht31 read failed"),
        }
        match ctx.adc().read_single_voltage(Some(InputMultiplexer::AIN0GND)) {
            Ok(volts) => {
                let mv = (volts * 1000.0 + 0.5) as i32;
                log::info!("ads1115 a0={}mv", mv);
            }
            Err(_) => log::error!("ads1115 read failed"),
        }
        ctx.delay().sleep_ms(1000);
    }
}
