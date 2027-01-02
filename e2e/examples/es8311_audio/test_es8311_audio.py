import time


def wait_until_playing(dut, timeout=5.0):
    deadline = time.monotonic() + timeout
    state = ""
    while time.monotonic() < deadline:
        state = dut.espemu.control_command("part codec state")
        if "playing=true" in state:
            return state
        time.sleep(0.05)
    raise AssertionError(f"codec did not report playing before deadline: {state!r}")


def test_es8311_codec_plays_and_records(dut):
    dut.expect("ESP-ROM:esp32c3")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
    dut.expect("es8311 ready")
    dut.expect("es8311 heard silence")

    state = wait_until_playing(dut)
    for item in [
        "playing=true",
        "play-hz=16000",
        "record-hz=16000",
        "volume-db=0",
        "muted=false",
        "amplifier=true",
    ]:
        assert item in state, state

    dut.espemu.control_command("part codec input set:tone-hz=880")
    dut.expect("es8311 heard tone")
    state = dut.espemu.control_command("part codec state")
    assert "tone-hz=880" in state, state
