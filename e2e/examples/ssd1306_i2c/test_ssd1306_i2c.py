def test_ssd1306_i2c_draws_pixels_on_virtual_oled(dut):
    dut.expect("ESP-ROM:esp32c3")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
    dut.expect("ssd1306 ready 128x64")
    state = dut.espemu.control_command("part oled state")
    assert "width=128" in state, state
    assert "height=64" in state, state
    assert "on=true" in state, state
    render = dut.espemu.control_command("part oled render")
    assert render.startswith("ok "), render
    data = bytes.fromhex(render.split()[1])
    assert len(data) == 1024
    assert data[0] == 0xC0
    assert data[1023] == 0x01
    assert sum(data) == 0xC1
