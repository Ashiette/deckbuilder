#!/usr/bin/env python3
"""The fingerprint of a card that is partly covered (src/look.rs, `covered`): from what still shows, the same 256
answers as for the whole card (data/look.bin gives them), and how sure of each. Needs PyTorch.
cover.py <work folder of views.py> <cards.jsonl.gz> <look.bin> <out.bin> <minutes>"""
import glob, gzip, json, os, struct, sys, time, zlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np, torch
from concurrent.futures import ThreadPoolExecutor
from find import DEV
d, cards, look, out, minutes = *sys.argv[1:5], float(sys.argv[5]); W, H, N = 32, 44, 32 * 44; HIDDEN, BATCH = 1024, 4096 if DEV == "cuda" else 1536
u, v = np.meshgrid((np.arange(W) - 15.5) / W, (np.arange(H) - 21.5) / H); PL = np.stack([np.ones(N), u.ravel(), v.ravel()], 1).astype(np.float32)

def features(x, m):
    """x: n x 44 x 32 x 3 bytes, blue first; m: n x 1408, 1 where the card shows. As in look.py, from those points only."""
    n = len(x); f = x.reshape(n, N, 3).astype(np.float32); m = m.astype(np.float32); k = m.sum(1, keepdims=True)
    s = np.sort(np.where(m[..., None] > 0, f, 1e4), axis=1); at = (k[:, 0] * 70 / N).astype(int); low = s[np.arange(n), at][:, None]
    f = np.maximum(f - .85 * low, 0) * m[..., None]; f = f / (f.sum(1, keepdims=True) / k[:, None] + 3)
    y = f @ np.array([.11, .59, .30], np.float32); c = np.clip(np.stack([f[..., 2] - y, f[..., 0] - y], 1).reshape(n, 2, 22, 2, 16, 2).mean((3, 5)), -2, 2)
    # No slope taken off here: what shows can be a narrow band.
    l = np.log(y + .12) * m; l = (l - l.sum(1, keepdims=True) / k) * m; l = l / (np.sqrt((l * l).sum(1, keepdims=True) / k) + .05)
    return np.concatenate([l, c.reshape(n, -1), m - .5], 1).astype(np.float32)

def features_on(x, m):
    """`features`, by the graphics card."""
    n = len(x); f = x.reshape(n, N, 3).float(); on = m.float(); k = on.sum(1, keepdim=True)
    s = torch.where(m[..., None], f, 1e4).sort(1).values; at = (k[:, 0].double() * 70 / N).long(); low = s[torch.arange(n, device=x.device), at][:, None]
    f = (f - .85 * low).clamp(min=0) * on[..., None]; f = f / (f.sum(1, keepdim=True) / k[:, None] + 3)
    y = f @ f.new_tensor([.11, .59, .30]); c = torch.stack([f[..., 2] - y, f[..., 0] - y], 1).reshape(n, 2, 22, 2, 16, 2).mean((3, 5)).clamp(-2, 2)
    l = torch.log(y + .12) * on; l = (l - l.sum(1, keepdim=True) / k) * on; l = l / (((l * l).sum(1, keepdim=True) / k).sqrt() + .05)
    return torch.cat([l, c.reshape(n, -1), on - .5], 1)

def hide(r, n):
    """What still shows: one to three straight cuts, as other cards and the picture's edge make them."""
    m = np.ones((n, N), bool); uu, vv = PL[:, 1], PL[:, 2] * 1.4
    for i in range(n):
        for _ in range(50):
            t = np.ones(N, bool)
            for _ in range(r.choice([1, 2, 3], p=[.6, .3, .1])):
                a = r.integers(4) * np.pi / 2 + r.normal(0, .08) if r.random() < .7 else r.uniform(0, 6.3); p = uu * np.cos(a) + vv * np.sin(a); cut = p > r.uniform(-.62, .5)
                if r.random() < .25: q = -uu * np.sin(a) + vv * np.cos(a); cut &= q > r.uniform(-.5, .4)
                t &= ~cut
            if t.sum() > N * .09: break
        else: t[:] = True
        m[i] = t
    return m

