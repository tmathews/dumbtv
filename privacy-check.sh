#!/usr/bin/env bash
# Reports what the TV says it is doing: radios, network traffic and open
# connections, which apps could capture the screen or audio, and whether the
# debloated packages are still gone. Prints WARN lines and exits 1 if anything
# looks wrong.
#
# This is the TV's own account of itself, read over adb without root. It
# can't see inside Sony's or MediaTek's system services or the firmware, which
# could hide activity from all of it. The real check is outside the TV: block
# its internet at the router and look at the router's logs (see README).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")" && pwd)
source "$ROOT/env.sh"
exec python3 - "$ROOT/debloat.sh" <<'EOF'
import ipaddress, re, socket, struct, subprocess, sys

def adb(*args):
    return subprocess.run(["adb", "shell", *args], capture_output=True, text=True).stdout.replace("\r", "")

warnings = 0
def ok(msg): print(f"  ok    {msg}")
def info(msg): print(f"        {msg}")
def warn(msg):
    global warnings
    warnings += 1
    print(f"  WARN  {msg}")
def section(title): print(f"\n{title}")

uptime = adb("uptime").strip()
print(f"TV {adb('getprop', 'ro.product.model').strip()}, {uptime.split(',')[0]}. Counts below are since boot.")

# --- Radios -----------------------------------------------------------------
section("Wi-Fi")
wifi = adb("dumpsys", "wifi")
m = re.search(r"Wi-Fi is (\w+)", wifi)
(ok if m and m[1] == "disabled" else warn)(f"Wi-Fi is {m[1] if m else 'unknown'}")
# The scanning service's log has every scan request, Android's or an app's.
scans = re.findall(r"^(\S+) - add\w*Scan\w*Request: ClientInfo\[uid=(\d+)", adb("dumpsys", "wifiscanner"), re.M)
if scans:
    warn(f"{len(scans)} scans, last at {scans[-1][0]}")
else:
    ok("0 scans")
saved = re.findall(r'^ID: \d+ SSID: "(.*?)"', wifi, re.M)
(warn if saved else ok)(f"{len(saved)} saved networks" + (f": {', '.join(saved)}" if saved else ""))
for key, label in [("wifi_scan_always_enabled", "scanning while off"), ("wifi_wakeup_enabled", "turning itself back on")]:
    value = adb("settings", "get", "global", key).strip()
    (ok if value in ("0", "null") else warn)(f"{label}: {'off' if value in ('0', 'null') else 'ON'}")

section("Bluetooth")
bt = adb("dumpsys", "bluetooth_manager")
(ok if re.search(r"enabled: false", bt) else warn)("Bluetooth is " + ("off" if "enabled: false" in bt else "ON"))
if "never enabled" in bt:
    ok("never enabled")
else:
    warn("has been enabled")

# --- Apps ---------------------------------------------------------------------
section("Debloat")
installed = {l.split(":", 1)[1] for l in adb("pm", "list", "packages").split() if l.startswith("package:")}
script = open(sys.argv[1]).read()
removed = re.findall(r"^\s+([a-z][\w.]+)", script.split("PACKAGES=(", 1)[1].split("\n)", 1)[0], re.M)
back = [p for p in removed if p in installed]
(warn if back else ok)(f"{len(removed) - len(back)}/{len(removed)} removed packages still gone" + (f"; back: {', '.join(back)}" if back else ""))
saver = adb("settings", "get", "secure", "screensaver_enabled").strip()
(ok if saver == "0" else warn)(f"screensaver {'off' if saver == '0' else 'ON'}")

section("Capture permissions (ordinary apps; system services don't need them)")
packages = adb("dumpsys", "package", "packages")
holders = {}
for block in re.split(r"\n  Package \[", packages)[1:]:
    name = block.split("]", 1)[0]
    if name not in installed:
        continue
    for perm in re.findall(r"android\.permission\.(READ_FRAME_BUFFER|CAPTURE_\w+|RECORD_AUDIO): granted=true", block):
        holders.setdefault(perm, set()).add(name)
