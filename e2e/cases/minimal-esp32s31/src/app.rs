use crate::Context;

pub fn run(ctx: Context) -> ! {
    loop {
        ctx.delay().sleep_ms(1000);
    }
}
