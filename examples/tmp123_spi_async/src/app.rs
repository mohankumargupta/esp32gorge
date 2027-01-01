use crate::Context;

pub async fn run(mut ctx: Context) -> ! {
    loop {
        match ctx.temp().read_temperature().await {
            Ok(celsius) => {
                let t10 = (celsius * 10.0 + 0.5) as i32;
                log::info!("tmp123 t={}", t10);
            }
            Err(_) => log::error!("tmp123 read failed"),
        }
        ctx.delay().sleep_ms(1000).await;
    }
}