expected = {("RECORD_AUDIO", "com.google.android.inputmethod.latin")}  # keyboard voice typing
for perm in ["READ_FRAME_BUFFER", "CAPTURE_VIDEO_OUTPUT", "CAPTURE_SECURE_VIDEO_OUTPUT", "CAPTURE_AUDIO_OUTPUT", "CAPTURE_TV_INPUT", "RECORD_AUDIO"]:
    names = sorted(holders.get(perm, ()))
    unexpected = [n for n in names if (perm, n) not in expected]
    (warn if unexpected else ok)(f"{perm}: {', '.join(names) or 'nobody'}")

# --- Network ------------------------------------------------------------------
uid_names = {"0": "root", "1000": "system", "1020": "mdnsd", "1051": "dns", "2000": "adb (this check)"}
for line in adb("pm", "list", "packages", "-U").splitlines():
    m = re.match(r"package:(\S+) uid:(\d+)", line)
    if m and m[2] not in uid_names:
        uid_names[m[2]] = m[1]
def who(uid): return uid_names.get(uid, f"uid {uid}")

section("Traffic by app (bytes received / sent, all interfaces but loopback)")
totals = {}
for line in adb("cat", "/proc/net/xt_qtaguid/stats").splitlines()[1:]:
    f = line.split()
    if len(f) > 8 and f[1] != "lo" and f[2] == "0x0":
        rx, tx = totals.get(f[3], (0, 0))
        totals[f[3]] = (rx + int(f[5]), tx + int(f[7]))
for uid, (rx, tx) in sorted(totals.items(), key=lambda t: -sum(t[1])):
    info(f"{rx:>12,} / {tx:<12,} {who(uid)}")

section("Connections")
local_nets = [ipaddress.ip_network(n) for n in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "fe80::/10", "fc00::/7")]
for m in re.finditer(r"inet6 ([0-9a-f:]+)/(\d+) scope global", adb("ip", "-6", "addr")):
    local_nets.append(ipaddress.ip_interface(f"{m[1]}/{m[2]}").network)  # the LAN's own IPv6 prefix

def parse(hexaddr, v6):
    ip, port = hexaddr.split(":")
    if v6:
        raw = bytes.fromhex(ip)
        raw = b"".join(raw[i:i + 4][::-1] for i in range(0, 16, 4))
        addr = ipaddress.ip_address(raw)
        if addr.ipv4_mapped:
            addr = addr.ipv4_mapped
    else:
        addr = ipaddress.ip_address(socket.inet_ntoa(struct.pack("<I", int(ip, 16))))
    return addr, int(port, 16)

def is_local(addr):
    return addr.is_loopback or addr.is_unspecified or addr.is_multicast or any(addr in n for n in local_nets if n.version == addr.version)

seen = set()
for proto in ("tcp", "tcp6", "udp", "udp6"):
    for line in adb("cat", f"/proc/net/{proto}").splitlines()[1:]:
        f = line.split()
        (laddr, lport), (raddr, rport) = parse(f[1], proto.endswith("6")), parse(f[2], proto.endswith("6"))
        state, uid = f[3], f[7]
        if laddr.is_loopback:
            continue
        kind = "udp" if proto.startswith("udp") else {"0A": "listen", "01": "open"}.get(state)
        if kind is None:
            continue  # closing/waiting TCP states
        key = (kind, lport, str(raddr), rport, uid)
        if key in seen:
            continue
        seen.add(key)
        if kind == "open" and not is_local(raddr):
            warn(f"internet: {raddr} port {rport} from {who(uid)}")
        elif kind == "open":
            info(f"lan:      {raddr} port {rport} from {who(uid)}")
        else:
            info(f"{kind}:   {'' if kind == 'udp' else ' '}port {lport} by {who(uid)}")

print(f"\n{warnings} warning{'s' if warnings != 1 else ''}.")
sys.exit(1 if warnings else 0)
EOF
