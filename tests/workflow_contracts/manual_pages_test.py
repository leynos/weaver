"""Exercise the Linux manual-page hand-off using release action outputs."""

from __future__ import annotations

import os
import subprocess
from pathlib import Path

import pytest
import yaml

WORKFLOW = (
    Path(__file__).resolve().parents[2] / ".github/workflows/build-and-package.yml"
)


@pytest.mark.parametrize(
    ("target", "arch"),
    [("x86_64-unknown-linux-gnu", "amd64"), ("aarch64-unknown-linux-gnu", "arm64")],
)
@pytest.mark.parametrize("missing_daemon", [False, True])
def test_linux_packages_receive_their_own_manuals(
    tmp_path: Path, target: str, arch: str, missing_daemon: bool
) -> None:
    """Pass the staged pages to each packager and refuse incomplete releases."""
    steps = yaml.safe_load(WORKFLOW.read_text("utf-8"))["jobs"]["build"]["steps"]
    stage = next(
        step
        for step in steps
        if step.get("name") == "Publish stable manual paths for Linux packaging"
    )
    for binary in ("weaver", "weaverd"):
        if missing_daemon and binary == "weaverd":
            continue
        directory = tmp_path / "dist" / f"{binary}_linux_{arch}"
        directory.mkdir(parents=True)
        (directory / f"{binary}.1").write_text(binary, "utf-8")

    result = subprocess.run(
        ["bash", "-c", stage["run"]],
        cwd=tmp_path,
        env={**os.environ, "RUST_TARGET": target},
        check=False,
    )
    if missing_daemon:
        assert result.returncode != 0
        return
    result.check_returncode()
    manuals = {
        step["with"]["bin-name"]: step["with"]["man-paths"]
        for step in steps
        if "man-paths" in step.get("with", {})
    }
    assert set(manuals) == {"weaver", "weaverd"}
    for binary, path in manuals.items():
        page = tmp_path / path.replace("${{ inputs.target }}", target)
        assert page.read_text("utf-8") == binary
