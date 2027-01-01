def test_tmp123_reads_over_raw_spi_async(dut):
    dut.expect("ESP-ROM:esp32c3")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
    dut.expect("tmp123 t=250")
    dut.espemu.control_command("part thermo input set:temperature=31.5")
    dut.expect("tmp123 t=315")
