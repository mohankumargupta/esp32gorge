use crate::{Button, Context, Delay, Led};
use embassy_executor::task;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;

static BUTTON_PRESSED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

#[task]
async fn button_task(mut button: Button) {
    loop {
        button.wait_for_press().await;
        BUTTON_PRESSED.signal(());
    }
}

#[task]
async fn led_task(mut led: Led, delay: Delay) {
    loop {
        BUTTON_PRESSED.wait().await;
        led.toggle();
        delay.sleep_ms(100).await;
    }
}

pub async fn run(ctx: Context) -> ! {
    let Context {
        spawner,
        button,
        status_led,
        delay,
        ..
    } = ctx;

    spawner.spawn(button_task(button).unwrap());
    spawner.spawn(led_task(status_led, delay).unwrap());

    loop {
        core::future::pending::<()>().await;
    }
}
