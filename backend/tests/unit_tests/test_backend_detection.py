"""Runtime detection, run with stand-in packages so no GPU is needed."""

import contextlib
import io
import subprocess
import sys
import types
from importlib import metadata

from backend import web_api

VERSIONS = {"torch": "2.8.0+cu128", "torch-tensorrt": "2.8.0", "tensorrt": "10.12.0.36"}
PACKAGES = ["torch", "torch-tensorrt", "tensorrt", "tensorrt-cu12-bindings", "tensorrt-cu12-libs"]


def stand_in_modules(cuda):
    torch = types.ModuleType("torch")
    torch.__version__ = VERSIONS["torch"]
    torch.version = types.SimpleNamespace(cuda="12.8")
    torch.cuda = types.SimpleNamespace(
        is_available=lambda: cuda,
        get_device_capability=lambda index: (12, 0),
        get_arch_list=lambda: ["sm_120"],
        get_device_name=lambda index: "Test GPU",
    )
    functional = types.ModuleType("torch.nn.functional")
    nn = types.ModuleType("torch.nn")
    nn.functional = functional
    torch.nn = nn
    return {"torch": torch, "torch.nn": nn, "torch.nn.functional": functional,
            "cv2": types.ModuleType("cv2"), "tensorrt": types.ModuleType("tensorrt"),
            "torch_tensorrt": types.ModuleType("torch_tensorrt")}


def detect(monkeypatch, cuda):
    def run_probe(interpreter, code, refresh=False):
        """Run the real probe script in this process against the stand-ins."""
        output = io.StringIO()
        with monkeypatch.context() as patch:
            for name, module in stand_in_modules(cuda).items():
                patch.setitem(sys.modules, name, module)
            patch.setattr(metadata, "distributions",
                          lambda: [types.SimpleNamespace(metadata={"Name": name}) for name in PACKAGES])
            patch.setattr(metadata, "version", lambda name: VERSIONS[name])
            with contextlib.redirect_stdout(output):
                exec(compile(code, "probe", "exec"), {})
        return subprocess.CompletedProcess([interpreter], 0, output.getvalue(), "")

    monkeypatch.setattr(web_api, "run_capability_probe", run_probe)
    monkeypatch.setattr(web_api, "PYTHON", sys.executable)
    return web_api.python_capabilities(refresh=True)


def test_tensorrt_is_offered_on_a_cuda_machine(monkeypatch):
    result = detect(monkeypatch, cuda=True)
    assert "tensorrt" in result["available_backends"]
    assert "CUDA-capable" not in result.get("backend_probe_output", "")


def test_tensorrt_is_withheld_without_cuda(monkeypatch):
    result = detect(monkeypatch, cuda=False)
    assert "tensorrt" not in result["available_backends"]
    assert "pytorch" in result["available_backends"]


def test_finishing_a_runtime_operation_forgets_the_old_detection(monkeypatch):
    web_api.capability_cache.update(checked_at=10**12, value={"available_backends": []})
    monkeypatch.setattr(web_api, "ensure_uv", lambda: "uv")
    monkeypatch.setattr(web_api, "managed_uv_environment", lambda: {})
    monkeypatch.setattr(web_api, "run_runtime_command", lambda *args, **kwargs: None)

    web_api.setup_runtime_worker("prune-cache", "uv")

    assert web_api.capability_cache["value"] is None
