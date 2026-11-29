"""Before/after pictures saved by the benchmark."""

import subprocess

import pytest

from backend import web_api


def test_frame_names_are_stable_distinct_and_safe():
    one = web_api.benchmark_frame_names("pytorch", "upscale", "Model A (4X)", "720p", "auto", 0, False)
    again = web_api.benchmark_frame_names("pytorch", "upscale", "Model A (4X)", "720p", "auto", 0, False)
    other = web_api.benchmark_frame_names("pytorch", "upscale", "Model B", "720p", "auto", 0, False)
    assert one == again
    assert one["after"] != other["after"]
    assert one["before"] == other["before"]
    for name in (*one.values(), "before-4k-single.jpg"):
        assert web_api.benchmark_frame_file(name) is not None


@pytest.mark.parametrize("name", ["../secret.jpg", "a/b.jpg", "x.png", "", "A.jpg", "x" * 200 + ".jpg", "..\\x.jpg"])
def test_frame_requests_cannot_leave_the_frame_folder(name):
    assert web_api.benchmark_frame_file(name) is None


def test_before_frame_is_cut_from_the_clip(tmp_path, monkeypatch):
    commands = []

    def run(command, **kwargs):
        commands.append(command)
        open(command[-1], "wb").write(b"jpeg")
        return subprocess.CompletedProcess(command, 0, "", "")

    monkeypatch.setattr(web_api, "APP_DATA", tmp_path)
    monkeypatch.setattr(web_api, "run_hidden_process", run)
    names = web_api.benchmark_frame_names("pytorch", "interpolate", "M", "480p", "auto", 0, True)
    assert web_api.save_before_frame("ffmpeg", tmp_path / "clip.mp4", names["before"], 854, True)
    command = commands[0]
    # Interpolated output doubles the frame count, so the same moment is frame 12 of 48.
    assert command[command.index("-ss") + 1] == "0.250"
    assert "flags=neighbor" in command[command.index("-vf") + 1]
    # A frame that already exists is not cut again.
    assert web_api.save_before_frame("ffmpeg", tmp_path / "clip.mp4", names["before"], 854, True)
    assert len(commands) == 1
