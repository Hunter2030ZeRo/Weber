#!/usr/bin/env python3
"""Build a relocatable Weber runtime for the current desktop platform."""
import argparse
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--profile", choices=["dev", "release"], default="release")
parser.add_argument("--output", type=pathlib.Path, default=root / "target/package/weber")
parser.add_argument("--binary", type=pathlib.Path)
parser.add_argument("--dll", action="append", type=pathlib.Path, default=[],
                    help="Include a Windows runtime DLL beside weber.exe")
options = parser.parse_args()
windows = sys.platform == "win32"
macos = sys.platform == "darwin"
if sys.platform not in ("linux", "win32", "darwin"):
    parser.error("Weber runtime packaging requires Linux, Windows or macOS")
if not windows and options.dll:
    parser.error("--dll is Windows-only")
name = "weber.exe" if windows else "weber"
binary_name = "weber-servo.exe" if windows else "weber-servo"
binary = (options.binary or root / "target" / ("debug" if options.profile == "dev" else "release") / binary_name).resolve(strict=True)
output = options.output.resolve()
if output == root or root in output.parents and "target" not in output.relative_to(root).parts:
    raise SystemExit("Package output must be outside sources or under target/")
output.mkdir(parents=True, exist_ok=True)
executable = output / name
dependencies = {}
if windows:
    shutil.copy2(binary, executable)
    for source in options.dll:
        source = source.resolve(strict=True)
        dll = source.name.lower()
        if not re.fullmatch(r"[\w+-][\w.+-]*\.dll", dll) or dll in dependencies:
            raise SystemExit(f"Invalid or duplicate runtime DLL {source.name}")
        target = output / dll
        shutil.copy2(source, target)
        dependencies[dll] = {"sha256": hashlib.sha256(target.read_bytes()).hexdigest()}
elif macos:
    for dependency in subprocess.check_output(["otool", "-L", binary], text=True).splitlines()[1:]:
        library = dependency.strip().split(" (", 1)[0]
        if not library.startswith(("/usr/lib/", "/System/Library/")):
            raise SystemExit(f"Non-system macOS runtime dependency: {library}")
    shutil.copy2(binary, executable)
else:
    (output / "lib").mkdir(exist_ok=True)
    patchelf = shutil.which("patchelf")
    if not patchelf:
        raise SystemExit("patchelf is required for relocatable ELF loader paths")
    shutil.copy2(binary, executable)
    link_env = {**os.environ, "LD_LIBRARY_PATH": str(root / "target/hermes/lib") + ":" + str(root / "target/hermes/jsi")}
    for line in subprocess.check_output(["ldd", str(binary)], text=True, env=link_env).splitlines():
        if "not found" in line:
            raise SystemExit(line)
        match = re.search(r"^\s*(\S+) => (/\S+)", line)
        if not match:
            continue
        name, path = match.groups()
        if "/" in name:
            if pathlib.Path(name).name.startswith("ld-linux"):
                continue
            raise SystemExit(f"Absolute DT_NEEDED entry cannot be bundled safely: {name}")
        # Keep glibc paired with the host loader. GPU/Wayland libraries opened with
        # dlopen also come from the host, rather than bundling a mismatched driver.
        if name in {"libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1", "libresolv.so.2"}:
            continue
        target = output / "lib" / name
        shutil.copy2(pathlib.Path(path).resolve(), target)
        subprocess.run([patchelf, "--set-rpath", "$ORIGIN", str(target)], check=True)
        dependencies[name] = {"source": path, "sha256": hashlib.sha256(target.read_bytes()).hexdigest()}
    subprocess.run([patchelf, "--set-rpath", "$ORIGIN/lib", str(executable)], check=True)
build = json.loads(subprocess.check_output([str(executable), "--build-info"], text=True))
expected_os = {"win32": "windows", "darwin": "macos"}.get(sys.platform)
if expected_os and build.get("targetOs") != expected_os:
    raise SystemExit(f"Expected a Weber binary for {expected_os}")
if build["profile"] != ("debug" if options.profile == "dev" else "release"):
    raise SystemExit("Selected binary does not match requested package profile")
notices = output / "notices"
notices.mkdir(exist_ok=True)
for name, source in {"Servo-MPL-2.0": root / "vendor/servo/LICENSE", "Hermes-MIT": root / "vendor/hermes/LICENSE"}.items():
    if source.is_file():
        shutil.copy2(source, notices / name)
stylo = json.loads((root / "patches/stylo-source.json").read_text())
(notices / "Stylo.txt").write_text(
    f"Stylo {stylo['version']} (MPL-2.0; see Servo-MPL-2.0).\n"
    f"Registry archive SHA-256: {stylo['checksum']}\n"
    "Weber TLS cache changes, including their helper source: patches/stylo-reusable-tls.patch.\n"
    "Pinned source preparation: https://github.com/Hunter2030ZeRo/Weber/blob/main/scripts/prepare-stylo.py\n")
for package in ["icu", "fontconfig", "freetype2", "zlib", "bzip2", "libpng", "expat", "brotli", "gcc-libs"]:
    source = pathlib.Path("/usr/share/licenses") / package
    if source.is_dir():
        shutil.copytree(source, notices / package, dirs_exist_ok=True)
shutil.copytree(root / "patches", output / "patches", dirs_exist_ok=True)
platform_name, prerequisites = {
    "win32": ("Windows", ["Windows 10 or later", "Visual C++ x64 Redistributable", "OpenGL-capable display driver"]),
    "darwin": ("macOS", ["macOS 13 or later", "matching CPU architecture"]),
    "linux": ("Linux Wayland", ["compatible glibc/loader", "Wayland compositor", "system GPU/EGL/Wayland drivers", "fonts"]),
}[sys.platform]
(output / "README.txt").write_text(f"Weber {platform_name} prototype\n\n" +
    ("This host supports native AOT and SpiderMonkey JIT.\n" if build.get("aotAvailable", True) else "This is a SpiderMonkey JIT-only host; Hermes is not linked.\n") +
    f"Run ./{name} for the embedded demo, or ./{name} --app ./application for a packaged app.\n"
    + "Requires " + ", ".join(prerequisites) + ".\n"
    + "No host installation is performed. See manifest.json for build/dependency hashes.\n")
manifest = {"profile": options.profile, "build": build, "executableSha256": hashlib.sha256(executable.read_bytes()).hexdigest(), "privateLibraries": dependencies, "hostPrerequisites": prerequisites}
(output / "manifest.json").write_text(json.dumps(manifest, indent=2))
print(json.dumps({"bundle": str(output), "profile": options.profile, "privateLibraries": len(dependencies), "sizeBytes": sum(path.stat().st_size for path in output.rglob("*") if path.is_file())}, indent=2))
