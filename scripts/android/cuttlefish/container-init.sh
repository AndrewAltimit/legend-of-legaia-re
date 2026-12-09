#!/bin/bash
# Entry point of the Cuttlefish container (runs as root, then sleeps): the
# network taps the launcher expects, made in the container's own network
# namespace so the host's interfaces are untouched, and a user `cf` with the
# caller's uid (LEGAIA_CF_UID) in the groups that own /dev/kvm and the taps.
set -euo pipefail
for t in etap mtap wtap wifiap; do
    ip tuntap add dev "cvd-$t-01" mode tap group cvdnetwork vnet_hdr
    ip link set "cvd-$t-01" up
done
ip link add cvd-ebr type bridge
ip link set cvd-ebr up
ip link set cvd-etap-01 master cvd-ebr
ip addr add 192.168.98.1/24 brd + dev cvd-ebr
ip addr add 192.168.97.1/30 brd + dev cvd-mtap-01
uid="${LEGAIA_CF_UID:-1000}"
id -u cf >/dev/null 2>&1 || useradd -u "$uid" -o -m cf
kvm_gid="$(stat -c %g /dev/kvm)"
groupadd -o -g "$kvm_gid" hostkvm 2>/dev/null || true
usermod -aG cvdnetwork,kvm,hostkvm cf
touch /run/legaia-cf-ready
exec "$@"
