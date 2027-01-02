def test_ssd1680_spi_draws_pixels_on_virtual_epaper(dut):
    dut.expect("ESP-ROM:esp32c3")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
    dut.expect("ssd1680 ready 122x250")
    state = dut.espemu.control_command("part epd state")
    assert "width=122" in state, state
    assert "height=250" in state, state
    assert "on=true" in state, state
    render = dut.espemu.control_command("part epd render")
    assert render.startswith("ok "), render
    data = bytes.fromhex(render.split()[1])
    assert len(data) == 4000
    assert data[0] == 0xC0
    assert data[3999] == 0x40
    assert sum(data) == 0x100
