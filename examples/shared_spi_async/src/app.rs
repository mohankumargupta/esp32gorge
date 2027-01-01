use crate::Context;

pub async fn run(mut ctx: Context) -> ! {
    loop {
        let a = ctx.temp_a().read_temperature().await;
        let b = ctx.temp_b().read_temperature().await;
        match (a, b) {
            (Ok(t_a), Ok(t_b)) => {
                let a10 = (t_a * 10.0 + 0.5) as i32;
                let b10 = (t_b * 10.0 + 0.5) as i32;
                log::info!("tmp123 a={} b={}", a10, b10);
            }
            _ => log::error!("tmp123 read failed"),
        }
        ctx.delay().sleep_ms(1000).await;
    }
}
