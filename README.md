# dumbtv

A home screen for a 2016 Sony Bravia (Android TV 9) with nothing in it: the
TV's inputs, then the Sleep Timer and Settings. White text on black; the selected row is white and
centered, the rest dimmed. Each input shows its port name, with the label you
gave it in Settings small underneath, and a circle that's filled while a
powered device is plugged in. Plus a script that strips the TV down to what a
dumb TV needs.

```
     Cable/Antenna
   ○ HDMI 2
     NSW2
   ● HDMI 3/ARC
     PC
   ○ HDMI 4          ← selected, white
   ○ Video 1
     Sleep Timer
     Settings
```

## Setup

```sh
./setup.sh            # Android SDK pieces into sdk/, Android target into rustup
./build.sh install    # build, install on the TV, make it the home screen
./debloat.sh          # remove the bloat (see below)
./privacy-check.sh    # what the TV says it is doing
```

Needs `rustup`, `curl`, `unzip` and `zip`. Everything Android (adb, NDK,
build-tools, android.jar, a Java runtime for apksigner) goes in `sdk/`,
pinned and checksummed; the only thing installed outside the project is the
`armv7-linux-androideabi` Rust target.

The TV is found at `192.168.1.240:5555`; set `TV=host:port` to change it. It
needs network debugging on (Settings → Device Preferences → About, press Build
seven times, then Developer options → USB/network debugging), and the first
connection asks for approval on the TV. `source env.sh` puts `adb` on your
PATH, already pointed at the TV.

## The launcher

`launcher/src/lib.rs` is the whole app. It's a `NativeActivity` with
`android:hasCode="false"`, so there's no Java, no dex and no Gradle: the APK
is the manifest plus `liblauncher.so`, built by `build.sh` with cargo, aapt2,
zip, zipalign and apksigner. What it takes to be a TV launcher:

- **Be a home screen**: an activity with a `MAIN` + `HOME` + `DEFAULT`
  intent filter, then `cmd package set-home-activity` (or disabling the
  other launchers).
- **List the inputs**: `TvInputManager.getTvInputList()` over JNI, keeping
  hardware inputs (ids ending in `/HW<n>`, which is also port order) that
  aren't hidden. `loadLabel()` is the port's name, `loadCustomLabel()` the
  label you set in Settings.
- **Switch input**: start a `VIEW` intent on
  `TvContract.buildChannelUriForPassthroughInput(id)` (HDMI, composite,
  component) or `buildChannelsUriForInput(id)` (the tuner). Sony's TV app,
  `com.sony.dtv.tvx`, does the switching; a regular app can't.
- **Settings**: a `android.settings.SETTINGS` intent.
- **Sleep timer**: a broadcast to Sony's timers app, the same thing the
  remote's Sleep button sends: a toast with the timer, and each press while
  it's up moves to the next time. The timer lives in the timers app's own
  preferences, so the launcher can't show or set it directly.
- **Per-input settings**: Right on an input opens a submenu of Sony's own
  panels (`com.sony.dtv.base.picturesettings`, `.soundsettings`,
  `.screensettings`). Picture, sound and screen settings are kept per input and apply to whatever is
  showing, so the launcher switches to the input first and opens the panel a
  second later, once the TV app has switched. Starting both together doesn't
  work: the panel opens on the old input and the TV app only switches when
  it closes. The panel is started from the application context, not the
  activity, so it opens over the TV app and Back returns there; Android
  sends whatever the home activity starts back to the home screen.
  Left or Back closes the submenu.
- **Draw**: lock the window's buffer, fill it black, draw the labels with
  [fontdue](https://crates.io/crates/fontdue) and the TV's own
  `/system/fonts/Roboto-Regular.ttf`. No GL.
- **Remote**: up/down/left/right/select from the input queue. Back is swallowed;
  everything else (volume, Input, Home…) goes to the system.

While it's on screen it re-reads the inputs once a second and redraws only on
change. That covers the inputs registering a few seconds into boot, and
cables being plugged in. Android's `getInputState()` claims every HDMI port is
connected on this TV, so connection comes from Sony's own table instead,
`content://com.sony.dtv.tvinput.external.provider/sony_external_input`
(`connect_state` is 1 while a powered device is attached). A device that's
off shows an empty circle even with its cable in; that's HDMI, not the
launcher. The tuner has no state, so no circle.

To tweak the look, see the constants at the top of `lib.rs`.

## Debloat

`debloat.sh` removes ~75 packages: streaming apps, Sony ads/demos/help,
telemetry (Samba TV content recognition, device agents, bug reporters),
Google Play and Play Services, the assistant, Chromecast/mirroring/DLNA, the
stock launchers and the screensavers (and switches the screensaver off). The
top of the script lists what's deliberately kept.

It uses `pm uninstall --user 0`, which doesn't touch the read-only system
partition: the packages stop existing for the TV's user but stay on disk,
and may still show up in Settings' app list.

```sh
./debloat.sh restore             # put everything back
./debloat.sh restore <package>   # or just one
```

A factory reset also puts everything back (and the stock launcher with it).

## Privacy

`./privacy-check.sh` asks the TV what it's doing and warns about anything
off: Wi-Fi on, scanning or with saved networks; Bluetooth ever enabled;
debloated packages back; ordinary apps able to capture the screen or audio;
and open connections to the internet. It also lists traffic per app since
boot.

That's the TV's own account, read without root. Sony's and MediaTek's system
services and the firmware could do anything and hide it from adb, so the
check that counts is outside the TV:

- **Block its internet at the router**, by MAC address, IPv4 and IPv6 (it
  gets public IPv6 addresses, so blocking 192.168.1.240 isn't enough). The
  LAN still works, so adb and everything here keep working. Nothing used
  here needs the internet; the clock can come from the broadcast.
- **Watch the router's logs** (or a Pi-hole) for what it still tries to
  reach.
- **Forget saved Wi-Fi networks**, so a Wi-Fi radio switched on behind your
  back has nothing to join. Android 9 only lets root remove them from the
  command line; in Settings a network can only be forgotten while it's in
  range (Network & Internet → the network → Forget network).

## Power

With no screensaver, idling 60 minutes on the launcher or in Settings puts
the TV to sleep. While watching an input, Sony's Settings → Power options
(idle TV standby, no-signal power off) decide when it turns off.

## If something breaks

- **Rebuilds won't install** ("signatures do not match"): `launcher.keystore`
  signs the APK and isn't in git. If it's lost, `adb uninstall
  dev.dumbtv.launcher` and install again.
- **No home screen**: `adb shell cmd package set-home-activity
  com.android.tv.settings/com.sony.dtv.settings.MainSettings` makes Sony
  Settings the home screen, or `./debloat.sh restore
  com.google.android.leanbacklauncher` brings the stock one back.
- **Logs**: `adb logcat -s dumbtv` for the launcher's own messages; JNI
  exceptions show up as ordinary `System.err` stack traces.
