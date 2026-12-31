use crate::Context;

pub fn run(mut ctx: Context) -> ! {
    loop {
        ctx.status_led().toggle();
        ctx.delay().sleep_ms(500);
    }
}
