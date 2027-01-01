use crate::Context;

pub fn run(mut ctx: Context) -> ! {
    loop {
        ctx.strip().set_pixel(0, 255, 0, 0);
        ctx.strip().set_pixel(1, 0, 255, 0);
        ctx.strip().set_pixel(2, 0, 0, 255);
        ctx.strip().set_pixel(3, 1, 2, 3);
        ctx.strip().set_pixel(4, 255, 255, 255);
        ctx.strip().set_pixel(5, 0, 0, 0);
        ctx.strip().set_pixel(6, 16, 32, 48);
        ctx.strip().set_pixel(7, 128, 64, 7);
        let _ = ctx.strip().show();
        ctx.delay().sleep_ms(50);
        log::info!("ws2812 frame sent");
        ctx.delay().sleep_ms(200);
    }
}
