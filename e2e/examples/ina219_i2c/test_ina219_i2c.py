def test_ina219_reports_bus_and_shunt_voltage(dut):
    dut.expect("ESP-ROM:esp32c3")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
    dut.expect("ina219 bus=5000mv shunt=0uv")
    dut.espemu.control_command("part monitor input set:bus=12000")
    dut.espemu.control_command("part monitor input set:shunt=15000")
    dut.expect("ina219 bus=12000mv shunt=15000uv")
