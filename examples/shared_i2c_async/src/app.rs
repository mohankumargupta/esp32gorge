use crate::Context;

pub async fn run(ctx: Context) -> ! {
    loop {
        ctx.delay().sleep_ms(500).await;
    }
}
