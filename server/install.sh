#!/bin/sh
# Installs or updates the Khonsu sync server as a systemd service. Run it as root from the unpacked folder:
#
#   sudo ./install.sh                  listens on 127.0.0.1:8787, for a reverse proxy that adds HTTPS
#   sudo ./install.sh 10.8.0.1:8787    or on a private address (VPN, home network): any address:port
#
# The first time, it writes /etc/deckbuilder-sync.env with a new random token and prints it.
# Run again with a newer deckbuilder-server to update; the settings and the data are kept.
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

install -m 755 deckbuilder-server /usr/local/bin/deckbuilder-server
install -m 644 deckbuilder-sync.service /etc/systemd/system/deckbuilder-sync.service

ENV=/etc/deckbuilder-sync.env
NEW=no
if [ ! -f "$ENV" ]; then
  TOKEN=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
  (
    umask 077
    cat > "$ENV" <<CONF
# Khonsu sync server settings. After a change: sudo systemctl restart deckbuilder-sync
DECKBUILDER_LISTEN=${1:-127.0.0.1:8787}
DECKBUILDER_TOKEN=$TOKEN
# Daily copies of the data kept (in /var/lib/deckbuilder-sync/backups)
# DECKBUILDER_BACKUP_DAYS=14
CONF
  )
  NEW=yes
elif [ -n "${1:-}" ]; then
  sed -i "s|^DECKBUILDER_LISTEN=.*|DECKBUILDER_LISTEN=$1|" "$ENV"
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
  echo "The token for the app (Settings > Sync), keep it somewhere safe:"
  echo "  $TOKEN"
  echo "It is also in $ENV (readable by root only)."
fi
