#!/usr/bin/env python3
"""Learns how much each clue counts to tell printings apart (WEIGHTS in src/lib.rs).
rank.py <clues.jsonl from scan-bench --clues=…> [more…]: a softmax over each photo's printings, trained by
gradient descent; one card in five is kept aside to check. Prints the weights."""
import json, sys, zlib
import numpy as np

def load(files):
    out = []
    for f in files:
        for line in open(f):
            d = json.loads(line)
            ids = [c[0] for c in d["clues"]]
            if not d["right"] or len(d["right"]) == len(ids): continue
            good = np.zeros(len(ids)); good[d["right"]] = 1
            out.append((zlib.crc32(d["id"].encode()) % 5 == 0, np.array([c[1] for c in d["clues"]]), good))
    return out

data = load(sys.argv[1:])
train, test = [d for d in data if not d[0]], [d for d in data if d[0]]
n = data[0][1].shape[1]
def right(w, D): return np.mean([y[np.argmax(x @ w)] for _, x, y in D])
RARE = n - 1                       # a habit of collections, not of these photos: fixed
w = np.zeros(n); w[0] = 1; w[RARE] = -0.7
m = np.zeros(n); v = np.zeros(n)
X = np.concatenate([x for _, x, _ in train]); at = np.cumsum([0] + [len(x) for _, x, _ in train])
Y = np.concatenate([y for _, _, y in train]); G = np.repeat(np.arange(len(train)), np.diff(at))
for step in range(1, 4001):
    s = X @ w; top = np.maximum.reduceat(s, at[:-1]); p = np.exp(s - top[G]); q = p * Y; p /= np.add.reduceat(p, at[:-1])[G]; q /= np.add.reduceat(q, at[:-1])[G]
    g = (X.T @ (p - q)) / len(train) + 0.002 * w
    m = 0.9 * m + 0.1 * g; v = 0.999 * v + 0.001 * g * g
    w -= 0.02 * (m / (1 - 0.9 ** step)) / (np.sqrt(v / (1 - 0.999 ** step)) + 1e-8)
    w[RARE] = -0.7
print(f"{len(train)} photos to learn: {right(w, train):.3f} right; {len(test)} kept aside: {right(w, test):.3f}")
print("[" + ", ".join(f"{x:.3f}" for x in w) + "]")
