def test_sht31_logs_temperature_from_virtual_part(dut):
    dut.expect("ESP-ROM:esp32c3")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
    dut.expect("sht31 t=225 h=450")
    dut.espemu.control_command("part env input set:temperature=31.5")
    dut.expect("sht31 t=315 h=450")
