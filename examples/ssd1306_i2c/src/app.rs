use crate::Context;
use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::prelude::*;

pub fn run(mut ctx: Context) -> ! {
    let _ = ctx.oled.clear(BinaryColor::Off);
    ctx.oled.set_pixel(0, 0, true);
    ctx.oled.set_pixel(1, 0, true);
    ctx.oled.set_pixel(127, 63, true);
    let _ = ctx.oled.flush();
    let size = ctx.oled.size();
    log::info!("ssd1306 ready {}x{}", size.width, size.height);
    loop {
        ctx.delay.sleep_ms(1000);
    }
}
