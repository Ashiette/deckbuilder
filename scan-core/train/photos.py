#!/usr/bin/env python3
"""Makes test "photos" of cards from Scryfall's large pictures: angle, blur, glare, foil, sleeves, noise,
cluttered tables. photos.py <folder of <id>_0.png> <folder of small pictures> <out folder>
Needs python-opencv. Used by scripts/scan-bench.sh; nothing here goes in the app."""
import glob, json, os, sys
import cv2, numpy as np
from concurrent.futures import ThreadPoolExecutor

W, H = 1080, 1440
GUIDE = [0.10, 0.08, 0.90, 0.92]
LEVELS = {  # blur, noise, tilt, glare chance, foil chance, darkest light, jpeg
    "easy": (0.6, 2, 0.012, 0.0, 0.0, 0.85, 88),
    "normal": (1.3, 5, 0.03, 0.25, 0.10, 0.6, 82),
    "hard": (2.6, 11, 0.055, 0.6, 0.3, 0.35, 70),
    "sleeved": (1.3, 5, 0.03, 0.4, 0.1, 0.6, 82),     # coloured sleeves, a veil of light, streaks
    "skewed": (1.3, 5, 0.03, 0.15, 0.1, 0.6, 82),     # turned up to 20 degrees, seen from the side
    "dim": (1.6, 16, 0.03, 0.15, 0.1, 0.12, 78),      # an evening lamp: dark, yellow, grainy, moving
}
FEW = ("sleeved", "skewed", "dim")                      # made for one card in three

