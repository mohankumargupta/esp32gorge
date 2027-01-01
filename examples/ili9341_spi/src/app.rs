use crate::Context;

pub fn run(mut ctx: Context) -> ! {
    if ctx.lcd.init(&ctx.delay).is_err() {
        log::error!("ili9341 init failed");
    }
    let _ = ctx.lcd.fill(0xF800);
    let _ = ctx.lcd.draw_pixel(0, 0, 0x07E0);
    let _ = ctx.lcd.draw_pixel(1, 0, 0x001F);
    log::info!("ili9341 ready {}x{}", ctx.lcd.width(), ctx.lcd.height());
    loop {
        ctx.delay.sleep_ms(1000);
    }
}
