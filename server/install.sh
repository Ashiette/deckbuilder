#!/bin/sh
# Installs or updates the Khonsu sync server as a systemd service. Run it as root from the unpacked folder:
#
#   sudo ./install.sh                  asks how your devices will reach the server, and sets it up
#   sudo ./install.sh 127.0.0.1:8787   or give the address and port to listen on directly
#
# The first time, it writes /etc/deckbuilder-sync.env with a new random token and prints it.
# Run again with a newer deckbuilder-server to update; the settings and the data are kept
# (give an address to change where it listens).
set -eu
cd "$(dirname "$0")"

if [ "$(id -u)" != 0 ]; then
  echo "Run it as root: sudo $0 $*"
  exit 1
fi
if ! command -v systemctl >/dev/null 2>&1; then
  echo "This machine has no systemd. Start deckbuilder-server yourself instead (see the README)."
  exit 1
fi
[ -f deckbuilder-server ] || { echo "deckbuilder-server not found next to install.sh"; exit 1; }

PORT=8787
ENV=/etc/deckbuilder-sync.env

# This machine's address on the home network: the one it uses to reach the internet.
lan_address() {
  ip -4 route get 1.1.1.1 2>/dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p' | head -1
}

# Addresses on VPN interfaces (Tailscale, WireGuard, ZeroTier, OpenVPN), one "interface address" a line.
vpn_addresses() {
  ip -4 -o addr show 2>/dev/null | awk '{split($4, a, "/"); print $2, a[1]}' |
    grep -E '^(tailscale|wg|zt|tun|tap|nebula)' || true
}

# Asks how the devices will reach the server; sets LISTEN and APP_ADDRESS.
choose() {
  echo "How will your phone and other devices reach this server?"
  echo
  echo "  1) Same home network (Wi-Fi or cable), only at home"
  echo "  2) A VPN (Tailscale, WireGuard, ZeroTier, OpenVPN...), at home and away"
  echo "  3) The internet, through a web server that adds HTTPS (Caddy, nginx...)"
  echo
  printf "Choice [1-3]: "
  read -r CHOICE
  case "$CHOICE" in
    1)
      LAN=$(lan_address)
      LISTEN=0.0.0.0:$PORT
      APP_ADDRESS="http://${LAN:-this-machine's-address}:$PORT"
      HINT="Tip: in your router, reserve the address ${LAN:-of this machine} for it, so it does not change."
      ;;
    2)
      VPNS=$(vpn_addresses)
      if [ -z "$VPNS" ]; then
        echo
        echo "No VPN interface is up on this machine (tailscale0, wg0, zt..., tun0)."
        printf "Type this machine's VPN address (or start the VPN and run install.sh again): "
        read -r VPN_IP
      elif [ "$(echo "$VPNS" | wc -l)" -eq 1 ]; then
        VPN_IP=$(echo "$VPNS" | cut -d' ' -f2)
        echo "VPN address found: $VPN_IP ($(echo "$VPNS" | cut -d' ' -f1))"
      else
        echo "VPN addresses found:"
        echo "$VPNS" | nl -w4 -s') '
        printf "Which one? [1]: "
        read -r N
        VPN_IP=$(echo "$VPNS" | sed -n "${N:-1}p" | cut -d' ' -f2)
      fi
      [ -n "$VPN_IP" ] || { echo "No address given."; exit 1; }
      LISTEN=$VPN_IP:$PORT
      APP_ADDRESS="http://$VPN_IP:$PORT"
      HINT="Only devices on the VPN can reach it. Each phone or PC needs the VPN app turned on to sync."
      ;;
    3)
      LISTEN=127.0.0.1:$PORT
      APP_ADDRESS="https://your-domain (once the web server forwards it to 127.0.0.1:$PORT)"
      HINT="Set up the web server next: see \"3) The internet, with HTTPS\" in README.md."
      ;;
    *)
      echo "Type 1, 2 or 3."
      exit 1
      ;;
  esac
}

LISTEN=${1:-}
APP_ADDRESS=""
HINT=""
if [ -z "$LISTEN" ] && [ ! -f "$ENV" ]; then
  if [ -t 0 ]; then
    choose
  else
    LISTEN=127.0.0.1:$PORT
  fi
fi

install -m 755 deckbuilder-server /usr/local/bin/deckbuilder-server
install -m 644 deckbuilder-sync.service /etc/systemd/system/deckbuilder-sync.service

NEW=no
if [ ! -f "$ENV" ]; then
  TOKEN=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
  (
    umask 077
    cat > "$ENV" <<CONF
# Khonsu sync server settings. After a change: sudo systemctl restart deckbuilder-sync
DECKBUILDER_LISTEN=$LISTEN
DECKBUILDER_TOKEN=$TOKEN
# Daily copies of the data kept (in /var/lib/deckbuilder-sync/backups)
# DECKBUILDER_BACKUP_DAYS=14
CONF
  )
  NEW=yes
elif [ -n "$LISTEN" ]; then
  sed -i "s|^DECKBUILDER_LISTEN=.*|DECKBUILDER_LISTEN=$LISTEN|" "$ENV"
fi

systemctl daemon-reload
systemctl enable deckbuilder-sync >/dev/null 2>&1
systemctl restart deckbuilder-sync
sleep 1

LISTEN=$(sed -n 's/^DECKBUILDER_LISTEN=//p' "$ENV")
echo
/usr/local/bin/deckbuilder-server --version
if systemctl is-active --quiet deckbuilder-sync; then
  echo "Running, listening on $LISTEN."
else
  echo "Not running: see  journalctl -u deckbuilder-sync -n 20"
fi
if [ "$NEW" = yes ]; then
  echo
  echo "In the app, Settings > Sync:"
  [ -n "$APP_ADDRESS" ] && echo "  Address: $APP_ADDRESS"
  echo "  Token:   $TOKEN"
  echo "Keep the token somewhere safe. It is also in $ENV (readable by root only)."
  [ -n "$HINT" ] && echo && echo "$HINT"
fi
if command -v ufw >/dev/null 2>&1 && ufw status 2>/dev/null | grep -q '^Status: active' && [ "${LISTEN%%:*}" != 127.0.0.1 ]; then
  echo
  echo "A firewall (ufw) is on: allow the port with  sudo ufw allow ${LISTEN##*:}/tcp"
fi
