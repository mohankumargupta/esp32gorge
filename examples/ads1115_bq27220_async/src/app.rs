use crate::Context;
use bq27220_async::command;
use embedded_ads111x::InputMultiplexer;

pub async fn run(mut ctx: Context) -> ! {
    loop {
        let soc = ctx.gauge().read_word(command::RELATIVE_STATE_OF_CHARGE).await;
        let mv = ctx.gauge().read_word(command::VOLTAGE).await;
        match (soc, mv) {
            (Ok(soc), Ok(mv)) => log::info!("bq27220 soc={} mv={}", soc, mv),
            _ => log::error!("bq27220 read failed"),
        }
        match ctx
            .adc()
            .read_single_voltage(Some(InputMultiplexer::AIN0GND))
            .await
        {
            Ok(volts) => {
                let mv = (volts * 1000.0 + 0.5) as i32;
                log::info!("ads1115 a0={}mv", mv);
            }
            Err(_) => log::error!("ads1115 read failed"),
        }
        ctx.delay().sleep_ms(1000).await;
    }
}
