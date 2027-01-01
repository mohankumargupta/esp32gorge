use crate::Context;
use esp_hal::ledc::channel::ChannelIFace;

pub fn run(mut ctx: Context) -> ! {
    loop {
        let _ = ctx.led().set_duty(25);
        ctx.delay().sleep_ms(500);
        let _ = ctx.led().set_duty(75);
        ctx.delay().sleep_ms(500);
    }
}
