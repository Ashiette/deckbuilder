# Khonsu sync server

Khonsu works on its own on each device. To keep a phone, a tablet and a PC in step (same boxes, decks,
copies, wishlist, proxies, opponents and game log), the devices sync through a small server **that you
host yourself**. There is no Khonsu account and no shared server: your data stays on your devices and
your server.

There are two versions of the same server; pick the one that suits what you have:

| | **Linux server** | **Web host (PHP)** |
| --- | --- | --- |
| Runs on | any Linux machine: a Raspberry Pi at home, a small rented server, a NAS… | an ordinary web hosting plan with PHP 8.1+ and SQLite |
| Download | `khonsu-sync-server_<version>_linux-<arch>.tar.gz` | `khonsu-sync-server_<version>_php.zip` |
| You need | a terminal on that machine (`sudo`) | the host's file manager or FTP |
| Reached | on your home network, through a VPN (Tailscale, WireGuard…), or on the internet with HTTPS | on the internet, with the host's HTTPS (most offer it free) |

Both are on the [Releases page](https://github.com/Ashiette/deckbuilder/releases), next to the apps.
They speak the same language, so the app works with either, and you can switch later (see
[Moving to another server](#moving-to-another-server)).

## How sync works

- Every box, deck, copy and list entry has a permanent ID, the same on every device. Each device notes what
  changes locally; at each sync it **sends** its changes, then **receives** the other devices' changes.
- The app syncs when it starts, when it comes back to the screen (at most every 30 seconds), when you pull
  down on Home, and with **Settings › Sync › Sync now**. Offline, it works as usual and the changes wait.
- **Conflicts:** when two devices changed the same thing before syncing, the later change wins, and
  *Settings › Sync › Conflicts* lists it.
- Card data and pictures never go through your server: each device fetches what it lacks from Scryfall.
- The server is protected by a **token** (a long password the app sends with every request). Anyone with the
  address and the token can read and change your collection, so keep the token private and use HTTPS when
  the server is reachable from the internet.

## Option A: a Linux machine

### 1. Install

Find the machine's processor with `uname -m` and take the matching download:

| `uname -m` | Download |
| --- | --- |
| `x86_64` | `…_linux-x86_64.tar.gz` (PCs, most rented servers) |
| `aarch64` | `…_linux-arm64.tar.gz` (Raspberry Pi with a 64-bit system, ARM servers) |
| `armv7l` | `…_linux-armv7.tar.gz` (Raspberry Pi with a 32-bit system) |

```sh
tar xzf khonsu-sync-server_*_linux-*.tar.gz
cd khonsu-sync-server_*/
sudo ./install.sh
```

The installer asks how your devices will reach the server (step 2 below) and finds the right address by
itself. It then puts the program in `/usr/local/bin/deckbuilder-server`, starts it as a systemd service
(`deckbuilder-sync`, started again at every boot), writes the settings to `/etc/deckbuilder-sync.env` with a
new random token, and **prints the address and the token to type in the app**: keep the token in your
password manager.

The server is a single file with nothing else to install. It runs as a throwaway system user that can only
write its own data folder.

### 2. How your devices reach it

Pick what suits you; you can change later by running `sudo ./install.sh` again with another choice
(or `sudo ./install.sh <address>:8787`).

**1) The same home network**, the simplest: the server and your devices are on the same Wi-Fi or router.
The devices sync only at home (changes wait until you are back, which is fine for most people). The address
in the app looks like `http://192.168.1.20:8787`. Reserve that address for the server in your router's
settings (often called "DHCP reservation" or "static lease"), so it does not change.

**2) A VPN**, to sync from anywhere without opening your server to the internet. The server listens only on
its VPN address, so only your own devices can reach it. Any VPN works; the installer finds the address of
these by itself:

- [**Tailscale**](https://tailscale.com) (easiest): install it on the server (`curl -fsSL https://tailscale.com/install.sh | sh`,
  then `sudo tailscale up`) and the Tailscale app on each phone and PC, signed in to the same account.
  The address looks like `http://100.x.y.z:8787`. Free for personal use.
  For HTTPS inside your Tailscale network, choose 3) below and run `sudo tailscale serve --bg 8787`:
  the address is then `https://<machine>.<your-tailnet>.ts.net`.
- **WireGuard**: fast and built into Linux, but each device's keys are set up by hand. The address looks like
  `http://10.8.0.1:8787`.
- **ZeroTier**, **OpenVPN**, **Nebula**…: the same idea; the server listens on its address in that network.

On the phone, the VPN app must be on for sync to work (Tailscale and WireGuard can stay on all the time).

**3) The internet, with HTTPS**: no VPN app on the devices, the server is reachable from anywhere. It listens
only on `127.0.0.1:8787` and a web server in front of it adds HTTPS. You need a domain name pointing to the
server (and, at home, ports 80 and 443 forwarded by your router). With [Caddy](https://caddyserver.com), which
gets the certificate by itself, the whole configuration (`/etc/caddy/Caddyfile`) is:

```
sync.example.com {
    reverse_proxy 127.0.0.1:8787
}
```

The address in the app is then `https://sync.example.com`. Nginx or Apache work the same way
(`proxy_pass http://127.0.0.1:8787;`); allow request bodies of a few megabytes for the first sync.
Without opening ports at home, a [Cloudflare Tunnel](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/)
(`cloudflared`) to `http://127.0.0.1:8787` does the same job for a domain managed by Cloudflare.

The token protects the server in every case, but with 1) and 2) it never travels over the internet.
Only use plain `http://` addresses inside your home network or a VPN.

