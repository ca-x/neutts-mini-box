"""Reproducible release inputs for both workflows. All model hashes checked by bundle.py."""

from pathlib import Path
import os, sys, subprocess

run = subprocess.check_call
run(
    [
        sys.executable,
        "-m",
        "pip",
        "install",
        "--target",
        "resources/wheel",
        "--only-binary=:all:",
        "--no-deps",
        "--require-hashes",
        "-r",
        "scripts/runtime-requirements.txt",
    ]
)
models = Path("resources/models")
models.mkdir(parents=True, exist_ok=True)
revision = "1a06043e73433b7c553406ceb0e98a4dc94e60fa"
for part in ["backbone", "decoder", "voice-encoder"]:
    name = f"neutts-{part}-q8_0.gguf"
    if not (models / name).exists():
        run(
            [
                "curl",
                "-fsSL",
                "--retry",
                "4",
                "--retry-all-errors",
                "--max-time",
                "300",
                "-o",
                str(models / name),
                f"https://www.modelscope.cn/models/neuphonic/neutts-mini-1/resolve/{revision}/{name}?view=false",
            ]
        )
run([sys.executable, "scripts/bundle.py", "resources/wheel", str(models)])
if "GITHUB_ENV" in os.environ:
    with open(os.environ["GITHUB_ENV"], "a", encoding="utf-8") as f:
        print("NEUTTS_BUNDLE=" + str(Path("bundle.tar").resolve()), file=f)
