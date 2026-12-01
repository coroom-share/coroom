#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
modules=/etc/modules-load.d/coroom-vhci.conf
rule=/etc/udev/rules.d/61-coroom-vhci.rules
input_rule=/etc/udev/rules.d/60-coroom-input.rules
units=/etc/systemd/user
copied=/usr/local/libexec/coroom-vhci-attach
attach=/sys/devices/platform/vhci_hcd.0/attach
if [ "$(id -u)" -ne 0 ]; then
    echo "Run it with sudo: sudo $0" >&2
    exit 1
fi
user_systemctl() {
    if [ -n "${SUDO_USER:-}" ] && [ "${SUDO_USER}" != "root" ]; then
        systemctl --user --machine="${SUDO_USER}@" "$@" >/dev/null 2>&1 || true
    fi
}
if [ "${1:-}" = "--remove" ]; then
    user_systemctl stop coroom-vhci.socket
    systemctl --global disable coroom-vhci.socket >/dev/null 2>&1 || true
    rm -f "$modules" "$rule" "$input_rule" "$copied" "$units/coroom-vhci.socket" "$units/coroom-vhci@.service"
    udevadm control --reload
    user_systemctl daemon-reload
    echo "Setup removed. vhci-hcd stays loaded until reboot (or: sudo modprobe -r vhci-hcd)."
    exit 0
fi
if [ -z "${SUDO_USER:-}" ] || [ "${SUDO_USER}" = "root" ]; then
    echo "Run it with sudo from your own user (not as root directly): the permission is for that user." >&2
    exit 1
fi
uid="$(id -u "${SUDO_USER}")"
cat > "$input_rule" <<'RULES'
KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"
KERNEL=="uhid", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uhid"
RULES
udevadm control --reload
udevadm trigger --subsystem-match=misc
echo "Virtual gamepads: /dev/uinput and /dev/uhid are open to the logged-in user (sign in again if they are not yet)."
if ! modinfo vhci-hcd >/dev/null 2>&1; then
    echo "This kernel has no vhci-hcd module (CONFIG_USBIP_VHCI_HCD): pass-through gamepads stay on the virtual HID bus." >&2
    exit 1
fi
if [ -x "$here/../../libexec/coroom-vhci-attach" ]; then
    files="$(cd "$here/../.." && pwd)"
    app="$(cd "$files/../../../.." && pwd)"
    helper="$app/current/active/files/libexec/coroom-vhci-attach"
    if [ ! -x "$helper" ]; then
        helper="$files/libexec/coroom-vhci-attach"
    fi
elif [ -x "$here/../target/release/coroom-vhci-attach" ]; then
    install -D -m 0755 "$here/../target/release/coroom-vhci-attach" "$copied"
    helper="$copied"
else
    echo "coroom-vhci-attach not found: run the script of the installed Flatpak or, in the repository, build it first with cargo build --release -p coroom-vhci-attach." >&2
    exit 1
fi
echo "vhci-hcd" > "$modules"
printf 'ACTION=="add", SUBSYSTEM=="platform", KERNEL=="vhci_hcd.0", RUN+="/usr/bin/chown %s %%S%%p/attach"\n' \
    "$uid" > "$rule"
mkdir -p "$units"
cat > "$units/coroom-vhci.socket" <<'UNIT'
[Unit]
Description=Attach Coroom gamepads as virtual USB devices (vhci-hcd)
[Socket]
ListenStream=%t/coroom-vhci/attach.sock
SocketMode=0600
DirectoryMode=0700
Accept=yes
[Install]
WantedBy=sockets.target
UNIT
cat > "$units/coroom-vhci@.service" <<UNIT
[Unit]
Description=Attach one Coroom gamepad as a virtual USB device
[Service]
ExecStart="$helper"
StandardInput=socket
StandardOutput=journal
StandardError=journal
NoNewPrivileges=yes
UNIT
udevadm control --reload
modprobe vhci-hcd
for _ in $(seq 1 50); do
    [ -e "$attach" ] && break
    sleep 0.1
done
if [ ! -e "$attach" ]; then
    echo "vhci-hcd is loaded but $attach does not exist" >&2
    exit 1
fi
chown "$uid" "$attach"
systemctl --global enable coroom-vhci.socket >/dev/null
user_systemctl daemon-reload
user_systemctl restart coroom-vhci.socket
echo "Done: Coroom can attach gamepads as virtual USB devices, also from the Flatpak and after reboots."