def background(r, small):
    kind = r.integers(5)
    base = r.integers(15, 235, 3).astype(np.float32)
    if kind == 0: base[:] = r.integers(5, 40)          # a dark playmat
    if kind == 1: base[:] = r.integers(205, 245)       # a white table
    bg = np.ones((H, W, 3), np.float32) * base
    n = cv2.resize(r.normal(0, 1, (H // 40, W // (4 if kind == 2 else 40), 3)).astype(np.float32), (W, H), interpolation=cv2.INTER_CUBIC)
    bg += n.mean(axis=2, keepdims=True) * r.uniform(3, 22)
    if kind == 4:                                       # other cards around
        for _ in range(7):
            c = cv2.imread(small[r.integers(len(small))])
            if c is None: continue
            s = r.uniform(3.5, 5.5)
            M = cv2.getRotationMatrix2D((73, 102), r.uniform(-60, 60), s)
            M[:, 2] += (r.uniform(-100, W), r.uniform(-100, H))
            m = cv2.warpAffine(np.ones(c.shape[:2], np.float32), M, (W, H))[..., None]
            bg = bg * (1 - m) + cv2.warpAffine(c, M, (W, H)).astype(np.float32) * m
    return bg

def make(job):
    path, level, seed, out, small = job
    r = np.random.default_rng(seed)
    blur, noise, tilt, glare, foil, dark, q = LEVELS[level]
    card = cv2.imread(path)
    h, w = card.shape[:2]
    rgb = card[..., :3].astype(np.float32)
    # Rounded corners, whatever the picture has there.
    a = np.zeros((h, w), np.float32); rad = int(w * 0.047)
    cv2.rectangle(a, (rad, 0), (w - rad, h), 1, -1); cv2.rectangle(a, (0, rad), (w, h - rad), 1, -1)
    for c in ((rad, rad), (w - rad, rad), (rad, h - rad), (w - rad, h - rad)): cv2.circle(a, c, rad, 1, -1)
    if r.random() < foil:
        yy, xx = np.mgrid[0:h, 0:w]
        ph = (xx * r.uniform(-1, 1) + yy) / h * r.uniform(4, 9) + r.uniform(0, 6)
        shine = np.stack([np.sin(ph), np.sin(ph + 2.1), np.sin(ph + 4.2)], -1)
        rgb = np.clip(rgb * (1 + 0.22 * shine) + 14 * shine, 0, 255)
    bg = background(r, small)
    x0, y0, x1, y1 = GUIDE[0] * W, GUIDE[1] * H, GUIDE[2] * W, GUIDE[3] * H
    cx, cy = (x0 + x1) / 2 + r.normal(0, tilt) * W * 0.6, (y0 + y1) / 2 + r.normal(0, tilt) * H * 0.5
    s = r.uniform(0.90, 1.03); ch = (y1 - y0) * s; cw = ch * 63 / 88
    ang = r.normal(0, tilt * 1.2)
    pts = np.array([[-cw/2, -ch/2], [cw/2, -ch/2], [cw/2, ch/2], [-cw/2, ch/2]], np.float32)
    pts = pts @ np.array([[np.cos(ang), np.sin(ang)], [-np.sin(ang), np.cos(ang)]], np.float32) + [cx, cy]
    pts = (pts + r.uniform(-tilt, tilt, (4, 2)) * cw * 0.6).astype(np.float32)
    if level == "skewed":                               # a real camera: turned, then tilted away
        rx, ry, rz = r.uniform(-0.6, 0.6), r.uniform(-0.5, 0.5), r.uniform(-0.35, 0.35)
        X = np.array([[1, 0, 0], [0, np.cos(rx), -np.sin(rx)], [0, np.sin(rx), np.cos(rx)]])
        Y = np.array([[np.cos(ry), 0, np.sin(ry)], [0, 1, 0], [-np.sin(ry), 0, np.cos(ry)]])
        Z = np.array([[np.cos(rz), -np.sin(rz), 0], [np.sin(rz), np.cos(rz), 0], [0, 0, 1]])
        p = np.array([[-cw/2, -ch/2, 0], [cw/2, -ch/2, 0], [cw/2, ch/2, 0], [-cw/2, ch/2, 0]]) @ (Z @ X @ Y).T
        k = 0.88 * 2.6 * ch / (p[:, 2] + 2.6 * ch)
        pts = np.stack([p[:, 0] * k + cx, p[:, 1] * k + cy], 1).astype(np.float32)
    src = np.array([[0, 0], [w, 0], [w, h], [0, h]], np.float32)
    M = cv2.getPerspectiveTransform(src, pts)
    if level == "sleeved":                              # matte or shiny, its back's colour around the card
        b = w * 0.026
        Q = cv2.perspectiveTransform(np.array([[[-b, -b], [w + b, -b], [w + b, h + b * 2.2], [-b, h + b * 2.2]]], np.float32), M)[0]
        m = np.zeros((H, W), np.float32); cv2.fillConvexPoly(m, Q.astype(np.int32), 1, cv2.LINE_AA)
        bg = bg * (1 - m[..., None]) + r.uniform(5, 230, 3) * m[..., None]
        rgb = rgb * (1 - (v := r.uniform(0.04, 0.22))) + 235 * v
        yy, xx = np.mgrid[0:h, 0:w]
        for _ in range(r.integers(1, 4)):
            t = r.uniform(-1, 1); d = (xx * np.cos(t) + yy * np.sin(t)) / h - r.uniform(0, 1)
            rgb = rgb + (r.uniform(20, 110) * np.exp(-(d / r.uniform(0.01, 0.06)) ** 2))[..., None]
        rgb = np.clip(rgb, 0, 255)
    elif r.random() < 0.3:                              # a sleeve: a clear edge around the card
        b = w * 0.024
        Q = cv2.perspectiveTransform(np.array([[[-b, -b], [w + b, -b], [w + b, h + b * 1.6], [-b, h + b * 1.6]]], np.float32), M)[0]
        m = np.zeros((H, W), np.float32); cv2.fillConvexPoly(m, Q.astype(np.int32), 1, cv2.LINE_AA)
        bg = bg * (1 - 0.35 * m[..., None]) + 0.35 * r.uniform(60, 220) * m[..., None]
    else:                                               # its shadow
        m = np.zeros((H, W), np.float32); cv2.fillConvexPoly(m, (pts + 7).astype(np.int32), 1)
        bg *= 1 - 0.45 * cv2.GaussianBlur(m, (0, 0), 9)[..., None]
    m = cv2.warpPerspective(a, M, (W, H), flags=cv2.INTER_AREA)[..., None]
    img = bg * (1 - m) + cv2.warpPerspective(rgb, M, (W, H), flags=cv2.INTER_AREA) * m
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    light = r.uniform(dark, 1.05) * (1 + r.uniform(-0.25, 0.25) * (xx / W - 0.5) + r.uniform(-0.25, 0.25) * (yy / H - 0.5))
    img = img * light[..., None] * r.normal(1, 0.05, 3)
    if level == "dim":                                  # the hand moves, the bulb is yellow
        n = r.integers(2, 7); K = np.zeros((n, n), np.float32); a = r.uniform(0, np.pi)
        for t in np.linspace(-1, 1, 4 * n): K[int(round((n - 1) / 2 * (1 + t * np.sin(a)))), int(round((n - 1) / 2 * (1 + t * np.cos(a))))] = 1
        img = cv2.filter2D(img.astype(np.float32), -1, K / K.sum()) * [0.62, 0.88, 1.1]
    if r.random() < glare:                              # a lamp
        gx, gy = r.uniform(x0, x1), r.uniform(y0, y1); sx, sy = r.uniform(40, 150), r.uniform(40, 230)
        img += (r.uniform(90, 260) * np.exp(-((xx - gx) / sx) ** 2 - ((yy - gy) / sy) ** 2))[..., None]
    img = cv2.GaussianBlur(np.clip(img, 0, 255), (0, 0), max(0.3, r.uniform(0.4, 1) * blur))
    img = np.clip(img + r.normal(0, noise * r.uniform(0.4, 1), img.shape), 0, 255).astype(np.uint8)
    name = f"{level}_{os.path.basename(path)[:36]}.jpg"
    cv2.imwrite(f"{out}/{name}", img, [cv2.IMWRITE_JPEG_QUALITY, q])
    return {"file": name, "level": level, "id": os.path.basename(path)[:36], "corners": (pts / [W, H]).tolist()}

def nothing(job):
    """A table without a card in the frame (other cards may lie around it)."""
    k, out, small = job
    r = np.random.default_rng(1000 + k)
    img = background(r, small)
    if k % 3 == 0:                                      # something card-shaped that is not a card
        c = r.uniform(0, 255, 3).tolist()
        img = np.clip(img, 0, 255).astype(np.uint8).copy()
        cv2.rectangle(img, (int(W * 0.12), int(H * 0.1)), (int(W * 0.88), int(H * 0.9)), c, -1)
        for _ in range(9): cv2.putText(img, "NOTES 123/456 EN", (int(W * 0.15), int(r.uniform(0.15, 0.88) * H)), 0, r.uniform(0.8, 2), (255 - c[0],) * 3, 3)
    img = np.clip(cv2.GaussianBlur(np.clip(img, 0, 255), (0, 0), 1) + r.normal(0, 4, img.shape), 0, 255).astype(np.uint8)
    cv2.imwrite(f"{out}/none_{k}.jpg", img, [cv2.IMWRITE_JPEG_QUALITY, 82])
    return {"file": f"none_{k}.jpg", "level": "none"}

if __name__ == "__main__":
    if sys.argv[1] == "--none":
        out = sys.argv[3]; os.makedirs(out, exist_ok=True)
        small = sorted(glob.glob(sys.argv[2] + "/*.jpg"))[:3000]
        with ThreadPoolExecutor(12) as ex: done = list(ex.map(nothing, [(k, out, small) for k in range(300)]))
        json.dump({"guide": GUIDE, "photos": done}, open(out + "/photos.json", "w"))
        sys.exit(print(len(done), "photos without a card"))
    pngs, smalls, out = sys.argv[1:4]
    os.makedirs(out, exist_ok=True)
    small = sorted(glob.glob(smalls + "/*.jpg"))[:3000]
    n = int(sys.argv[4]) if len(sys.argv) > 4 else 0      # another number: other random photos
    jobs = [(p, l, i * 10 + k + n * 100000, out, small) for i, p in enumerate(sorted(glob.glob(pngs + "/*_0.*"))) for k, l in enumerate(LEVELS) if l not in FEW or i % 3 == 0]
    with ThreadPoolExecutor(12) as ex: done = list(ex.map(make, jobs))
    json.dump({"guide": GUIDE, "photos": done}, open(out + "/photos.json", "w"))
    print(len(done), "photos")
