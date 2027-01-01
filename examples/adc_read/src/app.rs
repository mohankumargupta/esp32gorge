use crate::Context;

pub fn run(mut ctx: Context) -> ! {
    loop {
        let raw = ctx.light().read();
        log::info!("adc raw={}", raw);
        ctx.delay().sleep_ms(1000);
    }
}
