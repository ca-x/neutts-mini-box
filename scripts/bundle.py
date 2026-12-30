"""Pack a hash-checked PyPI wheel installation and SDK-verified models."""

from pathlib import Path
import sys, tarfile, hashlib, subprocess

runtime, models = map(Path, sys.argv[1:])
with tarfile.open("bundle.tar", "w", format=tarfile.GNU_FORMAT) as out:
    for name, digest in [
        (
            "backbone",
            "03385d49ed39ff33cb560cb996b4d687c2bd504d9f9cc4bc1e829ee6deb7c119",
        ),
        ("decoder", "3d08dd4dc9ba827b15aa14dc6e3f84bf5fee78d72f4e70ceb204090025bdc72d"),
        (
            "voice-encoder",
            "716fae94ff76eabd4dca162e6b07f37f4c8b020478bf67ee84dc0b7f9a7a4f08",
        ),
    ]:
        path = models / f"neutts-{name}-q8_0.gguf"
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(path)
        out.add(path, "models/" + path.name)
    native = runtime / "neutts"
    (lib,) = [
        p
        for p in native.iterdir()
        if p.suffix in [".dll", ".so", ".dylib"] and "neutts" in p.name
    ]
    for path in (lib, native / "voices", native / "neutts-data"):
        out.add(path, "runtime/" + path.name)
    out.add(runtime / "neutts-2.0.1.dist-info/licenses", "licenses/runtime")
    out.add("licenses", "licenses")

    # Independent GPL command-line tool, with corresponding source and notices.
    cli = Path('tinyasr-cli')
    subprocess.run(['cargo', 'build', '--release', '--locked', '--manifest-path', str(cli/'Cargo.toml'), '--target-dir', str(cli/'target')], check=True)
    exe = 'neko-tinyasr' + ('.exe' if sys.platform == 'win32' else '')
    out.add(cli/'target'/'release'/exe, 'runtime/'+exe)
    for path in [cli/'src', cli/'Cargo.toml', cli/'Cargo.lock', cli/'README.md', *cli.glob('*.txt')]:
        out.add(path, 'licenses/tinyasr-cli/'+path.name)
