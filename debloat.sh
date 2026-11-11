#!/usr/bin/env bash
# Removes everything a dumb TV doesn't need from the Bravia (Android 9).
#
#   ./debloat.sh            remove the packages below
#   ./debloat.sh restore    put them all back
#   ./debloat.sh restore <pkg>...
#
# `pm uninstall --user 0` hides a package from the only user without touching
# the system partition: it stops running, its data is gone, and
# `cmd package install-existing` (what restore does) brings it back. A factory
# reset also brings everything back.
#
# Deliberately kept: the TV app and its input services (com.sony.dtv.tvx,
# tvinput.*), the TV provider, Settings and the Sony settings providers,
# HDMI-CEC / Bravia Sync, the remote and IR services, audio output, heat
# control, the keyboard (Wi-Fi passwords), WebView, tuner timers/recording,
# the service menu, quick setup (needed after a factory reset), and anything
# MediaTek, whose packages back the hardware.
set -uo pipefail
source "$(cd "$(dirname "$0")" && pwd)/env.sh"

PACKAGES=(
    # Streaming and media apps
    air.com.vudu.air.DownloaderTablet
    com.amazon.amazonvideo.livingroom
    com.netflix.ninja
    com.google.android.youtube.tv
    com.google.android.youtube.tvmusic
    com.google.android.videos
    com.google.android.play.games
    com.sony.dtv.osat.music
    com.sony.dtv.smartmediaapp
    com.sony.rvu
    com.sony.dtv.rvuapkdisabler

    # Ads, promos, demos, manuals
    com.sony.dtv.sonyselect
    com.sony.dtv.promos
    com.sony.dtv.smarthelp
    com.sony.dtv.imanual
    com.sony.dtv.customersupport
    com.sony.dtv.multiscreendemo
    com.sony.dtv.demomode
    com.sony.dtv.demosupport

    # Telemetry, viewing tracking, bug reporting, remote access
    tv.samba.ssm                          # Samba TV: content recognition
    com.qterics.da.product                # device agent
    com.sony.dtv.da.service
    com.sony.dtv.sonybugreportsys
    com.google.android.tv.bugreportsender
    com.google.android.feedback
    com.sony.dtv.remoteaccess
    com.uei.quicksetsdk.sony
    com.sony.dtv.systemupdate             # no firmware since 2020; polls Sony

    # Old launchers, recommendations, screensaver
    com.google.android.leanbacklauncher
    com.google.android.tvlauncher
    com.sony.dtv.tvlaunchercustomizer
    com.sony.dtv.tvxlauncher.programguide
    com.google.android.tvrecommendations
    com.google.android.backdrop           # screensaver
    com.android.dreams.basic              # "Colors" screensaver

    # Voice assistant and accessibility speech
    com.google.android.katniss
    com.google.android.speech.pumpkin
    com.sony.dtv.voicerecognitionconfirmation
    com.google.android.marvin.talkback
    com.google.android.tts

    # Casting, mirroring, DLNA, browser, phone-control APIs
    com.google.android.apps.mediashell    # Chromecast built-in
    com.google.android.tv.remote.service
    screnmirroring.com
    com.sony.dtv.networkapp.wifidirect
    com.sony.dtv.dialservice
    com.sony.dtv.discovery
    com.sonyericsson.dlna
    com.sony.huey.dlna.module
    com.sony.huey.dlna.renderersettings
    com.sony.dtv.homenetwork
    com.sony.dtv.webapi.core
    com.sony.dtv.bivlinfo
    com.sony.dtv.browser.ceb
    com.sony.dtv.browser.webappruntime
    com.sony.dtv.browser.webappruntimeextension
    com.sony.dtv.browser.webappservice
    com.vewd.core.service
    com.sony.dtv.b2b.webappruntimedrm
    com.sony.dtv.b2b.noderuntime.normal
    com.sony.dtv.b2b.noderuntime.privilege
    com.sony.dtv.actionmenu.plugin.harmony
    com.sony.dtv.scrums.action
    com.sony.dtv.tvdotactiondevicecontrol
    com.sony.dtv.smarthomesettings

    # Google Play and services: the account, sync and store machinery
    com.android.vending
    com.google.android.gms
    com.google.android.gsf
    com.google.android.backuptransport
    com.google.android.partnersetup
    com.google.android.onetimeinitializer
    com.google.android.syncadapters.calendar
    com.google.android.syncadapters.contacts
    com.google.android.sss.authbridge
    android.autoinstalls.config.sony.bravia
    com.android.printspooler
)

if [[ ${1:-} == restore ]]; then
    shift
    for pkg in "${@:-${PACKAGES[@]}}"; do
        printf '%-50s ' "$pkg"; adb shell cmd package install-existing "$pkg" 2>&1 | tail -1
    done
    if [[ $# -eq 0 ]]; then
        for key in screensaver_enabled screensaver_activate_on_sleep screensaver_activate_on_dock; do
            adb shell settings put secure $key 1
        done
        adb shell settings put global wifi_wakeup_enabled 1
    fi
    exit
fi

before=$(adb shell cat /proc/meminfo | awk '/MemAvailable/ {print int($2/1024)}')
for pkg in "${PACKAGES[@]}"; do
    printf '%-50s ' "$pkg"; adb shell pm uninstall -k --user 0 "$pkg" 2>&1 | tail -1
done
# No screensavers left, so switch the feature off: idle on the launcher goes
# straight to sleep after the screen-off timeout instead of looking for one.
adb shell settings put secure screensaver_enabled 0
adb shell settings put secure screensaver_activate_on_sleep 0
adb shell settings put secure screensaver_activate_on_dock 0
# Don't let Android switch Wi-Fi back on by itself near a saved network.
adb shell settings put global wifi_wakeup_enabled 0

echo
echo "MemAvailable before: ${before} MB. Reboot (adb reboot) for the full effect."
