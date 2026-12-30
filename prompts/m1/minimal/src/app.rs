use crate::Context;

pub fn run(mut &ctx: Context) -> ! {
    loop {
        ctx.delay.delay_millis(1000);
    }
}
