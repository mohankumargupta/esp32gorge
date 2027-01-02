use crate::Context;

const RATE_HZ: u32 = 16_000;
const BLOCK: usize = 512;

pub fn run(mut ctx: Context) -> ! {
    log::info!("es8311 ready");
    let mut phase: u32 = 0;
    let mut block = [0i16; BLOCK];
    let mut recorded = [0i16; BLOCK];
    let mut ticks: u32 = 0;
    loop {
        for sample in block.iter_mut() {
            phase += 440;
            if phase >= RATE_HZ {
                phase -= RATE_HZ;
            }
            *sample = if phase < RATE_HZ / 2 { 8000 } else { -8000 };
        }
        if ctx.codec.play(&block).is_err() {
            log::error!("es8311 play failed");
        }
        match ctx.codec.record(&mut recorded) {
            Ok(count) => {
                let mut peak: i32 = 0;
                for index in 0..count {
                    let value = recorded[index] as i32;
                    let magnitude = if value < 0 { -value } else { value };
                    if magnitude > peak {
                        peak = magnitude;
                    }
                }
                if ticks % 10 == 0 {
                    if peak > 500 {
                        log::info!("es8311 heard tone peak={}", peak);
                    } else {
                        log::info!("es8311 heard silence");
                    }
                    log::info!("es8311 playing");
                }
            }
            Err(_) => {
                if ticks % 10 == 0 {
                    log::info!("es8311 recorded nothing");
                }
            }
        }
        ticks += 1;
    }
}
