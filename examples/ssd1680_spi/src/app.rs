use crate::Context;
use epdsi::prelude::*;

const STRIDE: usize = 16;
const HEIGHT: usize = 250;

static mut FRAME: [u8; STRIDE * HEIGHT] = [0xFF; STRIDE * HEIGHT];

pub fn run(mut ctx: Context) -> ! {
    let frame = unsafe { &mut *core::ptr::addr_of_mut!(FRAME) };
    {
        let mut display = PageBuffer::new(&mut frame[..], 122, 250, 0);
        display.set_pixel(0, 0, true);
        display.set_pixel(1, 0, true);
        display.set_pixel(121, 249, true);
    }
    ctx.epd
        .write_frame(ColorChannel::BlackWhite, &frame[..])
        .unwrap();
    ctx.epd.refresh().unwrap();
    log::info!("ssd1680 ready 122x250");
    loop {
        ctx.delay.sleep_ms(1000);
    }
}