If a firewall runs on the machine, open the port only where it is needed (8787 on the home network or the
VPN interface, or 80 and 443 for the web server).

### Settings

`/etc/deckbuilder-sync.env` (after a change: `sudo systemctl restart deckbuilder-sync`):

```
DECKBUILDER_LISTEN=127.0.0.1:8787     # address and port to listen on
DECKBUILDER_TOKEN=…                   # at least 16 characters
# DECKBUILDER_BACKUP_DAYS=14          # daily copies kept
```

Useful commands: `systemctl status deckbuilder-sync`, `journalctl -u deckbuilder-sync -f` (what it is
doing), `deckbuilder-server --version`.

### Updating

Download the new version, unpack it and run `sudo ./install.sh` again. Settings and data are kept.

### Data and backups

- `/var/lib/deckbuilder-sync/records.jsonl`: the data, one line per record, saved before each answer.
- `/var/lib/deckbuilder-sync/backups/records-YYYY-MM-DD.jsonl`: one copy a day, the last 14 kept.

To go back to a backup: `sudo systemctl stop deckbuilder-sync`, copy the backup over `records.jsonl`, start it
again. The devices notice the server went back in time and send their data again.

### Without systemd

The program reads its settings from the environment, so it can also run under any other service manager,
in a container or by hand:

```sh
DECKBUILDER_LISTEN=127.0.0.1:8787 DECKBUILDER_TOKEN=your-token DECKBUILDER_DATA=/path/to/data deckbuilder-server
```

### Removing it

```sh
sudo systemctl disable --now deckbuilder-sync
sudo rm /usr/local/bin/deckbuilder-server /etc/systemd/system/deckbuilder-sync.service /etc/deckbuilder-sync.env
sudo rm -r /var/lib/private/deckbuilder-sync      # the data
```

## Option B: a web host (PHP)

You need PHP 8.1 or later with SQLite (`pdo_sqlite`, turned on almost everywhere) and HTTPS for your site.

1. Unzip `khonsu-sync-server_<version>_php.zip` and upload the `khonsu-sync` folder to your site, for
   example so that it answers at `https://example.com/khonsu-sync`. The folder name can be anything.
2. Open that address in a browser. The page says what is missing and offers a freshly generated token.
3. In the uploaded folder, copy `config.example.php` to `config.php`, and put the token in it:

   ```php
   'token' => 'the-token-from-the-page',
   ```

4. Reload the page. When it says **Ready**, it also shows the address to type in the app. Keep the token in
   your password manager.

Notes:

- The data is a SQLite file in the `data` folder, which PHP must be allowed to write in (permission 755 or
  775, depending on the host). On Apache hosts (most of them), the included `.htaccess` files keep that folder
  and `config.php` out of reach. On other servers (nginx), deny access to `data/` in the site's settings, or
  set `'data'` in `config.php` to a folder outside the website.
- If the app cannot connect with the address shown, add `/index.php` at its end
  (`https://example.com/khonsu-sync/index.php`): some hosts do not pass short addresses to PHP.
- Changing the token starts an empty server (the old file stays in `data/`); the devices notice and send
  their data again.

**Updating:** upload the new files over the old ones, **except `config.php` and the `data` folder**.

**Backups:** one copy a day in `data/backups/`, the last 14 kept (`'backup_days'` in `config.php`). To go back
to one, replace the file `data/khonsu-….sqlite` with it (same name, without the date).

## Setting up the devices

In each app: **Settings › Sync**, enter the server's address, the token and a name for the device ("Phone",
"PC"…), then **Save**, **Test connection** and **Sync now**.

1. **The device that holds your collection first** (where you imported your cards): its first sync sends
   everything to the server.
2. **Then each other device.** If it already holds boxes or decks of its own, it asks what to do:
   - **Replace this device's data with the server's**: the usual choice, when the first device holds the same
     imports.
   - **Keep both**: boxes and decks with the same name become one, the rest is added. Only for data that
     exists on this device alone.

From then on, every device stays in step.

## Moving to another server

Set up the new server, then in each app change the address (and the token) in **Settings › Sync**. A new
address counts as a new server: the first device to sync sends everything to it, the others then ask to
**Replace** or **Keep both** as on a first sync (choose **Replace**). The old server can then be removed.

## For developers

The two servers follow the same rules, kept in `sync-core/` (the wire format and the conflict rules, shared by
the app and the Linux server, with tests); `server-php/index.php` is the same logic in PHP: a change to one
must be made to the other. `PROTOCOL` in both says which version of the format they speak; the app and the
servers refuse to talk across versions and say so.

```sh
scripts/build-server.sh [target]     # Linux server, static, packed in dist/ (default target: 64-bit ARM)
scripts/package-server-php.sh        # PHP server, zipped in dist/
scripts/test-sync.sh                 # the app's sync code against two local Linux servers
SERVER=php scripts/test-sync.sh      # the same against the PHP server (needs php and php-sqlite)
```

The requests: `GET /status`, `POST /push` (a device's changes; for each, accepted, replaced or rejected with
the record kept), `GET /pull?since=N&device=ID` (every record changed after `N` by other devices). The
token comes as `Authorization: Bearer …`, and again as `X-Khonsu-Token` for hosts that drop the first.
A tagged release builds both servers on GitHub (`.github/workflows/build.yml`, job `servers`).
