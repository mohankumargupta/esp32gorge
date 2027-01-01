use crate::Context;

pub fn run(mut ctx: Context) -> ! {
    loop {
        match ctx.room().read_temperature() {
            Ok(temperature) => {
                let t10 = (temperature * 10.0 + 0.5) as i32;
                log::info!("ds18b20 t={}", t10);
            }
            Err(_) => log::error!("ds18b20 read failed"),
        }
        ctx.delay().sleep_ms(1000);
    }
}
