def test_ws2812_rmt_waveform_sets_pixels(dut):
    dut.expect("ESP-ROM:esp32c3")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
    dut.expect("ws2812 frame sent")
    reply = dut.espemu.control_command("part strip state")
    for pixel in [
        "0=#ff0000",
        "1=#00ff00",
        "2=#0000ff",
        "3=#010203",
        "4=#ffffff",
        "5=#000000",
        "6=#102030",
        "7=#804007",
    ]:
        assert pixel in reply, reply
    assert "pixels=8" in reply, reply
