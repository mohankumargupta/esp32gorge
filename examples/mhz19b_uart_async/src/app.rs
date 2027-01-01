use crate::Context;

pub async fn run(mut ctx: Context) -> ! {
    loop {
        match ctx.co2().read_co2().await {
            Ok(ppm) => log::info!("mhz19b co2={}", ppm),
            Err(_) => log::error!("mhz19b read failed"),
        }
        ctx.delay().sleep_ms(1000).await;
    }
}
