use crate::Context;
use epdsi::prelude::*;

const WIDTH: usize = 128;
const HEIGHT: usize = 296;
const STRIDE: usize = WIDTH / 8;

static mut FRAME: [u8; STRIDE * HEIGHT] = [0xFF; STRIDE * HEIGHT];

pub fn run(mut ctx: Context) -> ! {
    let frame = unsafe { &mut *core::ptr::addr_of_mut!(FRAME) };
    {
        let mut display = PageBuffer::new(&mut frame[..], WIDTH as u32, HEIGHT as u32, 0);
        display.set_pixel(0, 0, true);
        display.set_pixel(1, 0, true);
        display.set_pixel(127, 295, true);
    }
    ctx.epd
        .write_frame(ColorChannel::BlackWhite, &frame[..])
        .unwrap();
    ctx.epd.refresh().unwrap();
    log::info!("ssd1680 ws29 ready 128x296");
    loop {
        ctx.delay.sleep_ms(1000);
    }
}
