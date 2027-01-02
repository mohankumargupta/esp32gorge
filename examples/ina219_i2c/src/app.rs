use crate::Context;

pub fn run(mut ctx: Context) -> ! {
    loop {
        let bus = ctx.monitor.bus_voltage();
        let shunt = ctx.monitor.shunt_voltage();
        match (bus, shunt) {
            (Ok(bus), Ok(shunt)) => {
                log::info!(
                    "ina219 bus={}mv shunt={}uv",
                    bus.voltage_mv(),
                    shunt.shunt_voltage_uv()
                );
            }
            _ => log::error!("ina219 read failed"),
        }
        ctx.delay.sleep_ms(1000);
    }
}
