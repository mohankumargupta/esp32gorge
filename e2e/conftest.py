import os
import re
import subprocess
import tomllib
from dataclasses import dataclass
from pathlib import Path

import pytest
from pytest_embedded import App

REPO_ROOT = Path(__file__).resolve().parent.parent
E2E_DIR = Path(__file__).resolve().parent
EXAMPLES_DIR = REPO_ROOT / "examples"
EXAMPLE_TESTS_DIR = E2E_DIR / "examples"


@dataclass(frozen=True)
class BuiltFirmware:
    build_dir: Path
    image_path: Path
    target: str
    chip: str


class FirmwareApp(App):
    def __init__(self, firmware: BuiltFirmware, **kwargs):
        super().__init__(**kwargs)
        self.image_path = str(firmware.image_path)
        self.target = firmware.chip


_BUILT: dict[Path, BuiltFirmware] = {}


def _build_firmware(case_dir: Path) -> BuiltFirmware:
    case_dir = case_dir.resolve()
    if case_dir in _BUILT:
        return _BUILT[case_dir]

    espf_files = sorted(case_dir.glob("*.espf.txt"))
    if len(espf_files) != 1:
        raise RuntimeError(
            f"expected exactly one .espf.txt in {case_dir}, found {len(espf_files)}"
        )
    espf = espf_files[0]
    build_dir = case_dir / "build"

    env = os.environ.copy()
    env["BLOOD_CPU"] = "generic"
    env.setdefault("ESP_LOG", "info")
    subprocess.run(
        ["blood", "run", "esp32gorge.cli.main", "--", "build", str(espf)],
        cwd=REPO_ROOT,
        env=env,
        check=True,
    )
    subprocess.run(["cargo", "build"], cwd=build_dir, env=env, check=True)

    config = tomllib.loads((build_dir / ".cargo" / "config.toml").read_text())
    target = config["build"]["target"]
    runner = config["target"][target]["runner"]
    match = re.search(r"--chip\s+(\S+)", runner)
    if match is None:
        raise RuntimeError(f"could not find --chip in espflash runner: {runner!r}")
    chip = match.group(1)

    cargo = tomllib.loads((build_dir / "Cargo.toml").read_text())
    bins = cargo.get("bin") or []
    bin_name = bins[0]["name"] if bins else cargo["package"]["name"]
    elf = build_dir / "target" / target / "debug" / bin_name
    if not elf.is_file():
        raise RuntimeError(f"expected built ELF at {elf}")

    image_path = build_dir / "espemu_image.bin"
    subprocess.run(
        [
            "espflash",
            "save-image",
            "--chip",
            chip,
            "--merge",
            str(elf),
            str(image_path),
        ],
        cwd=build_dir,
        check=True,
    )

    firmware = BuiltFirmware(
        build_dir=build_dir,
        image_path=image_path,
        target=target,
        chip=chip,
    )
    _BUILT[case_dir] = firmware
    return firmware


@pytest.fixture
def case_dir(request):
    test_path = Path(request.path).resolve()
    test_root = EXAMPLE_TESTS_DIR.resolve()
    try:
        rel = test_path.relative_to(test_root)
    except ValueError:
        pytest.fail(f"{test_path} is not under {test_root}")
    if len(rel.parts) < 2:
        pytest.fail(f"{test_path} is not inside an example directory under {test_root}")
    return EXAMPLES_DIR / rel.parts[0]


@pytest.fixture
def espemu_extra_args(request):
    board = Path(request.path).resolve().parent / "board.json"
    if not board.is_file():
        callspec = getattr(request.node, "callspec", None)
        params = getattr(callspec, "params", {}) if callspec else {}
        example = params.get("case_dir")
        if example is not None:
            board = EXAMPLE_TESTS_DIR / Path(example).name / "board.json"
    if not board.is_file():
        return None
    return f"--cosim-board {board}"


@pytest.fixture
def espemu_image_path(case_dir):
    return str(_build_firmware(case_dir).image_path)


@pytest.fixture
def app(case_dir):
    firmware = _build_firmware(case_dir)
    return FirmwareApp(
        firmware,
        app_path=firmware.build_dir,
        build_dir=firmware.build_dir,
    )
