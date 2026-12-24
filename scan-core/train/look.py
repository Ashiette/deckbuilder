#!/usr/bin/env python3
"""Trains the fingerprint (src/look.rs): a small network that turns a picture of a card into 256 numbers whose
signs are the card's code in the index. look.py <work folder of views.py> <cards.jsonl.gz> <out> [steps]
It learns to bring a bad photo close to its own card and away from 2,000 others at a time. Cards whose name
falls in one group of twenty are never learnt from: they check that it works for cards to come."""
import glob, gzip, json, os, struct, sys, time, zlib
import numpy as np
from concurrent.futures import ThreadPoolExecutor

d, cards, out = sys.argv[1:4]; STEPS = int(sys.argv[4]) if len(sys.argv) > 4 else 6000
HIDDEN, BITS, BATCH = int(os.environ.get("HIDDEN", 384)), 256, int(os.environ.get("BATCH", 2048))

PLANE = np.stack([np.ones((44, 32)), (np.arange(32) - 15.5)[None].repeat(44, 0) / 32, (np.arange(44) - 21.5)[:, None].repeat(32, 1) / 44], -1).reshape(-1, 3).astype(np.float32)
UNPLANE = PLANE / (PLANE ** 2).sum(0)

def features(v):
    """v: n x 44 x 32 x 3 bytes, blue first. The lamp is taken out: haze (each colour's darkest points become black),
    its colour (each colour's mean becomes 1), its side (the slope of the light). Then the light, and the colour at half
    the size. The same as `features` in src/look.rs."""
    n = len(v); v = v.astype(np.float32); f = v.reshape(n, -1, 3)
    low = np.partition(f, 70, axis=1)[:, 70][:, None, None]                  # one point in twenty is darker
    v = np.maximum(v - 0.85 * low, 0); v = v / (v.mean((1, 2), keepdims=True) + 3)
    y = v @ np.array([0.11, 0.59, 0.30], np.float32)
    c = np.stack([v[..., 2] - y, v[..., 0] - y], 1).reshape(n, 2, 22, 2, 16, 2).mean((3, 5)); c = np.clip(c, -2, 2)
    s = np.log(y + 0.12).reshape(n, -1); s = s - (s @ UNPLANE) @ PLANE.T; s = s / (s.std(1, keepdims=True) + 0.05)
    return np.concatenate([s, c.reshape(n, -1)], 1)

name = {}
for l in gzip.open(cards, "rt"):
    l = l.strip().rstrip(",")
    if len(l) > 5: c = json.loads(l); name[c["id"]] = c["name"]
ids = open(d + "/cards.txt").read().split("\n"); names = np.array([zlib.crc32(name.get(i[:36], i).encode()) for i in ids])
aside = names % 20 == 0; learn = np.flatnonzero(~aside); N = len(ids)
clean = np.load(d + "/clean.npy"); views = [np.load(f, mmap_mode="r") for f in sorted(glob.glob(d + "/views_*.npy"))]; views = [v for v in views if len(v) == N]
TEST = views.pop()
print(N, "cards,", aside.sum(), "kept aside,", len(views), "views of each", flush=True)
g = np.random.default_rng(3); n = 44 * 32 + 2 * 22 * 16
P = [g.normal(0, 1 / np.sqrt(n), (n, HIDDEN)), np.zeros(HIDDEN), g.normal(0, 1 / np.sqrt(HIDDEN), (HIDDEN, BITS)), np.zeros(BITS)]
P = [p.astype(np.float32) for p in P]
if os.environ.get("FROM"):
    b = open(os.environ["FROM"], "rb").read()[8:]
    for k, p in enumerate(P): s, = struct.unpack("<f", b[:4]); P[k] = np.frombuffer(b[4:4 + p.size], np.int8).reshape(p.shape).astype(np.float32) * s; b = b[4 + p.size:]
m = [p * 0 for p in P]; v = [p * 0 for p in P]

