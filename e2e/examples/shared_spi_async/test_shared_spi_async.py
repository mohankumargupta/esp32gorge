def test_tmp123_reads_two_devices_on_shared_spi_async(dut):
    dut.expect("ESP-ROM:esp32c3")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
    dut.expect("tmp123 a=250 b=250")
    dut.espemu.control_command("part thermo_b input set:temperature=31.5")
    dut.expect("tmp123 a=250 b=315")
