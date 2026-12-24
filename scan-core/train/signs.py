#!/usr/bin/env python3
"""Trains the small networks that look for a sign on the card (src/signs.rs):
  signs.py foil <out> <cards.jsonl.gz> <folders of scans…>   since 2015, "M15 ★ EN" on foils, "M15 • EN" on others
  signs.py list <out> <cards.jsonl.gz> <folders of scans…>   the planeswalker mark of The List, bottom left
One hidden layer, shown thousands of moved, blurred, grainy, badly lit copies. One scan in five is kept
aside to check. The third class is "neither can be seen"."""
import glob, gzip, json, os, struct, sys, zlib
import cv2, numpy as np

WHAT = sys.argv[1]
AREA = {"foil": (0.110, 0.9465, 0.152, 0.9735), "list": (0.018, 0.928, 0.086, 0.978)}[WHAT]   # the same in src/signs.rs
W, H, HIDDEN = 32, 28, 48
r = np.random.default_rng(4)

def cards():
    kind = {}
    for l in gzip.open(sys.argv[3], "rt"):
        l = l.strip().rstrip(",")
        if len(l) < 5: continue
        c = json.loads(l)
        if WHAT == "list": kind[c["id"]] = 0 if c["set"] == "plst" else 1
        elif c["frame"] == "2015" and c["released_at"] > "2014-07-01" and "foil" not in c["finishes"] or "nonfoil" not in c["finishes"]:
            kind[c["id"]] = 1 if "nonfoil" in c["finishes"] else 0
    out = []
    for f in sorted(f for d in sys.argv[4:] for f in glob.glob(d + "/*.*g")):
        b = os.path.basename(f); id = (b[2:] if b[1] == "_" else b)[:36]
        i = cv2.imread(f, cv2.IMREAD_GRAYSCALE) if id in kind else None
        if i is None: continue
        i = cv2.resize(i, (1000, 1396), interpolation=cv2.INTER_AREA if i.shape[1] > 1000 else cv2.INTER_CUBIC)
        out.append((zlib.crc32(id.encode()) % 5 == 0, kind[id], cv2.copyMakeBorder(i[1270:1396, 0:420], 0, 40, 40, 0, cv2.BORDER_CONSTANT, value=int(r.integers(10, 200)))))
    return out

def patch(c, kind, hard):
    x0, y0, x1, y1 = AREA[0] * 1000 + 40, AREA[1] * 1396 - 1270, AREA[2] * 1000 + 40, AREA[3] * 1396 - 1270
    dx, dy = r.normal(0, 3.2 * hard), r.normal(0, 4.0 * hard)
    if kind == 2 and WHAT == "list":                # nothing readable: a smear
        c = cv2.GaussianBlur(c, (0, 0), r.uniform(9, 20))
    elif kind == 2:                                # elsewhere on the line, or not on it at all
        if r.random() < .6: dx = r.uniform(50, 180) * (1 if r.random() < .8 else -0.35)
        else: dy = r.choice([-1, 1]) * r.uniform(20, 45)
    s, a = 1 + r.normal(0, .03 * hard), r.normal(0, .025 * hard)
    cx, cy = (x0 + x1) / 2 + dx, (y0 + y1) / 2 + dy
    kx, ky = (x1 - x0) / W * s, (y1 - y0) / H * s
    M = np.array([[kx * np.cos(a), -ky * np.sin(a), 0], [kx * np.sin(a), ky * np.cos(a), 0]], np.float32)
    M[0, 2] = cx - M[0, 0] * W / 2 - M[0, 1] * H / 2 + .5 * M[0, 0]; M[1, 2] = cy - M[1, 0] * W / 2 - M[1, 1] * H / 2 + .5 * M[1, 1]
    b = abs(r.normal(0, 1.5 * hard))
    if b > .3: c = cv2.GaussianBlur(c, (0, 0), b)
    p = cv2.warpAffine(c, M, (W, H), flags=cv2.INTER_LINEAR | cv2.WARP_INVERSE_MAP, borderMode=cv2.BORDER_REPLICATE).astype(np.float32)
    p = p * r.uniform(.25, 1) + r.uniform(0, 60) + r.normal(0, r.uniform(0, 9) * hard, p.shape)
    if r.random() < .3: p += np.linspace(0, r.uniform(-60, 60), W)[None] * r.random() + np.linspace(0, r.uniform(-60, 60), H)[:, None] * r.random()
    p = np.clip(p, 0, 255).ravel()
    return (p - p.mean()) / (p.std() + 4)

C = cards(); print(sum(c[1] == 0 for c in C), "with the sign,", sum(c[1] == 1 for c in C), "without")
def batch(D, n, hard):
    k = r.integers(0, len(D), n); neither = r.random(n) < .25
    y = np.array([2 if q else D[i][1] for i, q in zip(k, neither)])
    return np.stack([patch(D[i][2], t, hard) for i, t in zip(k, y)]).astype(np.float32), y

F, N = [c for c in C if not c[0] and c[1] == 0], [c for c in C if not c[0] and c[1] == 1]
k = max(len(F), len(N)); train = (F * (k // max(1, len(F)) + 1))[:k] + (N * (k // max(1, len(N)) + 1))[:k]
test = [c for c in C if c[0]]
X, Y = batch(train, 60000, 1.0)
P = [r.normal(0, .02, (W * H, HIDDEN)).astype(np.float32), np.zeros(HIDDEN, np.float32), r.normal(0, .1, (HIDDEN, 3)).astype(np.float32), np.zeros(3, np.float32)]
m, v, step = [p * 0 for p in P], [p * 0 for p in P], 0
def out(X): return np.maximum(X @ P[0] + P[1], 0) @ P[2] + P[3]
for epoch in range(14):
    for q in np.array_split(r.permutation(len(X)), len(X) // 128):
        x, y = X[q], Y[q]; h = np.maximum(x @ P[0] + P[1], 0); s = h @ P[2] + P[3]
        p = np.exp(s - s.max(1, keepdims=True)); p /= p.sum(1, keepdims=True); p[np.arange(len(q)), y] -= 1; p /= len(q)
        b = (p @ P[2].T) * (h > 0); g = [x.T @ b + 1e-4 * P[0], b.sum(0), h.T @ p + 1e-4 * P[2], p.sum(0)]; step += 1
        lr = 0.0015 * (1 if epoch < 8 else .3)
        for i in range(4):
            m[i] = .9 * m[i] + .1 * g[i]; v[i] = .999 * v[i] + .001 * g[i] ** 2
            P[i] -= lr * (m[i] / (1 - .9 ** step)) / (np.sqrt(v[i] / (1 - .999 ** step)) + 1e-8)
for hard in (.3, 1.0):
    x, y = batch(test, 6000, hard); g = out(x).argmax(1)
    print(f"kept aside, difficulty {hard}: " + ", ".join(f"{n} {np.mean(g[y == i] == i):.3f}" for i, n in enumerate(["with", "without", "neither"])), f"; without, said with {np.mean(g[y == 1] == 0):.3f}")
with open(sys.argv[2], "wb") as f:
    f.write(b"KHSIGN01")
    for p in P:                                    # each table as whole numbers from -127 to 127 and its scale
        s = float(np.abs(p).max()) / 127; f.write(struct.pack("<f", s)); f.write(np.round(p / s).astype(np.int8).tobytes())
