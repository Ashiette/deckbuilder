#!/usr/bin/env python3
"""Pictures to train the fingerprint on (train/look.py).
views.py pack <folder of small pictures> <work folder>          every card shrunk to 73 x 102, in one file
views.py make <work folder> <first> <how many> <step> <seed>    badly photographed copies of them: views_<seed>.npy
views.py clean <work folder>                                    the cards as they are, drawn the same way: clean.npy
A view is what the app sees: the card inside its edge, 32 x 44 points."""
import glob, os, sys
import cv2, numpy as np
from concurrent.futures import ThreadPoolExecutor

w, h, W, H = 73, 102, 32, 44
AREA = (0.03, 0.02, 0.97, 0.98)                         # the same in src/look.rs
FLAT = np.array([[AREA[0], AREA[1]], [AREA[2], AREA[1]], [AREA[2], AREA[3]], [AREA[0], AREA[3]]], np.float32)
yy, xx = np.mgrid[0:H * 2, 0:W * 2].astype(np.float32)

def draw(img, quad, back):
    """quad: where the four corners of AREA are taken from, 0 to 1."""
    M = cv2.getPerspectiveTransform((quad * [w, h]).astype(np.float32), np.array([[0, 0], [W * 2, 0], [W * 2, H * 2], [0, H * 2]], np.float32))
    return cv2.warpPerspective(img, M, (W * 2, H * 2), flags=cv2.INTER_LINEAR, borderMode=cv2.BORDER_CONSTANT, borderValue=back)

def spoil(r, img):
    s = r.choice([0.003, 0.012, 0.026], p=[0.5, 0.35, 0.15])
    q = FLAT + r.normal(0, s, (1, 2)) + r.normal(0, s, (4, 2)) * 0.7 + (FLAT - 0.5) * r.normal(0, s)
    back = tuple(float(v) for v in r.uniform(0, 255, 3))
    x = draw(img, q, back).astype(np.float32)
    if r.random() < 0.35:                               # foil: a rainbow, or a sheen of one colour
        p = xx / W * r.uniform(-2, 2) + yy / H * r.uniform(-2, 2) + r.uniform(0, 6)
        p = p * r.uniform(0.5, 4)
        shine = np.stack([np.sin(p), np.sin(p + 2.1), np.sin(p + 4.2)], -1)
        x = x * (1 + r.uniform(0, 0.4) * shine) + r.uniform(0, 28) * shine
    if r.random() < 0.3:                                # the veil of a sleeve
        v = r.uniform(0.03, 0.3); x = x * (1 - v) + r.uniform(150, 250) * v
    light = r.uniform(0.15, 1.15) if r.random() < 0.5 else r.uniform(0.6, 1.15)
    ramp = 1 + r.uniform(-0.45, 0.45) * (xx / W / 2 - 0.5) + r.uniform(-0.45, 0.45) * (yy / H / 2 - 0.5)
    x = x * (light * ramp)[..., None] * np.exp(r.normal(0, r.choice([0.04, 0.16]), 3)).astype(np.float32)
    if r.random() < 0.2:                                # something's shadow over a part
        a = r.uniform(0, 6.3); d = (xx / W / 2 - r.uniform(.2, .8)) * np.cos(a) + (yy / H / 2 - r.uniform(.2, .8)) * np.sin(a)
        x *= (1 - r.uniform(0.2, 0.6) / (1 + np.exp(-d * r.uniform(8, 60))))[..., None]
    if r.random() < 0.55:                               # lamps
        for _ in range(r.integers(1, 4)):
            sx, sy = r.uniform(2.5, 17), r.uniform(2.5, 17); a = r.uniform(0, 3.2)
            dx, dy = xx - r.uniform(-4, W * 2 + 4), yy - r.uniform(-4, H * 2 + 4)
            u, v = dx * np.cos(a) + dy * np.sin(a), dy * np.cos(a) - dx * np.sin(a)
            x += (r.uniform(60, 330) * np.exp(-(u / sx) ** 2 - (v / sy) ** 2))[..., None]
    if r.random() < 0.25:                               # streaks on a sleeve
        for _ in range(r.integers(1, 4)):
            t = r.uniform(-1, 1); d = (xx * np.cos(t) + yy * np.sin(t)) / (H * 2) - r.uniform(0, 1)
            x += (r.uniform(20, 150) * np.exp(-(d / r.uniform(0.01, 0.07)) ** 2))[..., None]
    x = np.clip(x, 0, 255)
    if r.random() < 0.12:                               # a finger, another card's edge
        c = (int(r.choice([0, W * 2]) + r.normal(0, 5)), int(r.uniform(0, H * 2)))
        cv2.ellipse(x, c, (int(r.uniform(4, 16)), int(r.uniform(4, 16))), 0, 0, 360, tuple(float(v) for v in r.uniform(20, 230, 3)), -1)
    if r.random() < 0.5: x = cv2.GaussianBlur(x, (0, 0), r.uniform(0.4, 1.8))
    if r.random() < 0.3: x = 255 * (x / 255) ** r.uniform(0.65, 1.5)
    x = cv2.resize(x, (W, H), interpolation=cv2.INTER_AREA) + r.normal(0, r.uniform(0, 4), (H, W, 3)).astype(np.float32)
    return np.clip(x + 0.5, 0, 255).astype(np.uint8)

if __name__ == "__main__":
    cv2.setNumThreads(1); what = sys.argv[1]
    if what == "pack":
        files = sorted(glob.glob(sys.argv[2] + "/*.jpg")); out = sys.argv[3]; os.makedirs(out, exist_ok=True)
        A = np.lib.format.open_memmap(out + "/cards.npy", "w+", np.uint8, (len(files), h, w, 3))
        def one(i):
            p = cv2.imread(files[i])
            if p is not None: A[i] = cv2.resize(p, (w, h), interpolation=cv2.INTER_AREA)
        with ThreadPoolExecutor(12) as ex: list(ex.map(one, range(len(files)), chunksize=64))
        open(out + "/cards.txt", "w").write("\n".join(os.path.basename(f)[:-4] for f in files)); print(len(files))
    elif what == "clean":
        A = np.load(sys.argv[2] + "/cards.npy", mmap_mode="r")
        def one(i): return cv2.resize(draw(A[i], FLAT, (0, 0, 0)), (W, H), interpolation=cv2.INTER_AREA)
        with ThreadPoolExecutor(12) as ex: np.save(sys.argv[2] + "/clean.npy", np.stack(list(ex.map(one, range(len(A)), chunksize=256))))
    else:
        d, first, many, step, seed = sys.argv[2], *map(int, sys.argv[3:7]); A = np.load(d + "/cards.npy", mmap_mode="r")
        r = np.random.default_rng(seed); at = np.arange(first, len(A), step)[:many]
        np.save(f"{d}/views_{seed}.npy", np.stack([spoil(r, A[i]) for i in at]))
