"""Makes a release on this PC: tests, build, signature, checksum. Shows what would be uploaded and waits for a yes.
    python tools/release.py            everything, and at the end the question
    python tools/release.py --local    without the question, nothing is uploaded
The key lies in the Windows folder of the maker, never in the repository. Whoever loses it can never send an update again."""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KEY = Path.home() / ".gnomepocket" / "release.key"
REPO = "Larsj02/Gnomepocket"


# Rust writes the folders of this PC into the programs, for its error messages. They are nobody's business.
FOLDERS = {Path.home(): "home", ROOT.parent: "source"}
BUILD = {**os.environ, "CARGO_ENCODED_RUSTFLAGS": "\x1f".join([*(f"--remap-path-prefix={folder}={name}" for folder, name in FOLDERS.items()), "-Clink-arg=/PDBALTPATH:%_PDB%"])}


def private(file):
    """Words from the folders of this PC that are in the file"""
    data = file.read_bytes().lower()
    words = {str(Path.home()), Path.home().name, str(ROOT.parent)}
    return [word for word in words if any(word.lower().encode(code) in data for code in ("utf-8", "utf-16le"))]


def run(*command, folder=ROOT, quiet=False, env=None):
    print(">", " ".join(map(str, command)), flush=True)
    done = subprocess.run([shutil.which(command[0]) or command[0], *map(str, command[1:])], cwd=folder, env=env, capture_output=quiet, text=True, encoding="utf-8")
    if done.returncode:
        sys.exit(f"{command[0]} failed.\n{done.stdout or ''}{done.stderr or ''}")
    return (done.stdout or "").strip()


def main():
    version = re.search(r'^version = "(\d+\.\d+\.\d+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    addon = re.search(r"^## Version: (\S+)", (ROOT / "addon/GnomeDS/GnomeDS.toc").read_text(encoding="utf-8"), re.M)[1]
    app = json.loads((ROOT / "desktop/src-tauri/tauri.conf.json").read_text(encoding="utf-8")).get("version", version)
    if not version == addon == app:
        sys.exit(f"The versions differ: Cargo.toml {version}, addon {addon}, tauri.conf.json {app}")
    if not KEY.exists():
        sys.exit(f"The key is missing: {KEY}. Get it back from your backup. A new key would lock out everyone who has the app.")
    if run("git", "status", "--porcelain", quiet=True):
        sys.exit("There are changes that are not committed.")

    run("cargo", "build", "-q", "-p", "pocket-emulator")
    run("cargo", "test", "-q", "--workspace")
    run("node", "--test", folder=ROOT / "functions/releases", quiet=True)
    run("npx", "tauri", "build", folder=ROOT / "desktop", env=BUILD)
    for program in ("Gnomepocket.exe", "pocket-emulator.exe"):
        if found := private(ROOT / "target/release" / program):
            sys.exit(f"{program} contains {found}, nothing was made.")

    out = ROOT / "target" / "files"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    setup = out / f"Gnomepocket_{version}_x64-setup.exe"    # functions/releases reads the version from this name
    shutil.copy2(ROOT / f"target/release/bundle/nsis/Gnome Pocket_{version}_x64-setup.exe", setup)
    run("cargo", "run", "-q", "-p", "pocket-core", "--example", "sign", "--", KEY, setup, "app", version)

    commit = run("git", "rev-parse", "HEAD", quiet=True)
    files = [setup, setup.with_name(setup.name + ".minisig")]
    print(f"\nGnome Pocket {version} for {REPO}, commit {commit[:10]}")
    for file in files:
        print(f"  {file.name}  {file.stat().st_size:,} bytes  sha256 {hashlib.sha256(file.read_bytes()).hexdigest()}")
    if "--local" in sys.argv:
        return print("Nothing was uploaded.")
    if input("\nUpload this so that everybody gets it? Type yes: ").strip().lower() != "yes":
        return print("Nothing was uploaded.")
    run("gh", "release", "create", f"v{version}", *files, "--repo", REPO, "--target", commit, "--title", f"Gnome Pocket {version}", "--generate-notes")


main()
