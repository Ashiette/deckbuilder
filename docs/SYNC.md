# Sync with flavros

Only in Warren's builds (`--features sync`). Colleagues' builds have no sync code, settings or address.

## How it works

- **flavros** runs a small program, `deckbuilder-server`. It listens only on its WireGuard address and
  answers only to requests carrying the token.
- Every box, deck, copy, deck slot and sorted-out shared card has a permanent ID, the same on every device.
  The app logs what changes locally and, at each sync, **sends** its changes then **receives** the other
  devices' changes.
- It syncs when the app starts, when it comes back to the foreground (at most every 30 seconds), and with
  **Settings → Sync now**. Offline, the app works as usual; changes wait for the next sync.
- **Conflicts:** a change made after receiving the other device's version simply replaces it. When both
  devices changed the same record before syncing, the later change wins and *Settings → Conflicts* lists it.
- Card data and images do not go through flavros: each device fetches what it lacks from Scryfall.
- If flavros loses its data (or is restored from an older backup), the devices notice and send
  everything again.

## Setting up flavros (once)

On the PC:

```sh
rustup target add aarch64-unknown-linux-musl   # once; 32-bit Pi OS: armv7-unknown-linux-musleabihf
scripts/build-server.sh                         # 32-bit: scripts/build-server.sh armv7-unknown-linux-musleabihf
openssl rand -hex 16                            # the token: keep it in your password manager
```

`uname -m` on flavros says which: `aarch64` = 64-bit (the default), `armv7l` = 32-bit.

Copy the program and the service file to flavros:

```sh
scp server/target/aarch64-unknown-linux-musl/release/deckbuilder-server server/deckbuilder-sync.service flavros:/tmp/
```

On flavros:

```sh
sudo install -m 755 /tmp/deckbuilder-server /usr/local/bin/
sudo install -m 644 /tmp/deckbuilder-sync.service /etc/systemd/system/
sudo nano /etc/deckbuilder-sync.env
```

with, in that file (`10.x.x.x` = flavros's WireGuard address, `ip -brief addr show wg0`):

```
DECKBUILDER_LISTEN=10.x.x.x:8787
DECKBUILDER_TOKEN=the-token-from-openssl
# Optional: nightly copies kept (default 14)
# DECKBUILDER_BACKUP_DAYS=14
```

```sh
sudo chmod 600 /etc/deckbuilder-sync.env
sudo systemctl daemon-reload
sudo systemctl enable --now deckbuilder-sync
journalctl -u deckbuilder-sync -f     # "listening on 10.x.x.x:8787"
```

If a firewall runs on flavros, allow port 8787 on the WireGuard interface only.

## Setting up the devices

1. **Phone first** (it holds the imports): Settings → Server: address `http://10.x.x.x:8787`, the token, a
   name ("Phone") → Save → Test connection → Sync now. Everything goes to flavros.
2. **PC next:** same settings, name "PC" → Sync now. It asks what to do with its own data: choose
   **Replace this device's data with the server's**.

From then on, both stay in step.

## Updating the server

`scripts/build-server.sh` prints the two commands to copy the new program and restart the service.
The app and the server check they speak the same sync version and say so if not.

## Data and backups on flavros

- `/var/lib/deckbuilder-sync/records.jsonl`: the data, one line per record, saved before each answer.
- `/var/lib/deckbuilder-sync/backups/records-YYYY-MM-DD.jsonl`: one copy a day, the last 14 kept.

To go back to a backup: `sudo systemctl stop deckbuilder-sync`, copy the backup over `records.jsonl`, start
again. The devices notice the server went back in time and send their data again.

The app's own backup (Settings → Backup → Export) works in every build and writes one JSON file:
`~/Downloads` on the PC; on the phone, `Android/data/fr.madwar.deckbuilder/files/Download` (reachable over USB).

## Testing

`scripts/test-sync.sh` starts two throwaway servers on this computer and runs the app's sync code against
them: first sync, the PC's "replace" choice, a change going across, a server that lost its data, a wrong token.
