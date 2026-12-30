from pathlib import Path

import pytest

EXAMPLES_DIR = Path(__file__).resolve().parent.parent / "examples"


def _example_dirs():
    if not EXAMPLES_DIR.is_dir():
        return []
    return sorted(path.parent for path in EXAMPLES_DIR.glob("*/*.espf.txt"))


@pytest.fixture(params=_example_dirs(), ids=lambda path: path.name)
def case_dir(request):
    return request.param


def test_example_boots(dut):
    dut.expect("ESP-ROM:")
    dut.expect("2nd stage bootloader")
    dut.expect("Loaded app from partition at offset 0x10000")
