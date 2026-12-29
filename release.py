# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Builds Antimatter for the computer this runs on.

    python release.py            the two programs, side by side in dist/
    python release.py --bundle   also an installer (needs tauri-cli; Tauri fetches its packaging tools)
    python release.py --source   only the source, packed as dist/antimatter-<version>-source.zip
    python release.py --update <key file>
                                 also the files of an update, signed, in dist/update/

To publish an update: raise `version` in Cargo.toml, run the last line, and attach the files in dist/update/
to a new release of the GitHub repository named in crates/net/src/update.rs. Nothing here uploads anything.
The app takes the newest release that is neither a draft nor a preview, so attach every file before
publishing it. The key file is made once with `cargo run -p antimatter-net --example publish -- new-key <file>`;
keep it outside this folder and keep a copy: without it no installed app can be updated any more.

The desktop app ships the command line program, so that has to be built first and copied to the name
Tauri expects. Paths of this computer are taken out of the programs: they contain the user's name.
"""

import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
APP = ROOT / "crates" / "app"
# What belongs in the source package. Everything else stays here, so nothing private slips in.
SOURCE = ["Cargo.toml", "Cargo.lock", "rustfmt.toml", "release.py", "LICENSE", "NOTICE", ".gitignore", ".gitattributes",
          "README.md", "DEVELOPING.md", "PRODUCT.md", "DESIGN.md", "readme", "crates", ".github"]
BUILT = {"target", "dist", "binaries", "gen", "node_modules", "__pycache__", ".impeccable", ".claude"}


def version() -> str:
    lines = (ROOT / "Cargo.toml").read_text(encoding="utf-8").splitlines()
    return next(line.split('"')[1] for line in lines if line.startswith("version"))


def pack_source() -> Path:
    files = []
    for name in SOURCE:
        place = ROOT / name
        files += sorted(place.rglob("*")) if place.is_dir() else [place]
    files = [f for f in files if f.is_file() and not BUILT & set(f.relative_to(ROOT).parts)]
    user = Path.home().name.lower().encode()
    for file in files:
        if file.suffix == ".key" or user in file.read_bytes().lower():
            sys.exit(f"{file.relative_to(ROOT)} is a key or contains the name of this user's home folder.")
    folder = f"antimatter-{version()}"
    out = ROOT / "dist" / f"{folder}-source.zip"
    out.parent.mkdir(exist_ok=True)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as package:
        for file in files:
            package.write(file, f"{folder}/{file.relative_to(ROOT).as_posix()}")
    return out


def main() -> None:
    if "--source" in sys.argv[1:]:
        print(f"Ready: {pack_source()}")
        return
    key = None
    if "--update" in sys.argv[1:]:
        rest = sys.argv[sys.argv.index("--update") + 1:]
        if not rest or not Path(rest[0]).is_file():
            sys.exit("--update needs the file with the secret key.")
        newest = (APP / "ui" / "notes.js").read_text(encoding="utf-8").split("version: '", 1)[1].split("'")[0]
        if newest != version():
            sys.exit(f"The update notes begin with {newest}, but this is version {version()}: crates/app/ui/notes.js.")
        key = Path(rest[0]).resolve()

    rustc = subprocess.run(["rustc", "-vV"], check=True, capture_output=True, text=True).stdout
    triple = next(line.split()[1] for line in rustc.splitlines() if line.startswith("host:"))
    exe = ".exe" if "windows" in triple else ""

    env = dict(os.environ)
    target = Path(env.setdefault("CARGO_TARGET_DIR", str(ROOT / "target"))).resolve()
    if os.name == "nt" and len(str(target)) > 120:
        sys.exit("The linker fails on paths over 260 characters. Set CARGO_TARGET_DIR to a short folder.")
    # The last match wins, so the wider path comes first.
    places = [(Path.home(), "home"), (Path(env.get("CARGO_HOME", Path.home() / ".cargo")), "cargo"), (ROOT, "antimatter")]
    # The separator of this variable, unlike the one of RUSTFLAGS, allows spaces in paths.
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(f"--remap-path-prefix={path}={name}" for path, name in places)

    def run(*command: str, cwd: Path = ROOT) -> None:
        subprocess.run(command, check=True, cwd=cwd, env=env)

    run("cargo", "build", "--release", "--locked", "-p", "antimatter-cli")
    built = target / "release"
    sidecar = APP / "binaries" / f"antimatter-{triple}{exe}"
    sidecar.parent.mkdir(exist_ok=True)
    shutil.copy2(built / f"antimatter{exe}", sidecar)
    if "--bundle" in sys.argv[1:]:
        run("cargo", "tauri", "build", cwd=APP)
    else:
        run("cargo", "build", "--release", "--locked", "-p", "antimatter-app", "--features", "tauri/custom-protocol")

    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    for name in ("antimatter", "antimatter-app"):
        shutil.copy2(built / (name + exe), dist / (name + exe))
        program, user = (dist / (name + exe)).read_bytes().lower(), Path.home().name.lower()
        if user.encode() in program or user.encode("utf-16-le") in program:
            sys.exit(f"{name}{exe} still contains the name of this user's home folder.")
    if "--bundle" in sys.argv[1:]:
        for kind in ("nsis/*.exe", "dmg/*.dmg", "appimage/*.AppImage"):
            for installer in (built / "bundle").glob(kind):
                if f"_{version()}_" in installer.name:
                    shutil.copy2(installer, dist / installer.name)
    if key:
        update = dist / "update"
        if update.exists():
            shutil.rmtree(update)
        run("cargo", "run", "--quiet", "--locked", "-p", "antimatter-net", "--example", "publish", "--", str(key), str(dist))
    print(f"Ready: {dist}")


if __name__ == "__main__":
    main()
