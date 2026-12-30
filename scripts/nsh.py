import hashlib, os, subprocess, sys, tarfile, zipfile
from pathlib import Path

archive, digest = {
    "linux": (
        "nsh-linux-x86_64.tar.gz",
        "2458511b198e31e2c561a5ca4ac34bc84d0f4bcf3359eff6980d3c23385087b5",
    ),
    "darwin": (
        "nsh-macos-arm64.tar.gz",
        "d9256eac09a4ace10a65efadf1b0251a7bd8da655676c7fa828d42bcad7ecbbd",
    ),
    "win32": (
        "nsh-windows-x86_64.zip",
        "1fd76c6694523373cdcc0e7fdc9c9c18d3e8d4e8bd88e7c925d0a51134435be6",
    ),
}[sys.platform]
root = Path(os.environ["RUNNER_TEMP"]) / "nsh-dist"
root.mkdir()
subprocess.check_call(
    [
        "gh",
        "release",
        "download",
        "v0.11.1",
        "-R",
        "longbridge/nsh",
        "-p",
        archive,
        "-D",
        str(root),
    ]
)
file = root / archive
with file.open("rb") as f:
    if hashlib.file_digest(f, "sha256").hexdigest() != digest:
        raise ValueError("NSH checksum mismatch")
if archive.endswith("zip"):
    with zipfile.ZipFile(file) as z:
        z.extractall(root)
else:
    with tarfile.open(file) as z:
        z.extractall(root, filter="data")
exe = next(
    p
    for p in root.rglob("nsh.exe" if sys.platform == "win32" else "nsh")
    if p.is_file()
)
with open(os.environ["GITHUB_PATH"], "a", encoding="utf-8") as f:
    print(exe.parent, file=f)
