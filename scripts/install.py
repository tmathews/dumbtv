#!/usr/bin/env python3
"""Installs the launcher on the TV and makes it the home screen.

    python3 scripts/install.py [dumbtv-launcher.apk]

Without an argument, installs build/dumbtv-launcher.apk from build.sh.
"""
import os
import sys

import adb

HOME = "dev.dumbtv.launcher/android.app.NativeActivity"

apk = sys.argv[1] if len(sys.argv) > 1 else os.path.join(adb.ROOT, "build", "dumbtv-launcher.apk")
if not os.path.isfile(apk):
    sys.exit(f"No APK at {apk}. Download dumbtv-launcher.apk from the releases and pass its path.")

adb.connect()
p = adb.run("install", "-r", apk)
print((p.stdout + p.stderr).strip())
if p.returncode != 0:
    if "INSTALL_FAILED_UPDATE_INCOMPATIBLE" in p.stdout + p.stderr:
        sys.exit(
            "\nThe installed launcher was signed with a different key. Remove it, then install again:\n"
            "    python3 scripts/adb.py uninstall dev.dumbtv.launcher"
        )
    sys.exit(1)
print(adb.shell("cmd", "package", "set-home-activity", HOME, merge=True).strip())