def run(x): h = np.maximum(x @ P[0] + P[1], 0); return h, h @ P[2] + P[3]
def back(x, h, do): dh = (do @ P[2].T) * (h > 0); return [x.T @ dh, dh.sum(0), h.T @ do, do.sum(0)]
def batch(seed):
    r = np.random.default_rng(seed); i = np.sort(r.choice(learn, BATCH, replace=False)); V = views[r.integers(len(views))]
    return i, features(np.asarray(V[i])), features(clean[i])
def check(k, full=False):
    B = np.concatenate([np.sign(run(features(clean[a:a + 4096]))[1]) for a in range(0, N, 4096)]).astype(np.float32); B[B == 0] = 1
    note = []
    for what, at in (("kept aside", np.flatnonzero(aside)[::2 if full else 5]), ("learnt", learn[::40 if full else 100])):
        q = run(features(np.asarray(TEST[at])))[1]; s = q @ B.T / np.abs(q).sum(1, keepdims=True); best = s.argmax(1)
        own = np.array([s[j][names == names[a]].max() for j, a in enumerate(at)]); other = np.array([s[j][names != names[a]].max() for j, a in enumerate(at)])
        note.append(f"{what}: card {np.mean(names[best] == names[at]):.4f}, own beats others by {np.quantile(own - other, .02):+.3f} (worst 2%), other's difference {500 * (1 - np.quantile(other, .99)):.0f} (closest 1%)")
    print(k, "; ".join(note), f"on 1 {B.mean():+.2f}", flush=True)

t = time.time()
with ThreadPoolExecutor(8) as ex:
    ahead = [ex.submit(batch, s) for s in range(10)]
    for k in range(1, STEPS + 1):
        i, xq, xr = ahead.pop(0).result(); ahead.append(ex.submit(batch, k + 9))
        hq, q = run(xq); hr, r = run(xr)
        b = np.where(r > 0, 1, -1).astype(np.float32)
        nq = np.sqrt((q * q).sum(1, keepdims=True)) + 1e-6; u = q / nq
        T = 28 / 16                                          # sharpness, over the code's length
        s = u @ b.T * T; same = names[i][:, None] == names[i][None]; np.fill_diagonal(same, False); s[same] = -50
        a = np.exp(s - s.max(1, keepdims=True)); a /= a.sum(1, keepdims=True); c = np.exp(s - s.max(0)); c /= c.sum(0)
        loss = -np.log(a.diagonal() + 1e-9).mean(); e = (a + c) / 2; e[np.arange(BATCH), np.arange(BATCH)] -= 1; e *= T / BATCH
        du = e @ b; dq = (du - u * (u * du).sum(1, keepdims=True)) / nq
        db = e.T @ u                                         # through the sign, as if it was not there
        size = np.abs(r).mean(1, keepdims=True); db = db * (np.abs(r) < 3 * size) / size
        dr = db + 0.02 * np.sign(r) * (np.abs(r) - size) / size / BATCH / 16 + 0.05 * r.mean(0) / size.mean() / BATCH / 16
        G = [x + y for x, y in zip(back(xq, hq, dq), back(xr, hr, dr))]
        lr = 0.0012 * min(1, k / 200) * (1 + np.cos(np.pi * k / STEPS)) / 2
        for j in range(4):
            m[j] += .1 * (G[j] - m[j]); v[j] += .002 * (G[j] * G[j] - v[j])
            P[j] -= lr * ((m[j] / (1 - .9 ** k)) / (np.sqrt(v[j] / (1 - .998 ** k)) + 1e-9) + (0.01 * P[j] if j in (0, 2) else 0))
        if k % 500 == 0: print(k, f"loss {loss:.3f}, {time.time() - t:.0f} s", flush=True)
        if k % 2000 == 0 or k == STEPS: check(k, k == STEPS)
with open(out, "wb") as f:
    f.write(b"KHLOOK02")
    for p in P: s = float(np.abs(p).max()) / 127; f.write(struct.pack("<f", s)); f.write(np.round(p / s).astype(np.int8).tobytes())
