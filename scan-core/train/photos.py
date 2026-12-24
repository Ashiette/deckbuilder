#!/usr/bin/env python3
"""Makes test "photos" of cards from Scryfall's large pictures: angle, blur, glare, foil, sleeves, noise,
cluttered tables. photos.py <folder of <id>_0.png> <folder of small pictures> <out folder> [seed]
With SCENES=<folder of pictures of surfaces>, other photos: real tables, cloths and carpets, playmats, binder pages,
cards of the same colour, a hand, under every light (bulb, neon, coloured lamps, sun and shadow, against the light).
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
PER = int(os.environ.get("PER", 3))                    # photos of each card, with SCENES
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

# Under which light, with SCENES: one photo each per card.
LIGHTS = ["bulb", "candle", "neon", "daylight", "coloured", "twolamps", "shadow", "backlit", "haze", "screen"]
SURFACES = sorted(glob.glob(os.environ.get("SCENES", "") + "/*.jpg")) if os.environ.get("SCENES") else []

def cover(img, r, zoom=(1, 2.2)):
    """A part of a picture, turned, filling the photo."""
    h, w = img.shape[:2]; k = max(W * 1.5 / w, H * 1.5 / h) * r.uniform(*zoom)
    M = cv2.getRotationMatrix2D((w / 2, h / 2), r.uniform(-180, 180) if r.random() < .5 else r.normal(0, 6), k); room = (max(w, h) * k - H * 1.3) / 4
    M[:, 2] += (W / 2 - w / 2 + r.uniform(-1, 1) * max(0, room), H / 2 - h / 2 + r.uniform(-1, 1) * max(0, room))
    return cv2.warpAffine(img, M, (W, H), borderMode=cv2.BORDER_REFLECT).astype(np.float32)

def scene(r, small, card, box):
    """What lies under the card. box: where the card will be."""
    kind = r.choice(["surface", "playmat", "binder", "same", "pattern", "hand"], p=[.42, .17, .13, .1, .1, .08])
    pick = lambda: cv2.imread(small[r.integers(len(small))])
    if kind in ("surface", "hand"):
        bg = cover(cv2.imread(SURFACES[r.integers(len(SURFACES))]), r)
    elif kind == "playmat":                             # a card's art, very big, a little soft
        c = pick(); h, w = c.shape[:2]; bg = cv2.GaussianBlur(cover(c[int(.12 * h):int(.53 * h), int(.09 * w):int(.91 * w)], r, (1, 1.6)), (0, 0), 3)
        bg += cv2.resize(r.normal(0, r.uniform(1, 7), (H // 3, W // 3)).astype(np.float32), (W, H))[..., None]
    elif kind == "binder":                              # nine to a page: neighbours a few millimetres away
        x0, y0, x1, y1 = box; cw, ch = x1 - x0, y1 - y0; gap = cw * r.uniform(0.02, 0.1)
        bg = np.ones((H, W, 3), np.float32) * r.uniform(5, 250, 3)
        for i in (-1, 0, 1):
            for j in (-1, 0, 1):
                if (i or j) and r.random() < .93:
                    c = cv2.resize(pick(), (int(cw), int(ch)), interpolation=cv2.INTER_CUBIC); x, y = int(x0 + i * (cw + gap)), int(y0 + j * (ch + gap))
                    a, b, u, v = max(0, x), max(0, y), min(W, x + int(cw)), min(H, y + int(ch))
                    if u > a and v > b: bg[b:v, a:u] = c[b - y:v - y, a - x:u - x]
    elif kind == "same":                                # a table the colour of the card's border
        h, w = card.shape[:2]; c = card[int(.3 * h):int(.7 * h), int(.012 * w):int(.03 * w), :3].reshape(-1, 3).mean(0) + r.normal(0, 7, 3)
        bg = np.ones((H, W, 3), np.float32) * c + cv2.resize(r.normal(0, r.uniform(1, 9), (H // 9, W // 9)).astype(np.float32), (W, H), interpolation=cv2.INTER_CUBIC)[..., None]
    else:                                               # stripes, squares, dots: straight edges everywhere
        yy, xx = np.mgrid[0:H, 0:W].astype(np.float32); a = r.uniform(0, 3.2) if r.random() < .5 else 0; n = r.uniform(25, 160)
        u, v = (xx * np.cos(a) + yy * np.sin(a)) / n, (yy * np.cos(a) - xx * np.sin(a)) / n
        m = [np.sin(u * 6.28) > 0, (np.sin(u * 6.28) > 0) ^ (np.sin(v * 6.28) > 0), np.sin(u * 6.28) + np.sin(v * 6.28) > 1][r.integers(3)]
        bg = np.where(m[..., None], r.uniform(0, 255, 3), r.uniform(0, 255, 3)).astype(np.float32)
    if r.random() < .3:                                 # things lying around, some touching the card
        for _ in range(r.integers(1, 5)):
            c = r.uniform(0, 255, 3).tolist(); x, y = int(r.uniform(0, W)), int(r.uniform(0, H)); q = cv2.boxPoints(((x, y), (r.uniform(40, 500), r.uniform(12, 160)), r.uniform(0, 180)))
            cv2.fillConvexPoly(bg, q.astype(np.int32), c)
    return bg, kind

def lit(img, r, light):
    """The whole photo under a light. Colours are blue, green, red."""
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32); a = r.uniform(0, 6.3); side = ((xx / W - .5) * np.cos(a) + (yy / H - .5) * np.sin(a))[..., None]
    if light == "bulb": img = img * [r.uniform(.35, .65), r.uniform(.75, .92), 1.08] * r.uniform(.4, 1)
    if light == "candle": img = img * [r.uniform(.12, .32), r.uniform(.45, .68), 1.1] * r.uniform(.25, .7) * (1 + 1.1 * side)
    if light == "neon": img = img * [r.uniform(.75, .95), 1.08, r.uniform(.68, .88)] * r.uniform(.6, 1.05)
    if light == "daylight": img = img * [r.uniform(1.05, 1.35), r.uniform(.95, 1.05), r.uniform(.62, .88)] * r.uniform(.5, 1.1)
    if light in ("coloured", "screen"):                 # LED strips, a television: one or two strong colours
        hue = lambda: cv2.cvtColor(np.uint8([[[r.integers(180), r.integers(110, 215), 255]]]), cv2.COLOR_HSV2BGR)[0, 0].astype(np.float32) / 255
        one, two = hue(), hue() if light == "screen" else None
        img = img * (one if two is None else one * (.5 + side) + two * (.5 - side)) * r.uniform(.55, 1.15)
    if light == "twolamps": img = img * (np.array([.5, .85, 1.1]) * (.5 + side) + np.array([1.25, 1, .7]) * (.5 - side)) * r.uniform(.6, 1.2)
    if light == "shadow":                               # the phone's own shadow, or sun through a window
        img = img * (1 - r.uniform(.45, .8) / (1 + np.exp(-(side - r.uniform(-.25, .25)) * r.uniform(20, 250)))) * r.uniform(.85, 1.3)
    if light == "backlit": img = img * r.uniform(.14, .32) + 150 * np.clip(side + .1, 0, 1) * r.uniform(.2, 1)
    if light == "haze": img = img * r.uniform(.35, .6) + r.uniform(60, 140) * np.array([r.uniform(.9, 1.1), 1, r.uniform(.9, 1.1)])
    img = np.clip(img, 0, 255)
    if r.random() < .5: img = 255 * (img / 255) ** r.uniform(.7, 1.35)
    grey = img.mean(2, keepdims=True)
    return np.clip(grey + (img - grey) * r.uniform(.75, 1.35), 0, 255)   # how much the phone likes colours

def make(job):
    path, level, seed, out, small = job
    light, level = (level, ["easy", "normal", "normal", "hard"][seed % 4]) if level in LIGHTS else (None, level)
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
    bg = background(r, small) if not light else None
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
    if light: bg, kind = scene(r, small, card, (*pts.min(0), *pts.max(0)))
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
    shade = r.uniform(dark, 1.05) * (1 + r.uniform(-0.25, 0.25) * (xx / W - 0.5) + r.uniform(-0.25, 0.25) * (yy / H - 0.5))
    img = img * shade[..., None] * r.normal(1, 0.05, 3) if not light else lit(img, r, light)
    if light and kind == "hand":                        # fingers over the edge
        skin = np.array([r.uniform(60, 170), r.uniform(85, 190), r.uniform(120, 230)])
        for _ in range(r.integers(1, 4)):
            e = pts[r.integers(4)] * (t := r.uniform(0, 1)) + pts[r.integers(4)] * (1 - t); m = np.zeros((H, W), np.float32)
            cv2.ellipse(m, (int(e[0]), int(e[1])), (int(r.uniform(35, 60)), int(r.uniform(70, 170))), r.uniform(0, 180), 0, 360, 1, -1); m = cv2.GaussianBlur(m, (0, 0), 3)[..., None]
            if m[int(y0):int(y1), int(x0):int(x1)].sum() < .09 * (x1 - x0) * (y1 - y0): img = img * (1 - m) + skin * m
    if level == "dim":                                  # the hand moves, the bulb is yellow
        n = r.integers(2, 7); K = np.zeros((n, n), np.float32); a = r.uniform(0, np.pi)
        for t in np.linspace(-1, 1, 4 * n): K[int(round((n - 1) / 2 * (1 + t * np.sin(a)))), int(round((n - 1) / 2 * (1 + t * np.cos(a))))] = 1
        img = cv2.filter2D(img.astype(np.float32), -1, K / K.sum()) * [0.62, 0.88, 1.1]
    if r.random() < glare:                              # a lamp
        gx, gy = r.uniform(x0, x1), r.uniform(y0, y1); sx, sy = r.uniform(40, 150), r.uniform(40, 230)
        img += (r.uniform(90, 260) * np.exp(-((xx - gx) / sx) ** 2 - ((yy - gy) / sy) ** 2))[..., None]
    img = cv2.GaussianBlur(np.clip(img, 0, 255), (0, 0), max(0.3, r.uniform(0.4, 1) * blur))
    img = np.clip(img + r.normal(0, noise * r.uniform(0.4, 1), img.shape), 0, 255).astype(np.uint8)
    level = light or level
    name = f"{level}_{os.path.basename(path)[:36]}.jpg"
    cv2.imwrite(f"{out}/{name}", img, [cv2.IMWRITE_JPEG_QUALITY, q])
    return {"file": name, "level": level, "id": os.path.basename(path)[:36], "under": kind if light else "", "corners": (pts / [W, H]).tolist()}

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
    jobs = [(p, l, i * 10 + k + n * 100000, out, small) for i, p in enumerate(sorted(glob.glob(pngs + "/*_0.*"))) for k, l in (enumerate(LEVELS) if not SURFACES else [(k, LIGHTS[(i * 3 + k) % len(LIGHTS)]) for k in range(PER)]) if l not in FEW or i % 3 == 0]
    with ThreadPoolExecutor(12) as ex: done = list(ex.map(make, jobs))
    json.dump({"guide": GUIDE, "photos": done}, open(out + "/photos.json", "w"))
    print(len(done), "photos")
