def test_minimal_firmware_boots_on_esp32s31(dut):
    dut.expect("ESP-ROM:esp32s31")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
