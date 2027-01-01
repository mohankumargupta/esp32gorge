use crate::Context;

pub async fn run(mut ctx: Context) -> ! {
    ctx.radio().wait_connected().await;
    loop {
        match ctx.clock().sync().await {
            Ok(time) => {
                log::info!("ntp synced: {} s", time.unix_seconds);
            }
            Err(error) => {
                log::warn!("ntp sync failed: {:?}", error);
            }
        }
        ctx.delay().sleep_ms(60_000).await;
    }
}
