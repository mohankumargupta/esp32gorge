def test_mhz19b_reads_over_uart_async(dut):
    dut.expect("ESP-ROM:esp32c3")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
    dut.expect("mhz19b co2=400")
    dut.espemu.control_command("part co2 input set:co2=1200")
    dut.expect("mhz19b co2=1200")
