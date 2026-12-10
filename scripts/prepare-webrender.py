"""Materialize the checksum-pinned WebRender release with Weber's patches."""
import argparse
import hashlib
import io
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import urllib.request

root = Path(__file__).resolve().parents[1]
package = "webrender-0.70.1"
checksum = "b90e7e9f5be8b8e81a292dc5617bcb06661f5b110891499ff793ca55e364e0ca"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--offline", action="store_true")
args = parser.parse_args()

cargo_home = Path(os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")))
cache = root / "target/source-archives" / (package + ".crate")
archives = [*cargo_home.glob("registry/cache/*/" + package + ".crate"), cache]
for archive in archives:
    if not archive.is_file():
        continue
    blob = archive.read_bytes()
    if hashlib.sha256(blob).hexdigest() == checksum:
        break
else:
    if args.offline:
        raise SystemExit(f"Missing checksum-matching archive for {package}")
    url = f"https://static.crates.io/crates/webrender/{package}.crate"
    with urllib.request.urlopen(url, timeout=60) as response:
        blob = response.read(4 * 1024 * 1024)
    if hashlib.sha256(blob).hexdigest() != checksum:
        raise SystemExit("WebRender archive checksum mismatch")
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_bytes(blob)

destination = root / "vendor/webrender"
destination.parent.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(prefix=".webrender-", dir=destination.parent) as temp:
    clean = Path(temp) / package
    with tarfile.open(fileobj=io.BytesIO(blob), mode="r:gz") as source:
        source.extractall(temp, filter="data")
    for name in ("editor-shaders", "smaller-glyph-atlases"):
        patch = root / "patches" / f"webrender-{name}.patch"
        subprocess.run(["git", "apply", "--check", str(patch)], cwd=clean, check=True)
        subprocess.run(["git", "apply", str(patch)], cwd=clean, check=True)
    if destination.exists():
        expected = {item.relative_to(clean): item for item in clean.rglob("*") if item.is_file()}
        actual = {item.relative_to(destination): item for item in destination.rglob("*")
                  if item.is_file() and item.name != ".cargo-ok"}
        if expected.keys() != actual.keys() or any(
            actual[name].is_symlink() or item.read_bytes() != actual[name].read_bytes()
            for name, item in expected.items()
        ):
            raise SystemExit("Prepared WebRender differs from the pinned and patched source")
    else:
        clean.rename(destination)
