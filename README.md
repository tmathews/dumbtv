# dumbtv

dumbtv turns an Android TV back into a plain TV. It replaces the home screen
with a list of the TV's inputs, and it removes the apps, ads and telemetry a
TV doesn't need.

![The dumbtv home screen: a list of inputs in white text on black](docs/screenshot.png)

The home screen shows:

- **Inputs**: each port by name (HDMI 1, Video 1), with the label you gave it
  in Settings underneath. A filled circle means a powered device is plugged
  in.
- **Sleep Timer**: the same timer as the remote's Sleep button.
- **Settings**: the TV's own settings.

It was built for one TV, a 2016 Sony Bravia running Android TV 9. Other TVs
may need changes, and help with that is welcome (see
[Other TVs](#other-tvs)).

## What's in the project

- `launcher/`: the home screen app, written in Rust.
- `debloat.sh`: removes about 75 packages, and puts them back on request.
- `privacy-check.sh`: asks the TV what it's doing and warns about anything
  odd.
- `setup.sh`, `build.sh`, `env.sh`: download the toolchain, build the app
  and talk to the TV.

## Setup

You need a Linux computer with `rustup`, `curl`, `unzip` and `zip`, on the
same network as the TV.

### 1. Turn on network debugging on the TV

1. Open Settings, then Device Preferences, then About.
2. Select Build seven times. This unlocks Developer options.
3. In Developer options, turn on USB debugging and network debugging.

The first time your computer connects, the TV asks you to allow it.

### 2. Point the scripts at your TV

The scripts look for the TV at `192.168.1.240:5555`. When yours has another
address, set `TV` first:

```sh
export TV=192.168.1.50:5555
```

### 3. Install

```sh
./setup.sh            # download the Android toolchain into sdk/
./build.sh install    # build the launcher, install it, make it the home screen
./debloat.sh          # remove the bloat
./privacy-check.sh    # see what the TV says it's doing
```

`setup.sh` puts adb, the NDK, the build tools and a Java runtime in `sdk/`,
pinned and checksummed. The only thing it installs outside the project is the
`armv7-linux-androideabi` Rust target.

To run adb yourself, `source env.sh` first. It puts `adb` on your PATH,
already pointed at the TV.

## Using it

| Remote button | What it does |
|---|---|
| Up, Down | Move through the list |
| Select | Switch to the input, or open the item |
| Right (on an input) | Open the Picture, Sound or Screen settings for that input |
| Left or Back | Close that menu |
| Everything else | Works as usual (volume, Input, Home, Sleep) |

Picture, sound and screen settings are kept per input on this TV. The
launcher switches to the input first, then opens the settings panel, so you
change the right one.

## Debloat

`debloat.sh` removes streaming apps, Sony ads and demos, telemetry (Samba TV
content recognition, device agents, bug reporters), Google Play and Play
Services, the assistant, Chromecast and screen mirroring, the stock launchers
and the screensavers. The top of the script lists what it keeps on purpose,
such as the TV app, HDMI-CEC and the remote services.

To undo it:

```sh
./debloat.sh restore             # put everything back
./debloat.sh restore <package>   # put back one package
```

Nothing is deleted from the TV's storage. The packages are only removed for
the TV's user (`pm uninstall --user 0`), so a factory reset also brings
everything back, including the stock home screen. They may still appear in
Settings' app list.

## Privacy

Run:

```sh
./privacy-check.sh
```

It warns when Wi-Fi is on, scanning or has saved networks, when Bluetooth was
ever turned on, when a removed package is back, when an app can capture the
screen or audio, and when there are open connections to the internet. It also
lists each app's network traffic since boot.

This is the TV's own report, read without root. The firmware and Sony's
system services could hide activity from it, so check from outside the TV too:

- **Block the TV's internet at your router**, by MAC address, for both IPv4
  and IPv6. The TV gets public IPv6 addresses, so blocking its IPv4 address
  isn't enough. adb and these scripts keep working, because they only use the
  local network.
- **Watch your router's logs** (or a Pi-hole) for what the TV still tries to
  reach.
- **Forget saved Wi-Fi networks**, so a Wi-Fi radio turned on without your
  knowledge has nothing to join. In Settings, open Network & Internet, select
  the network and choose Forget network. Android 9 only lets you do this while
  the network is in range.

## Power

When the TV sits on the home screen or in Settings for 60 minutes, it goes to
sleep. While you watch an input, Sony's own power options decide when it turns
off (Settings, then Power, then idle TV standby and no-signal power off).

## Troubleshooting

- **"Signatures do not match" when you reinstall**: the TV only accepts
  updates signed with the key that first installed the app. That key is
  `launcher.keystore`, which isn't in git, so back it up. When it's lost, run
  `adb uninstall dev.dumbtv.launcher` and install again.
- **No home screen**: make Sony's Settings the home screen with
  `adb shell cmd package set-home-activity com.android.tv.settings/com.sony.dtv.settings.MainSettings`,
  or bring the stock launcher back with
  `./debloat.sh restore com.google.android.leanbacklauncher`.
- **An input shows an empty circle with a cable plugged in**: the device is
  off. HDMI only reports a connection while the device has power.
- **Logs**: `adb logcat -s dumbtv` shows the launcher's messages. JNI errors
  show up as ordinary `System.err` stack traces.

## Other TVs

dumbtv is developed and tested on this TV:

| | |
|---|---|
| Model | Sony Bravia, 2016 (`BRAVIA 4K GB`, `BRAVIA_ATV2_UC`) |
| Android | 9 (build `PTT1.190515.001.S54`) |
| Chip | MediaTek MT5891 |

These parts use Sony's own apps, so they won't work on other brands as is:

- Switching inputs (Sony's TV app, `com.sony.dtv.tvx`).
- The connection circles (Sony's input table).
- The sleep timer and the per-input settings panels.
- Most of the package list in `debloat.sh`.

Listing inputs, drawing the screen and the remote use standard Android, so
they should work on any Android TV. Other Sony Android TVs are the most likely
to work without changes, but none have been tested yet.

When you try it on another TV, please
[open a report](../../issues/new/choose) with what worked and what didn't,
even when everything worked. See [CONTRIBUTING.md](CONTRIBUTING.md) for how to
send changes.

## How the launcher works

`launcher/src/lib.rs` is the whole app. It's a `NativeActivity` with
`android:hasCode="false"`, so there's no Java, no dex and no Gradle. The APK is
the manifest plus `liblauncher.so`, built by `build.sh` with cargo, aapt2, zip,
zipalign and apksigner.

- **Home screen**: an activity with a `MAIN` + `HOME` + `DEFAULT` intent
  filter, made the default with `cmd package set-home-activity`.
- **Inputs**: `TvInputManager.getTvInputList()` over JNI. It keeps hardware
  inputs (ids ending in `/HW<n>`, which is also port order) that aren't hidden.
  `loadLabel()` gives the port's name and `loadCustomLabel()` your label.
- **Switching**: a `VIEW` intent on
  `TvContract.buildChannelUriForPassthroughInput(id)` for HDMI, composite and
  component, or `buildChannelsUriForInput(id)` for the tuner. Sony's TV app
  does the switching, because a regular app can't.
- **Connection circles**: Android's `getInputState()` says every HDMI port is
  connected on this TV. The launcher reads Sony's table instead,
  `content://com.sony.dtv.tvinput.external.provider/sony_external_input`,
  where `connect_state` is 1 while a powered device is attached. The tuner has
  no state, so it has no circle.
- **Sleep timer**: a broadcast to Sony's timers app, the same one the Sleep
  button sends. The timers app keeps the timer to itself, so the launcher can't
  show or set it directly.
- **Per-input settings**: Sony's panels (`com.sony.dtv.base.picturesettings`,
  `.soundsettings`, `.screensettings`). The launcher switches input, then opens
  the panel a second later. When both start together, the panel opens on the
  old input. The panel is started from the application context, so it opens
  over the TV app and Back returns there.
- **Drawing**: the launcher locks the window's buffer, fills it black and draws
  text with [fontdue](https://crates.io/crates/fontdue) and the TV's
  `/system/fonts/Roboto-Regular.ttf`. No GL.
- **Updates**: while on screen, it re-reads the inputs once a second and
  redraws only when something changed. This catches inputs that register a
  few seconds into boot, and cables being plugged in.

To change the look, edit the constants at the top of `lib.rs`.

## License

dumbtv is released under the [MIT License](LICENSE).
