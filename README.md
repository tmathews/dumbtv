# dumbtv

A minimal home screen and debloat tools that turn an Android TV back into a
plain TV.

![The dumbtv home screen: a list of inputs in white text on black](docs/screenshot.png)

## Features

- **Input list**: each input by port name, with configurable labeling. A
  filled circle indicates a powered device plugged in.
- **Per-input settings**: picture, sound and screen settings for any input,
  from the list.
- **Sleep timer** and **Settings** entries.
- **Debloat**: removes streaming apps, ads, telemetry, Google Play, the
  assistant, casting and screensavers. Fully reversible.
- **Privacy check**: reports radios, network connections, traffic per app and
  apps able to capture the screen or audio.

## Supported TVs

Developed and tested on a 2016 Sony Bravia (Android TV 9). Input switching,
connection state, the sleep timer and per-input settings use Sony's system
apps. Other Sony Android TVs are likely to work, other brands need changes.

Details per TV are in [docs/tvs](docs/tvs). Reports from other TVs are
welcome, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Setup

Requirements: Python 3.8 or later (Linux, macOS or Windows), and the TV on
the same network.

Enable network debugging on the TV: Settings, Device Preferences, About,
select Build seven times, then turn on USB and network debugging in Developer
options. The TV asks to approve the first connection.

The default TV address is `192.168.1.240:5555`. Override with:

```sh
export TV=192.168.1.50:5555       # Linux, macOS
$env:TV = "192.168.1.50:5555"     # Windows PowerShell
```

Download `dumbtv-launcher.apk` from [Releases](../../releases), then install
with:

```sh
python3 scripts/install.py dumbtv-launcher.apk   # install the launcher as the home screen
python3 scripts/debloat.py                        # remove bloat
python3 scripts/privacy-check.py                  # report what the TV is doing
```

On Windows, use `python` instead of `python3`. The first run downloads adb
into `sdk/`.

`python3 scripts/adb.py <command>` runs adb on the TV.

## Building

Building is Linux only. Requirements: `rustup`, `curl`, `unzip`, `zip` and
Python 3.

```sh
scripts/setup.sh            # download the Android toolchain into sdk/
scripts/build.sh install    # build and install the launcher
```

`source scripts/env.sh` puts `adb` on your PATH, pointed at the TV.

## Controls

| Button | Action |
|---|---|
| Up, Down | Move |
| Select | Switch input, or open the entry |
| Right | Per-input settings menu |
| Left, Back | Close the menu |

Other buttons (volume, Input, Home, Sleep) behave as normal.

## Debloat

Packages are removed for the TV's user only (`pm uninstall --user 0`), so
nothing is deleted from storage. The top of `scripts/debloat.py` lists what's
kept on purpose.

Undo with:

```sh
python3 scripts/debloat.py restore             # restore everything
python3 scripts/debloat.py restore <package>   # restore one package
```

A factory reset also restores everything.

## Privacy

`scripts/privacy-check.py` reports what the TV says about itself, without root. The
firmware can hide activity from it, so also:

- Block the TV's internet at the router, by MAC address, for IPv4 and IPv6.
  adb and these scripts only need the local network.
- Watch the router's logs (or a Pi-hole) for connection attempts.
- Forget saved Wi-Fi networks.

## Troubleshooting

- **"Signatures do not match" on reinstall**: updates must be signed with
  the same key as the installed launcher. Releases and your own builds use
  different keys. Run `python3 scripts/adb.py uninstall dev.dumbtv.launcher`
  and install again.
- **Own builds**: signed with `launcher.keystore`, which isn't in git. Back
  it up.
- **Empty circle with a cable plugged in**: the device is powered off.
- **Logs**: `python3 scripts/adb.py logcat -s dumbtv`.
- **No home screen**: see the TV's page in [docs/tvs](docs/tvs).
