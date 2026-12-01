#!/usr/bin/env bash
set -euo pipefail

dev="${NETEM_DEV:-lo}"
loss="${NETEM_LOSS:-2%}"
delay="${NETEM_DELAY:-10ms}"
jitter="${NETEM_JITTER:-5ms}"

if ! command -v tc >/dev/null 2>&1; then
    echo "error: \`tc\` is missing (iproute2 package)" >&2
    exit 1
fi

profile() {
    case "$1" in
        lan)
            tc qdisc replace dev "$dev" root netem delay 1ms
            ;;
        good)
            tc qdisc replace dev "$dev" root netem loss 0.5% delay 15ms 3ms
            ;;
        medium)
            tc qdisc replace dev "$dev" root netem loss 2% delay 30ms 10ms
            ;;
        bad)
            tc qdisc replace dev "$dev" root netem loss 5% delay 60ms 20ms reorder 1%
            ;;
        bottleneck)
            tc qdisc replace dev "$dev" root handle 1: netem delay 10ms
            tc qdisc replace dev "$dev" parent 1:1 handle 10: tbf rate 8mbit burst 32kbit latency 200ms
            ;;
        *)
            echo "error: unknown profile '$1' (lan, good, medium, bad, bottleneck)" >&2
            exit 2
            ;;
    esac
    echo "netem with profile $1 on $dev"
}

case "${1:-}" in
    apply)
        tc qdisc replace dev "$dev" root netem loss "$loss" delay "$delay" "$jitter"
        echo "netem active on $dev: loss $loss, delay $delay ± $jitter"
        ;;
    profile)
        profile "${2:-}"
        ;;
    profiles)
        echo "lan good medium bad bottleneck"
        ;;
    clear)
        if tc qdisc show dev "$dev" | grep -q -E 'netem|tbf'; then
            tc qdisc del dev "$dev" root
            echo "netem removed from $dev"
        else
            echo "no netem on $dev"
        fi
        ;;
    status)
        tc qdisc show dev "$dev"
        ;;
    *)
        echo "usage: $0 apply|profile PROFILE|profiles|clear|status" >&2
        exit 2
        ;;
esac
