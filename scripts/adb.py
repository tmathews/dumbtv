#!/usr/bin/env python3
"""Runs adb on the TV. The other scripts import it.

    python3 scripts/adb.py shell getprop ro.product.model

On first use, downloads Android's platform-tools (adb) into sdk/. The TV
address comes from the TV environment variable (default 192.168.1.240:5555).
"""
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import urllib.request
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOLS = os.path.join(ROOT, "sdk", "android", "platform-tools")
ADB = os.path.join(TOOLS, "adb.exe" if os.name == "nt" else "adb")

TV = os.environ.get("TV", "192.168.1.240:5555")
if ":" not in TV:
    TV += ":5555"  # adb connect adds the port, but the serial needs it
os.environ["ANDROID_SERIAL"] = TV

# Pinned with checksums from Google's SDK repository
# (dl.google.com/android/repository/repository2-3.xml).
GOOGLE = "https://dl.google.com/android/repository/"
PLATFORM_TOOLS = {
    "linux": ("platform-tools_r37.0.3-linux.zip", "e1579b288a7ae4e9bc28dedec6a154d78b3c04ed"),
    "darwin": ("platform-tools_r37.0.3-darwin.zip", "d48920e2650321710b4d15d3acd9e277d59cd55b"),
    "win32": ("platform-tools_r37.0.3-win.zip", "7fea85bc18d0480bc81d3603952d666f49496e5a"),
}


def fetch():
    if sys.platform not in PLATFORM_TOOLS:
        sys.exit(f"No adb download for {sys.platform}. Put adb in {TOOLS}.")
    name, sha1 = PLATFORM_TOOLS[sys.platform]
    print("fetch   platform-tools (adb)", file=sys.stderr)
    parent = os.path.dirname(TOOLS)
    os.makedirs(parent, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".download.", dir=parent) as tmp:
        archive = os.path.join(tmp, name)
        # curl uses the system's certificates. Python from python.org on
        # macOS has none until "Install Certificates.command" is run.
        if shutil.which("curl"):
            subprocess.run(["curl", "-fL", "--progress-bar", "-o", archive, GOOGLE + name], check=True)
        else:
            urllib.request.urlretrieve(GOOGLE + name, archive)
        digest = hashlib.sha1()
        with open(archive, "rb") as f:
            for chunk in iter(lambda: f.read(1 << 20), b""):
                digest.update(chunk)
        if digest.hexdigest() != sha1:
            sys.exit(f"{name}: checksum mismatch, download again.")
        with zipfile.ZipFile(archive) as z:
            for info in z.infolist():
                path = z.extract(info, tmp)
                # zipfile drops the executable bit, which adb needs on Linux and macOS.
                mode = info.external_attr >> 16
                if mode & 0o111:
                    os.chmod(path, mode & 0o777)
        os.replace(os.path.join(tmp, "platform-tools"), TOOLS)


def path():
    """Returns the adb executable, downloading it when missing."""
    if not os.path.exists(ADB):
        fetch()
    return ADB


def run(*args):
    return subprocess.run([path(), *args], capture_output=True, encoding="utf-8", errors="replace")


def shell(*args, merge=False):
    """Runs a command on the TV and returns its output (with stderr when merge is set)."""
    p = subprocess.run(
        [path(), "shell", *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT if merge else subprocess.DEVNULL,
        encoding="utf-8",
        errors="replace",
    )
    return p.stdout.replace("\r", "")


def connect():
    """Connects to the TV, or exits with what to fix."""
    # adb over the network drops after the TV sleeps, so always reconnect.
    run("connect", TV)
    p = run("get-state")
    if p.stdout.strip() == "device":
        return
    if "unauthorized" in p.stdout + p.stderr:
        sys.exit("The TV is asking to allow debugging. Allow it with the remote, then run this again.")
    sys.exit(
        f"Can't reach the TV at {TV}. Check that it's on, on this network, and has network "
        "debugging on. When its address is different, set TV (see README)."
    )


if __name__ == "__main__":
    adb = path()
    if sys.argv[1:2] not in (["version"], ["connect"], ["disconnect"], ["kill-server"]):
        run("connect", TV)
    try:
        sys.exit(subprocess.run([adb, *sys.argv[1:]]).returncode)
    except KeyboardInterrupt:  # stopping adb logcat
        sys.exit(130)