if __name__ == "__main__":
    torch.set_num_threads(4); name = {}
    for l in gzip.open(cards, "rt"):
        l = l.strip().rstrip(",")
        if len(l) > 5: c = json.loads(l); name[c["id"]] = c["name"]
    ids = open(d + "/cards.txt").read().split("\n"); names = np.array([zlib.crc32(name.get(i[:36], i).encode()) for i in ids]); aside = names % 20 == 0; learn = np.flatnonzero(~aside)
    clean = np.load(d + "/clean.npy", mmap_mode="r"); views = [np.load(f, mmap_mode="r") for f in sorted(glob.glob(d + "/views_*.npy"))]; TEST = views.pop()
    b = open(look, "rb").read()[8:]; ho = (len(b) - 16 - 256) // (2112 + 1 + 256); P = []
    for s in ((2112, ho), (ho,), (ho, 256), (256,)): n = int(np.prod(s)); P.append(np.frombuffer(b[4:4 + n], np.int8).reshape(s) * np.float32(struct.unpack("<f", b[:4])[0])); b = b[4 + n:]
    sys.argv[1:] = [d, cards, "x", "0"]
    PLANE = PL; UN = PL / (PL ** 2).sum(0)
    def whole(v):
        n = len(v); v = v.astype(np.float32); f = v.reshape(n, -1, 3); low = np.partition(f, 70, axis=1)[:, 70][:, None, None]; v = np.maximum(v - .85 * low, 0); v = v / (v.mean((1, 2), keepdims=True) + 3)
        y = v @ np.array([.11, .59, .30], np.float32); c = np.clip(np.stack([v[..., 2] - y, v[..., 0] - y], 1).reshape(n, 2, 22, 2, 16, 2).mean((3, 5)), -2, 2); s = np.log(y + .12).reshape(n, -1); s = s - (s @ UN) @ PLANE.T; s = s / (s.std(1, keepdims=True) + .05); return np.concatenate([s, c.reshape(n, -1)], 1)
    B = np.concatenate([np.where(np.maximum(whole(clean[a:a + 4096]) @ P[0] + P[1], 0) @ P[2] + P[3] > 0, 1, -1).astype(np.int8) for a in range(0, len(ids), 4096)]); print(len(B), "cards", flush=True)
    net = torch.nn.Sequential(torch.nn.Linear(2112 + N, HIDDEN), torch.nn.ReLU(), torch.nn.Linear(HIDDEN, 256)).to(DEV); opt = torch.optim.Adam(net.parameters(), 1e-3)
    M = hide(np.random.default_rng(5), 60000)                # ready-made, drawn from at random
    def batch(k): r = np.random.default_rng(k); i = np.sort(r.choice(learn, BATCH, False)); return i, torch.from_numpy(np.array(views[r.integers(len(views))][i])), torch.from_numpy(M[r.integers(len(M), size=BATCH)])
    def check(step):
        at = np.flatnonzero(aside)[::4]; r = np.random.default_rng(9); m = hide(r, len(at)); q = net(torch.from_numpy(features(np.asarray(TEST[at]), m)).to(DEV)).detach().cpu().numpy(); s = q @ B.T.astype(np.float32) / np.abs(q).sum(1, keepdims=True); ok = names[s.argmax(1)] == names[at]; k = m.mean(1)
        print(step, f"{time.time()-t0:.0f} s", " ".join(f"shows {a:.2f}-{b:.2f}: {ok[(k >= a) & (k < b)].mean():.3f};" for a, b in ((.09, .2), (.2, .35), (.35, .6), (.6, 1.01))), flush=True)
        with open(out, "wb") as f:
            f.write(b"KHCOVER1")
            for t in (net[0].weight.T, net[0].bias, net[2].weight.T, net[2].bias): p = t.detach().cpu().numpy(); s = float(np.abs(p).max()) / 127; f.write(struct.pack("<f", s)); f.write(np.round(p / s).astype(np.int8).tobytes())
    t0 = time.time(); step = 0; mark = t0
    with ThreadPoolExecutor(5) as ex:
        ahead = [ex.submit(batch, k) for k in range(8)]
        while (g := (time.time() - t0) / 60 / minutes) < 1:
            i, x, m = ahead.pop(0).result(); ahead.append(ex.submit(batch, step + 8)); step += 1
            for o in opt.param_groups: o["lr"] = 1.2e-3 * min(1, step / 200) * (.5 + .5 * np.cos(np.pi * g)) + 1e-6
            q = net(features_on(x.to(DEV), m.to(DEV))); b = torch.from_numpy(B[i].astype(np.float32)).to(DEV); s = torch.nn.functional.normalize(q, dim=1) @ b.T * 1.75
            nm = torch.from_numpy(names[i].astype(np.int64)).to(DEV); same = (nm[:, None] == nm[None]) & ~torch.eye(BATCH, dtype=torch.bool, device=DEV); s = s.masked_fill(same, -50)
            L = torch.nn.functional.cross_entropy(s, torch.arange(BATCH, device=DEV)); opt.zero_grad(); L.backward(); opt.step()
            if step % 500 == 0: print(step, f"loss {L.item():.3f}", flush=True)
            if time.time() - mark > 200: mark = time.time(); check(step)
    check("end")
