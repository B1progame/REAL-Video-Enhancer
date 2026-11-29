"""TensorRT engine files must fit Windows' 260 character path limit."""

import importlib.util
from pathlib import Path

SOURCE = Path(__file__).resolve().parents[2] / "src" / "pytorch" / "EnginePath.py"


def load():
    spec = importlib.util.spec_from_file_location("engine_path_under_test", SOURCE)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# The case from a real failure: a staged model with a long name and GPU name.
PARENT = r"C:\Users\someone\AppData\Local\REAL-Video-Enhancer\render-model-cache\71f79dd1aa744054b91d5bc651aa7733\upscale"
NAME = ("4xNomos8k_span_otf_strong_no_update_params.pth_fp16_NVIDIA GeForce RTX 5060 Ti"
        "_trt-10.12.0.36_torch_tensorrt-2.8.0_opt-3_276x276.engine")
APPENDIX = "_2.4.1-dev23.engine"


def test_the_real_failing_path_is_shortened_on_windows():
    module = load()
    path = module.engine_path(PARENT, NAME, APPENDIX, windows=True)
    assert len(PARENT + "\\" + NAME + APPENDIX) > 260
    assert len(path) <= 230
    assert path.startswith(PARENT)
    assert path.endswith(APPENDIX)
    # Old engines are still found by the cleanup that looks for these two markers.
    assert "tensorrt" in path.lower()


def test_names_are_stable_and_distinct_per_engine():
    module = load()
    one = module.engine_path(PARENT, NAME, APPENDIX, windows=True)
    again = module.engine_path(PARENT, NAME, APPENDIX, windows=True)
    other = module.engine_path(PARENT, NAME.replace("276x276", "512x512"), APPENDIX, windows=True)
    assert one == again
    assert one != other


def test_short_paths_and_other_systems_keep_their_name():
    module = load()
    short = module.engine_path("C:\\m", "model_fp16", APPENDIX, windows=True)
    assert short == "C:\\m\\model_fp16" + APPENDIX
    long_on_linux = module.engine_path("/home/x/models", NAME, APPENDIX, windows=False)
    assert long_on_linux.endswith(NAME + APPENDIX)
