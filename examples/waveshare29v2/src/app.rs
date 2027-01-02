use crate::Context;
use embedded_graphics::{
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use epdsi::prelude::*;

const WIDTH: usize = 128;
const HEIGHT: usize = 296;
const STRIDE: usize = WIDTH / 8;

static mut FRAME: [u8; STRIDE * HEIGHT] = [0xFF; STRIDE * HEIGHT];

pub fn run(mut ctx: Context) -> ! {
    let frame = unsafe { &mut *core::ptr::addr_of_mut!(FRAME) };
    {
        let mut display = PageBuffer::new(&mut frame[..], WIDTH as u32, HEIGHT as u32, 0);
        let _ = Rectangle::new(Point::new(16, 40), Size::new(96, 180))
            .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 2))
            .draw(&mut display);
    }
    ctx.epd
        .display_frame(ColorChannel::BlackWhite, &frame[..])
        .unwrap();
    log::info!("epd rectangle drawn");
    loop {
        ctx.delay.sleep_ms(1000);
    }
}
