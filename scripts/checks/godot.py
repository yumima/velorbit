"""Run every Godot smoke check with bounded execution and useful failure output."""

import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import time


ROOT = Path(__file__).resolve().parents[2]
ERROR = re.compile(r"SCRIPT ERROR|SHADER ERROR|^ERROR:", re.MULTILINE)
HEADLESS = """
ride ui group_ui planned_rides seasons touch summary workouts devices power_meter shifter_status desktop_install window dialog settings benchmark camera
tree_lod building_detail hud course course_loading rider profile copy_rider bike analysis upload error moment
ride_clock picked_file world_file authored_detail authored_texture library ride_bar ride_flat renderer quit
""".split()


def run_check(name, command, marker=None, seconds=180):
    """Fail on crashes, Godot errors, missing completion or a hung process tree."""
    print(f"Starting {name} (limit {seconds}s)", flush=True)
    started = time.monotonic()
    with subprocess.Popen(
        command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True
    ) as process:
        try:
            output, _ = process.communicate(timeout=seconds)
        except subprocess.TimeoutExpired:
            # Xvfb and Godot must both stop; killing only xvfb-run leaves Godot behind.
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass  # The process group exited just as its deadline expired.
            output, _ = process.communicate()
            print(output.decode(errors="replace"), flush=True)
            raise RuntimeError(f"{name} timed out after {seconds}s") from None
    text = output.decode(errors="replace")
    completed = marker is None or re.search(marker, text, re.MULTILINE)
    if process.returncode or ERROR.search(text) or not completed:
        print(text, flush=True)
        raise RuntimeError(f"{name} failed (exit {process.returncode}, expected {marker!r})")
    print(f"Passed {name} ({time.monotonic() - started:.1f}s)", flush=True)


def main():
    """Import once, then run the main scene, headless suites and display checks in order."""
    godot = ["godot", "--path", str(ROOT / "app")]
    run_check("Godot import", [*godot, "--headless", "--import"])
    run_check("Main scene", [*godot, "--headless", "--quit-after", "10"], r"^Velorbit ")
    for name in HEADLESS:
        run_check(
            name,
            [*godot, "--headless", "-s", f"res://tests/{name}_smoke.gd"],
            f"{name.upper().replace('_', ' ')} SMOKE TEST PASSED",
        )
    for name, seconds, options in (
        ("authored_reload", 120, ["--rendering-driver", "vulkan", "--resolution", "800x450"]),
        ("surface", 120, ["--rendering-driver", "vulkan", "--resolution", "800x240"]),
        ("nameplate_render", 90, ["--rendering-driver", "vulkan", "--resolution", "800x450"]),
        ("path_card_render", 90, ["--rendering-driver", "vulkan", "--resolution", "320x240"]),
        # Builds a whole long course and draws it in software: GitHub's runners take 4 to 5 minutes.
        ("ride_pictures", 600, ["--rendering-driver", "vulkan", "--resolution", "1280x720"]),
        ("compatibility_render", 120, ["--rendering-method", "gl_compatibility", "--resolution", "320x240"]),
        ("idle_pointer", 90, []),
    ):
        run_check(
            name,
            [
                "xvfb-run", "-a", *godot, "--audio-driver", "Dummy", *options,
                "-s", f"res://tests/{name}_smoke.gd",
            ],
            f"{name.upper().replace('_', ' ')} SMOKE TEST PASSED",
            seconds,
        )


if __name__ == "__main__":
    try:
        main()
    except RuntimeError as error:
        print(error, file=sys.stderr)
        sys.exit(1)
