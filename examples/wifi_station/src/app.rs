use crate::Context;

pub async fn run(mut ctx: Context) -> ! {
    loop {
        let _ = ctx.radio();
        log::info!("wifi station ready");
        ctx.delay().sleep_ms(1000).await;
    }
}
