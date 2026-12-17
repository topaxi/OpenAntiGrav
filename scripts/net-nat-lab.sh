#!/usr/bin/env bash
# A lobby, a host and a guest on one machine, the host and the guest each behind a router of
# its own, to run player-hosted races through (docs/networking/online-lobby.md, part 19).
#
#   scripts/net-nat-lab.sh HOST_ROUTER GUEST_ROUTER COMMAND [ARG...]
#
# Runs COMMAND with the network namespaces `lobby` (203.0.113.1, 2001:db8::1), `host` and
# `guest` up; reach one with `ip netns exec NAME ...`. A router is one of:
#
#   cone     one outside port per socket, another number than inside; lets in who was sent to
#   strict   a new outside port per destination; lets in who was sent to
#   open     as cone, and UDP port 4435 is forwarded to the machine behind it
#   v6only   cone, with IPv4 going nowhere
#   same     (guest only) the guest is behind the host's router
#
# IPv6 is never translated: a router lets in who was sent to, `open` port 4435 as well.
# NAT_UDP_TIMEOUT sets how long the routers remember a quiet UDP flow, in seconds (default 30).
# Inside COMMAND, `ip netns exec guest-router ip addr ...` moves the guest to another address.
#
# No root: everything is in a user namespace of its own, and this machine's firewall and
# interfaces are not touched. Needs `unshare`, `ip` and `nft`.
set -euo pipefail

if [ -z "${OAG_NAT_LAB:-}" ]; then
  [ $# -ge 3 ] || { sed -n '2,/^set /p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 2; }
  # A process namespace too, so nothing started inside outlives the command.
  exec env OAG_NAT_LAB=1 unshare --user --map-root-user --net --mount --pid --fork \
    --mount-proc --kill-child "$0" "$@"
fi

host_router=$1 guest_router=$2
shift 2
timeout_s=${NAT_UDP_TIMEOUT:-30}

mount -t tmpfs lab /run
mkdir -p /run/netns
sysctl -qw net.ipv6.conf.default.accept_dad=0 net.ipv6.conf.all.accept_dad=0

# One segment stands for the internet.
ip link add internet type bridge
ip link set internet up
ip link set lo up

join() { # NAME V4 V6: a namespace on the internet
  ip netns add "$1"
  ip -n "$1" link set lo up
  ip link add "w-$1" type veth peer name wan netns "$1"
  ip link set "w-$1" master internet up
  ip -n "$1" addr add "$2/24" dev wan
  ip -n "$1" addr add "$3/64" dev wan nodad
  ip -n "$1" link set wan up
}

router() { # NAME KIND V4 V6 LAN_V4 LAN_V6
  local name=$1 kind=$2 lan4=$5 lan6=$6 nat='masquerade to :30000-30999'
  join "$name" "$3" "$4"
  ip -n "$name" link add lan type bridge
  ip -n "$name" addr add "$lan4.1/24" dev lan
  ip -n "$name" addr add "$lan6::1/64" dev lan nodad
  ip -n "$name" link set lan up
  ip netns exec "$name" sysctl -qw net.ipv4.ip_forward=1 net.ipv6.conf.all.forwarding=1
  [ "$kind" = strict ] && nat='masquerade fully-random'
  ip netns exec "$name" nft -f - <<RULES
table inet router {
  ct timeout quiet { protocol udp; l3proto ip; policy = { unreplied : $timeout_s, replied : $timeout_s }; }
  ct timeout quiet6 { protocol udp; l3proto ip6; policy = { unreplied : $timeout_s, replied : $timeout_s }; }
  chain remember {
    type filter hook prerouting priority -150;
    meta nfproto ipv4 meta l4proto udp ct timeout set "quiet"
    meta nfproto ipv6 meta l4proto udp ct timeout set "quiet6"
  }
  chain input {
    type filter hook input priority 0; policy drop;
    iifname != "wan" accept
    ct state established,related accept
    meta l4proto ipv6-icmp accept
  }
  chain forward {
    type filter hook forward priority 0; policy drop;
    $([ "$kind" = v6only ] && echo 'meta nfproto ipv4 drop')
    iifname "lan" accept
    ct state established,related accept
    ct status dnat accept
    $([ "$kind" = open ] && echo 'udp dport 4435 accept')
  }
}
table ip nat {
  chain postrouting {
    type nat hook postrouting priority srcnat;
    oifname "wan" udp sport 0-65535 $nat
    oifname "wan" masquerade
  }
  chain prerouting {
    type nat hook prerouting priority dstnat;
    $([ "$kind" = open ] && echo "iifname \"wan\" udp dport 4435 dnat to $lan4.10")
  }
}
RULES
}

machine() { # NAME ROUTER LAN_V4 LAN_V6 NUMBER
  ip netns add "$1"
  ip -n "$1" link set lo up
  ip -n "$2" link add "to-$1" type veth peer name eth0 netns "$1"
  ip -n "$2" link set "to-$1" master lan up
  ip -n "$1" addr add "$3.$5/24" dev eth0
  ip -n "$1" addr add "$4::$5/64" dev eth0 nodad
  ip -n "$1" link set eth0 up
  ip -n "$1" route add default via "$3.1"
  ip -n "$1" -6 route add default via "$4::1"
}

join lobby 203.0.113.1 2001:db8::1
ip netns exec lobby nft -f - <<'RULES'
table inet server {
  chain input {
    type filter hook input priority 0; policy drop;
    iifname "lo" accept
    ct state established,related accept
    meta l4proto { icmp, ipv6-icmp } accept
    udp dport { 60000, 60001 } accept
  }
}
RULES
router host-router "$host_router" 203.0.113.2 2001:db8::2 192.168.1 2001:db8:1
machine host host-router 192.168.1 2001:db8:1 10
for ns in lobby; do ip -n "$ns" -6 route add 2001:db8:1::/64 via 2001:db8::2; done
if [ "$guest_router" = same ]; then
  machine guest host-router 192.168.1 2001:db8:1 11
else
  router guest-router "$guest_router" 203.0.113.3 2001:db8::3 192.168.2 2001:db8:2
  machine guest guest-router 192.168.2 2001:db8:2 10
  ip -n lobby -6 route add 2001:db8:2::/64 via 2001:db8::3
  ip -n host-router -6 route add 2001:db8:2::/64 via 2001:db8::3
  ip -n guest-router -6 route add 2001:db8:1::/64 via 2001:db8::2
fi
exec "$@"
