def test_helloworld_prints_over_uart(dut):
    dut.expect("ESP-ROM:")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
    dut.expect("Hello, world!")
