use crate::Context;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;

pub fn run(mut ctx: Context) -> ! {
    let _ = ctx.lcd.clear(Rgb565::RED);
    let _ = ctx.lcd.set_pixel(0, 0, Rgb565::GREEN);
    let _ = ctx.lcd.set_pixel(1, 0, Rgb565::BLUE);
    let size = ctx.lcd.size();
    log::info!("ili9341 ready {}x{}", size.width, size.height);
    loop {
        ctx.delay.sleep_ms(1000);
    }
}
