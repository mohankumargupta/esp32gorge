def test_ds18b20_logs_temperature_from_virtual_part(dut):
    dut.expect("ESP-ROM:esp32c3")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
    dut.expect("ds18b20 t=235")
    dut.espemu.control_command("part room input set:temperature=31.5")
    dut.expect("ds18b20 t=315")
