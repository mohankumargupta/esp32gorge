from pathlib import Path

import pytest
from pytest_embedded import App

REPO_ROOT = Path(__file__).resolve().parent.parent
MINIMAL_BUILD = REPO_ROOT / "prompts" / "m1" / "minimal" / "build"
MINIMAL_IMAGE = MINIMAL_BUILD / "espemu_image.bin"


class FirmwareApp(App):
    def __init__(self, image_path: Path, target: str, **kwargs):
        super().__init__(**kwargs)
        self.image_path = str(image_path)
        self.target = target


@pytest.fixture
def espemu_image_path():
    if not MINIMAL_IMAGE.exists():
        pytest.fail(
            f"missing emulator image {MINIMAL_IMAGE}; build it with `just build-minimal`"
        )
    return str(MINIMAL_IMAGE)


@pytest.fixture
def app():
    return FirmwareApp(
        app_path=MINIMAL_BUILD,
        build_dir=MINIMAL_BUILD,
        image_path=MINIMAL_IMAGE,
        target="esp32c3",
    )
