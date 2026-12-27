#!/bin/sh
# Installs the room server as a service with its own user and hard limits, so it can share a small machine
# with other services, and opens its port in the machine's own firewall.
#   sudo sh install.sh [port]     install, or update the program and keep the settings
#   sudo sh install.sh remove     stop it and take it all away but the settings
# The program goes next to this script, as tfh-server-aarch64 or tfh-server-x86_64.
set -eu

NAME=tfh-server
PORT=${1:-24873}
HERE=$(cd "$(dirname "$0")" && pwd)
UNIT=/etc/systemd/system/$NAME.service
SETTINGS=/etc/$NAME.txt

[ "$(id -u)" = 0 ] || { echo "Run it with sudo."; exit 1; }

# os-release sets NAME too, so it's read apart from this script's own
case "$(. /etc/os-release; echo "$ID $ID_LIKE")" in
    *ubuntu*|*debian*) FIREWALL=iptables ;;
    *ol*|*rhel*|*fedora*|*centos*) FIREWALL=firewalld ;;
    *) FIREWALL=unknown ;;
esac

# the port the settings say, once there are settings
port_set() {
    sed -n 's/^[[:space:]]*port[[:space:]]*=[[:space:]]*\([0-9]*\).*/\1/p' "$SETTINGS" 2>/dev/null | tail -n 1
}

close_port() {
    case $FIREWALL in
        iptables)
            while iptables -C INPUT -p tcp --dport "$1" -j ACCEPT -m comment --comment $NAME 2>/dev/null; do
                iptables -D INPUT -p tcp --dport "$1" -j ACCEPT -m comment --comment $NAME
            done
            command -v netfilter-persistent >/dev/null && netfilter-persistent save >/dev/null 2>&1 || true ;;
        firewalld)
            firewall-cmd --quiet --permanent --remove-port="$1/tcp" 2>/dev/null || true
            firewall-cmd --quiet --reload ;;
    esac
}

if [ "${1:-}" = remove ]; then
    OLD=$(port_set)
    systemctl disable --now $NAME 2>/dev/null || true
    rm -f "$UNIT" /usr/local/bin/$NAME
    systemctl daemon-reload
    [ -n "$OLD" ] && close_port "$OLD"
    userdel $NAME 2>/dev/null || true
    echo "Removed. The settings stay in $SETTINGS and the month's traffic in /var/lib/$NAME."
    exit 0
fi

case $(uname -m) in
    aarch64|arm64) PROGRAM=$HERE/$NAME-aarch64 ;;
    x86_64|amd64) PROGRAM=$HERE/$NAME-x86_64 ;;
    *) echo "No program for this machine's $(uname -m) processor."; exit 1 ;;
esac
[ -f "$PROGRAM" ] || { echo "Put $(basename "$PROGRAM") next to this script first."; exit 1; }

# the port taken by something else stops here, never take it from another service
[ -f "$SETTINGS" ] && PORT=$(port_set)
PORT=${PORT:-24873}
if ss -Hlnt "sport = :$PORT" | grep -q . && ! systemctl is-active --quiet $NAME; then
    echo "Port $PORT is already in use by another program:"
    ss -lntp "sport = :$PORT"
    echo "Pick a free one: sudo sh install.sh <port>"
    exit 1
fi

id $NAME >/dev/null 2>&1 || useradd --system --no-create-home --shell /usr/sbin/nologin $NAME
install -m 755 "$PROGRAM" /usr/local/bin/$NAME
if [ ! -f "$SETTINGS" ]; then
    cat > "$SETTINGS" <<EOF
# the room server's settings, read when it starts: sudo systemctl restart $NAME
# the TCP port players reach it at
port = $PORT
# rooms open at once, and members in each
rooms = 100
members = 4
# what one room may send through the server each second, all its members together
room kib per second = 256
# rooms one address may open or try to come into each minute; a wrong code counts as 5
tries per minute = 10
# what the server passes in a calendar month before it opens no more rooms, 0 for no end
month gb = 1000
status = /var/lib/$NAME/status.txt
EOF
fi

cat > "$UNIT" <<EOF
[Unit]
Description=Tri-Force-Madness room server
After=network-online.target
Wants=network-online.target

[Service]
User=$NAME
Group=$NAME
ExecStart=/usr/local/bin/$NAME $SETTINGS
Restart=on-failure
RestartSec=5
StateDirectory=$NAME
# kept small and below other services on the machine
CPUQuota=50%
MemoryMax=256M
TasksMax=1100
LimitNOFILE=4096
Nice=10
IOWeight=50
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes

[Install]
WantedBy=multi-user.target
EOF

case $FIREWALL in
    iptables)
        if ! iptables -C INPUT -p tcp --dport "$PORT" -j ACCEPT -m comment --comment $NAME 2>/dev/null; then
            # the saved rules as they were, kept once
            [ -f /etc/iptables/rules.v4 ] && [ ! -f /etc/iptables/rules.v4.before-$NAME ] && cp -p /etc/iptables/rules.v4 /etc/iptables/rules.v4.before-$NAME
            # Oracle's images end INPUT with a REJECT, the rule goes before it
            AT=$(iptables -L INPUT --line-numbers -n | awk '$2 == "REJECT" { print $1; exit }')
            iptables -I INPUT "${AT:-1}" -p tcp --dport "$PORT" -j ACCEPT -m comment --comment $NAME
        fi
        if command -v netfilter-persistent >/dev/null; then
            netfilter-persistent save >/dev/null
        else
            echo "netfilter-persistent is missing, the port closes again on a restart: sudo apt install iptables-persistent"
        fi ;;
    firewalld)
        firewall-cmd --quiet --permanent --add-port="$PORT/tcp"
        firewall-cmd --quiet --reload ;;
    *) echo "Open TCP port $PORT in this machine's firewall by hand." ;;
esac

systemctl daemon-reload
systemctl enable --quiet $NAME
systemctl restart $NAME
sleep 1
systemctl is-active --quiet $NAME || { journalctl -u $NAME -n 20 --no-pager; exit 1; }

cat <<EOF
The room server runs on TCP port $PORT.
Still to do once, in the Oracle Cloud console: Networking, Virtual cloud networks, this machine's network,
Security Lists, the subnet's list, Add Ingress Rules: source CIDR 0.0.0.0/0, IP protocol TCP,
destination port range $PORT.
How it's doing: $NAME status $SETTINGS
Its log: journalctl -u $NAME
EOF
