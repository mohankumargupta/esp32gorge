use crate::Context;

pub async fn run(ctx: Context) -> ! {
    loop {
        log::info!("Hello, world!");
        ctx.delay().sleep_ms(1000).await;
    }
}
