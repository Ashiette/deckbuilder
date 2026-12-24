#!/usr/bin/env python3
"""Large pictures to make test photos from: samples.py <default-cards.jsonl.gz> <out folder> [how many]
Writes <out>/png (random paper cards, every frame), <out>/french (French printings, saved under the
English printing's id) and skips what is already there. Used by scripts/scan-bench.sh."""
import gzip, json, os, random, subprocess, sys, time, urllib.parse, urllib.request

UA = {"User-Agent": "Khonsu-dev/0.1", "Accept": "application/json"}
cards, out, n = sys.argv[1], sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 500
r = random.Random(7)
by_frame, ids = {}, {}
for line in gzip.open(cards, "rt"):
    line = line.strip().rstrip(",")
    if len(line) < 5: continue
    c = json.loads(line)
    if "paper" not in c.get("games", []) or c.get("oversized") or "image_uris" not in c or c.get("image_status") != "highres_scan": continue
    if c["layout"] in ("art_series", "vanguard", "planar", "scheme", "front_card", "host", "augment"): continue
    ids[c["set"], c["collector_number"]] = c["id"]
    by_frame.setdefault(c["frame"], []).append((c["id"], c["image_uris"]["png"]))

def fetch(folder, wanted):
    os.makedirs(f"{out}/{folder}", exist_ok=True)
    cfg = "".join(f'url = "{u}"\noutput = "{out}/{folder}/{i}_0.png"\n' for i, u in wanted if not os.path.exists(f"{out}/{folder}/{i}_0.png"))
    if cfg: subprocess.run(["curl", "-sf", "--parallel", "--parallel-max", "8", "--retry", "3", "-A", UA["User-Agent"], "-K", "-"], input=cfg.encode(), check=True)
    print(folder, len(os.listdir(f"{out}/{folder}")))

if not os.path.isdir(f"{out}/png"):
    share = {"1993": 0.15, "1997": 0.2, "2003": 0.2, "future": 0.03, "2015": 0.42}
    fetch("png", [x for f, p in share.items() for x in r.sample(by_frame[f], min(len(by_frame[f]), int(n * p)))])
french = []
if not os.path.isdir(f"{out}/french"):
    for q in ("e:tmp", "e:usg", "e:ons", "e:rav", "e:m10", "e:ktk", "e:khm", "e:dsk", "e:fdn"):
        url = "https://api.scryfall.com/cards/search?" + urllib.parse.urlencode({"q": f"lang:fr game:paper {q}", "unique": "prints"})
        try: data = json.load(urllib.request.urlopen(urllib.request.Request(url, headers=UA)))["data"]
        except Exception as e: print(q, e); continue
        have = [(ids[c["set"], c["collector_number"]], c["image_uris"]["png"]) for c in data if "image_uris" in c and c.get("image_status") in ("highres_scan", "lowres") and (c["set"], c["collector_number"]) in ids]
        french += r.sample(have, min(8, len(have)))
        time.sleep(0.5)
    fetch("french", french)
