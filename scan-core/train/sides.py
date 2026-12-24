#!/usr/bin/env python3
"""Trains the four small networks that place a card's sides exactly (src/sides.rs), from test photos whose
true corners are known (train/photos.py): sides.py <out> <folders of photos…>
Each looks at a strip along one side, drawn flat from corners that are nearly right, and says how far off the
side is at both ends. One card in five is kept aside to check."""
import json, os, struct, sys, zlib
import cv2, numpy as np
from concurrent.futures import ThreadPoolExecutor

ACROSS, ALONG, HIDDEN, TIMES = 40, 24, 96, int(os.environ.get("TIMES", 7))
OUT, IN, OVER = 0.065, 0.105, 0.03   # how far the strip goes outside and inside the card, and past its ends
UNIT = np.array([[0, 0], [1, 0], [1, 1], [0, 1]], np.float32)
# left, right, top, bottom: a point of the card for (across 0 = outside .. 1 = inside, along)
K = 88 / 63                          # the same distance across for every side: heights count less
def place(side, a, t):
    d = -OUT + (OUT + IN) * a; t = -OVER + (1 + 2 * OVER) * t
    return [(d, t), (1 - d, t), (t, d / K), (t, 1 - d / K)][side]
ENDS = [(0, 3), (1, 2), (0, 1), (3, 2)]

S = 3                                # samples per point each way
a, t = np.meshgrid((np.arange(ACROSS * S) + .5) / (ACROSS * S), (np.arange(ALONG * S) + .5) / (ALONG * S))
PLACES = [np.stack(np.broadcast_arrays(*place(s, a, t)), -1).astype(np.float32).reshape(1, -1, 2) for s in range(4)]

def strips(img, quad):
    M = cv2.getPerspectiveTransform(UNIT, quad.astype(np.float32)); out = []
    for s in range(4):
        p = cv2.perspectiveTransform(PLACES[s], M).reshape(ALONG * S, ACROSS * S, 2) - 0.5
        x = cv2.remap(img, p, None, cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE).astype(np.float32)
        x = x.reshape(ALONG, S, ACROSS, S).mean((1, 3)).ravel()
        out.append((x - x.mean()) / (x.std() + 4))
    return np.array(out)

def off(quad, true):
    """How far the true side is, at the ends of the side as it is thought to be (in card widths, + = inside)."""
    M = cv2.getPerspectiveTransform(quad.astype(np.float32), UNIT)
    c = cv2.perspectiveTransform(true.astype(np.float32).reshape(1, -1, 2), M)[0]; out = []
    for s, (i, j) in enumerate(ENDS):
        across, along = (c[:, 0], c[:, 1]) if s < 2 else (c[:, 1] * K, c[:, 0])
        full = K if s == 3 else 1
        k = (across[j] - across[i]) / (along[j] - along[i]); at0 = across[i] - k * along[i]
        e = np.array([at0, at0 + k])
        out.append(full - e if s in (1, 3) else e)
    return np.array(out) * 100

def one(job):
    folder, p, seed = job
    r = np.random.default_rng(seed); img = cv2.imread(f"{folder}/{p['file']}", cv2.IMREAD_GRAYSCALE)
    h, w = img.shape; q = np.array(p["corners"], np.float32) * [w, h]
    size = np.linalg.norm(q[0] - q[1]); X, Y = [], []
    for _ in range(TIMES):
        s = r.choice([0.004, 0.012, 0.022])
        j = q + (r.normal(0, s, (1, 2)) + r.normal(0, s, (4, 2))) * size + (q - q.mean(0)) * r.normal(0, s)
        X.append(strips(img, j)); Y.append(off(j, q))
    return zlib.crc32(p["id"].encode()) % 5 == 0, np.array(X, np.float16), np.array(Y, np.float32)

if __name__ == "__main__":
    cv2.setNumThreads(1)
    jobs = [(d, p, i) for d in sys.argv[2:] for i, p in enumerate(json.load(open(d + "/photos.json"))["photos"])]
    with ThreadPoolExecutor(16) as ex: D = list(ex.map(one, jobs))
    X, Y = (np.concatenate([d[k] for d in D if not d[0]]) for k in (1, 2)); TX, TY = (np.concatenate([d[k] for d in D if d[0]]) for k in (1, 2))
    del D; print(len(X), "to learn,", len(TX), "kept aside", flush=True)
    r = np.random.default_rng(1); n = ACROSS * ALONG
    def train(s):
        g = np.random.default_rng(s)
        P = [g.normal(0, 1 / np.sqrt(n), (n, HIDDEN)), np.zeros(HIDDEN), g.normal(0, 1 / np.sqrt(HIDDEN), (HIDDEN, 32)), np.zeros(32), np.zeros((32, 2)), np.zeros(2)]
        P = [p.astype(np.float32) for p in P]; m = [p * 0 for p in P]; v = [p * 0 for p in P]
        x, y = X[:, s], Y[:, s]; steps = int(os.environ.get("STEPS", 14000))
        for k in range(1, steps + 1):
            i = g.integers(len(x), size=384); a = x[i].astype(np.float32) * g.uniform(0.7, 1.3, (384, 1)).astype(np.float32); t = y[i]
            h1 = np.maximum(a @ P[0] + P[1], 0); h2 = np.maximum(h1 @ P[2] + P[3], 0); o = h2 @ P[4] + P[5]
            d = np.clip(o - t, -0.6, 0.6) / 384
            d2 = (d @ P[4].T) * (h2 > 0); d1 = (d2 @ P[2].T) * (h1 > 0)
            G = [a.T @ d1, d1.sum(0), h1.T @ d2, d2.sum(0), h2.T @ d, d.sum(0)]
            lr = 0.0015 * min(1, k / 300) * (1 + np.cos(np.pi * k / steps)) / 2
            for q in range(6):
                m[q] = .9 * m[q] + .1 * G[q]; v[q] = .999 * v[q] + .001 * G[q] ** 2
                P[q] = P[q] - lr * ((m[q] / (1 - .9 ** k)) / (np.sqrt(v[q] / (1 - .999 ** k)) + 1e-8) + (0.01 * P[q] if q in (0, 2) else 0))
        a = TX[:, s].astype(np.float32); h2 = np.maximum(np.maximum(a @ P[0] + P[1], 0) @ P[2] + P[3], 0); e = np.abs(h2 @ P[4] + P[5] - TY[:, s])
        return P, f"{'left right top bottom'.split()[s]}: off by {np.abs(TY[:, s]).mean():.2f} % of the width before; after, half under {np.median(e):.2f}, 90% under {np.quantile(e, .9):.2f}, 97% under {np.quantile(e, .97):.2f}"
    with ThreadPoolExecutor(4) as ex: R = list(ex.map(train, range(4)))
    with open(sys.argv[1], "wb") as f:
        f.write(b"KHSIDE01")
        for P, note in R:
            print(note)
            for p in P:
                s = float(np.abs(p).max()) / 127; f.write(struct.pack("<f", s)); f.write(np.round(p / s).astype(np.int8).tobytes())
