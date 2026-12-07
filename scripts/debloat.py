#!/usr/bin/env python3
"""Removes everything a dumb TV doesn't need from the Bravia (Android 9).

    python3 scripts/debloat.py                    remove the packages below
    python3 scripts/debloat.py restore            put them all back
    python3 scripts/debloat.py restore <pkg>...   put some back

`pm uninstall --user 0` hides a package from the only user without touching
the system partition: it stops running, its data is gone, and
`cmd package install-existing` (what restore does) brings it back. A factory
reset also brings everything back.

Deliberately kept: the TV app and its input services (com.sony.dtv.tvx,
tvinput.*), the TV provider, Settings and the Sony settings providers,
HDMI-CEC / Bravia Sync, the remote and IR services, audio output, heat
control, the keyboard (Wi-Fi passwords), WebView, tuner timers/recording,
the service menu, quick setup (needed after a factory reset), and anything
MediaTek, whose packages back the hardware.
"""
import sys

import adb

PACKAGES = [
    # Streaming and media apps
    "air.com.vudu.air.DownloaderTablet",
    "com.amazon.amazonvideo.livingroom",
    "com.netflix.ninja",
    "com.google.android.youtube.tv",
    "com.google.android.youtube.tvmusic",
    "com.google.android.videos",
    "com.google.android.play.games",
    "com.sony.dtv.osat.music",
    "com.sony.dtv.smartmediaapp",
    "com.sony.rvu",
    "com.sony.dtv.rvuapkdisabler",

    # Ads, promos, demos, manuals
    "com.sony.dtv.sonyselect",
    "com.sony.dtv.promos",
    "com.sony.dtv.smarthelp",
    "com.sony.dtv.imanual",
    "com.sony.dtv.customersupport",
    "com.sony.dtv.multiscreendemo",
    "com.sony.dtv.demomode",
    "com.sony.dtv.demosupport",

    # Telemetry, viewing tracking, bug reporting, remote access
    "tv.samba.ssm",                       # Samba TV: content recognition
    "com.qterics.da.product",             # device agent
    "com.sony.dtv.da.service",
    "com.sony.dtv.sonybugreportsys",
    "com.google.android.tv.bugreportsender",
    "com.google.android.feedback",
    "com.sony.dtv.remoteaccess",
    "com.uei.quicksetsdk.sony",
    "com.sony.dtv.systemupdate",          # no firmware since 2020; polls Sony

    # Old launchers, recommendations, screensaver
    "com.google.android.leanbacklauncher",
    "com.google.android.tvlauncher",
    "com.sony.dtv.tvlaunchercustomizer",
    "com.sony.dtv.tvxlauncher.programguide",
    "com.google.android.tvrecommendations",
    "com.google.android.backdrop",        # screensaver
    "com.android.dreams.basic",           # "Colors" screensaver

    # Voice assistant and accessibility speech
    "com.google.android.katniss",
    "com.google.android.speech.pumpkin",
    "com.sony.dtv.voicerecognitionconfirmation",
    "com.google.android.marvin.talkback",
    "com.google.android.tts",

    # Casting, mirroring, DLNA, browser, phone-control APIs
    "com.google.android.apps.mediashell", # Chromecast built-in
    "com.google.android.tv.remote.service",
    "screnmirroring.com",
    "com.sony.dtv.networkapp.wifidirect",
    "com.sony.dtv.dialservice",
    "com.sony.dtv.discovery",
    "com.sonyericsson.dlna",
    "com.sony.huey.dlna.module",
    "com.sony.huey.dlna.renderersettings",
    "com.sony.dtv.homenetwork",
    "com.sony.dtv.webapi.core",
    "com.sony.dtv.bivlinfo",
    "com.sony.dtv.browser.ceb",
    "com.sony.dtv.browser.webappruntime",
    "com.sony.dtv.browser.webappruntimeextension",
    "com.sony.dtv.browser.webappservice",
    "com.vewd.core.service",
    "com.sony.dtv.b2b.webappruntimedrm",
    "com.sony.dtv.b2b.noderuntime.normal",
    "com.sony.dtv.b2b.noderuntime.privilege",
    "com.sony.dtv.actionmenu.plugin.harmony",
    "com.sony.dtv.scrums.action",
    "com.sony.dtv.tvdotactiondevicecontrol",
    "com.sony.dtv.smarthomesettings",

    # Google Play and services: the account, sync and store machinery
    "com.android.vending",
    "com.google.android.gms",
    "com.google.android.gsf",
    "com.google.android.backuptransport",
    "com.google.android.partnersetup",
    "com.google.android.onetimeinitializer",
    "com.google.android.syncadapters.calendar",
    "com.google.android.syncadapters.contacts",
    "com.google.android.sss.authbridge",
    "android.autoinstalls.config.sony.bravia",
    "com.android.printspooler",
]

SCREENSAVER = ["screensaver_enabled", "screensaver_activate_on_sleep", "screensaver_activate_on_dock"]


def each(packages, *command):
    for pkg in packages:
        lines = adb.shell(*command, pkg, merge=True).strip().splitlines()
        print(f"{pkg:<50} {lines[-1] if lines else ''}")


def mem_available():
    for line in adb.shell("cat", "/proc/meminfo").splitlines():
        if line.startswith("MemAvailable:"):
            return int(line.split()[1]) // 1024
    return "?"


def remove():
    before = mem_available()
    each(PACKAGES, "pm", "uninstall", "-k", "--user", "0")
    # No screensavers left, so switch the feature off: idle on the launcher goes
    # straight to sleep after the screen-off timeout instead of looking for one.
    for key in SCREENSAVER:
        adb.shell("settings", "put", "secure", key, "0")
    # Don't let Android switch Wi-Fi back on by itself near a saved network.
    adb.shell("settings", "put", "global", "wifi_wakeup_enabled", "0")
    print(f"\nMemAvailable before: {before} MB. Reboot (python3 scripts/adb.py reboot) for the full effect.")


def restore(packages):
    each(packages or PACKAGES, "cmd", "package", "install-existing")
    if not packages:
        for key in SCREENSAVER:
            adb.shell("settings", "put", "secure", key, "1")
        adb.shell("settings", "put", "global", "wifi_wakeup_enabled", "1")


if __name__ == "__main__":
    args = sys.argv[1:]
    if args and args[0] != "restore":
        sys.exit(__doc__.split("\n\n")[1])
    adb.connect()
    if args:
        restore(args[1:])
    else:
        remove()
