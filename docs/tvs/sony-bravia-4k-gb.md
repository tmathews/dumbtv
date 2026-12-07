# Sony Bravia 4K GB (2016)

The TV dumbtv is developed and tested on. Every feature works on it.

| Property | Value |
|---|---|
| `ro.product.model` | `BRAVIA 4K GB` |
| `ro.product.name` | `BRAVIA_ATV2_UC` |
| `ro.build.fingerprint` | `Sony/BRAVIA_ATV2_UC/BRAVIA_ATV2:9/PTT1.190515.001.S54/672201:user/release-keys` |
| `ro.boot.hardware` | `mt5891` (MediaTek MT5891) |
| Android | 9 |
| Firmware updates | None since 2020 |

## Sony-specific parts

These rely on Sony's system apps and won't work on other brands as is.

- **Input switching**: done by Sony's TV app, `com.sony.dtv.tvx`, through a
  `VIEW` intent on a passthrough or tuner channel URI. Regular apps can't
  switch inputs.
- **Connection state**: read from
  `content://com.sony.dtv.tvinput.external.provider/sony_external_input`,
  `connect_state` is 1 while a powered device is attached. Android's
  `getInputState()` reports every HDMI port as connected on this TV. A device
  that's powered off reads as disconnected.
- **Sleep timer**: a broadcast to `com.sony.dtv.timers`, the same one the
  remote's Sleep button sends. The timer is private to that app, so it can't
  be read or set directly.
- **Per-input settings**: Sony's panels `com.sony.dtv.base.picturesettings`,
  `.soundsettings` and `.screensettings`. Settings are stored per input and
  apply to the input on screen. The panel opens one second after the input
  switch, because a panel opened together with the switch applies to the old
  input.

## Debloat

`scripts/debloat.py` targets this TV's package list. Kept on purpose: the TV app and
input services, HDMI-CEC (Bravia Sync), remote and IR services, the keyboard,
WebView, tuner timers, the service menu, quick setup, and all MediaTek
packages.

## Privacy

- Public IPv6 addresses are assigned, so blocking internet access needs a
  MAC-based rule covering IPv4 and IPv6.
- Saved Wi-Fi networks can only be forgotten in Settings while in range.
  Removal from the command line needs root on Android 9.

## Power

No screensaver after debloat, so 60 minutes idle on the launcher or in
Settings puts the TV to sleep. While an input is on screen, Sony's power
options (idle TV standby, no-signal power off) apply instead.

## Recovery

When no home screen is set, either command restores one:

```sh
python3 scripts/adb.py shell cmd package set-home-activity com.android.tv.settings/com.sony.dtv.settings.MainSettings
python3 scripts/debloat.py restore com.google.android.leanbacklauncher
```

The first makes Sony Settings the home screen, the second brings back the
stock launcher.
