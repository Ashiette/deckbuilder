#!/usr/bin/env python3
"""Tables with several cards, seen in 3D: side by side, in columns with only the titles showing, in fans, in piles,
spilling out of the picture; each card has its height, its shadow and its tilt. Some tables have no card.
tables.py shard <out.npz> <how many> <seed> <W> <H>         small pictures, to train the finder (train/find.py)
tables.py photos <out folder> <how many> <seed>             big ones with photos.json, to measure (scan-tables)
Settings: SMALL=<folder of small pictures>, BIG=<folder of large ones, for `photos`>, SURF=<folder of surfaces>,
KINDS=single,grid,… to choose the layouts."""
import glob, json, os, sys
import cv2, numpy as np
cv2.setNumThreads(1)

SMALL, BIG, SURF = (sorted(glob.glob(os.environ.get(k, "?") + "/*.*g")) for k in ("SMALL", "BIG", "SURF"))
CW, CH = 63 / 88, 1.0                                    # a card, its height is the unit
KINDS = dict(single=.2, grid=.17, cascade=.2, fan=.08, pile=.17, pair=.1, empty=.08)
STRIDE = 8

def rot(a): return np.array([[np.cos(a), -np.sin(a)], [np.sin(a), np.cos(a)]])

def layout(r, kind):
    """Cards from the bottom up: (x, y, angle, height above the table)."""
    n = {"single": 1, "pair": 2, "empty": 0}.get(kind) or int(r.integers(2, 8)); C = []
    if kind == "single": C = [(0, 0, 0, 0)]
    elif kind == "grid":
        cols = int(r.integers(1, 5)); g = r.uniform(0, .16); n = int(r.integers(2, 10)); j = r.uniform(0, .03)
        C = [((i % cols) * (CW + g) + r.normal(0, j), (i // cols) * (CH + g) + r.normal(0, j), r.normal(0, r.choice([.01, .07])), 0) for i in range(n)]
    elif kind == "cascade":
        for c in range(int(r.integers(1, 4))):
            d = r.uniform(.09, .34); lean = r.uniform(-.08, .08) if r.random() < .6 else r.uniform(-.4, .4); x0 = c * (CW + r.uniform(.02, .3))
            for i in range(int(r.integers(2, 7))): C.append((x0 + i * lean * d + r.normal(0, .012), i * d + r.normal(0, .01), r.normal(0, .02), i * .01))
    elif kind == "fan":
        a = r.uniform(.1, .32); deep = r.uniform(1.2, 2.5); way = r.choice([-1, 1])
        for i in range(n): t = way * (i - n / 2) * a; C.append((np.sin(t) * deep, -np.cos(t) * deep, t, i * .012))
    elif kind == "pile":
        s = r.uniform(.25, .75)
        for i in range(n): C.append((r.normal(0, s), r.normal(0, s), r.uniform(-3.2, 3.2) if r.random() < .35 else r.normal(0, .35), i * r.uniform(.01, .05)))
    elif kind == "pair":
        t = r.uniform(0, 6.3); d = r.uniform(.12, 1.1); C = [(0, 0, r.normal(0, .15), 0), (np.cos(t) * d * .8, np.sin(t) * d, r.normal(0, r.choice([.1, .8])), r.uniform(.01, .06))]
    if kind in ("grid", "cascade") and r.random() < .25:  # one more thrown on top
        k = C[r.integers(len(C))]; C.append((k[0] + r.normal(0, .4), k[1] + r.normal(0, .4), r.normal(0, .5), r.uniform(.03, .08)))
    return C

def texture(r, W, H):
    k = r.random(); base = r.uniform(5, 245, 3)
    if k < .62 and SURF:
        s = cv2.imread(SURF[r.integers(len(SURF))]); h, w = s.shape[:2]; z = max(W * 1.5 / w, H * 1.5 / h) * r.uniform(1, 2.2)
        M = cv2.getRotationMatrix2D((w / 2, h / 2), r.uniform(-180, 180) if r.random() < .5 else r.normal(0, 6), z); M[:, 2] += (W / 2 - w / 2, H / 2 - h / 2)
        return cv2.warpAffine(s, M, (W, H), borderMode=cv2.BORDER_REFLECT, flags=cv2.INTER_AREA).astype(np.float32)
    if k < .75:                                           # a playmat: a card's art, big and soft
        c = cv2.imread(SMALL[r.integers(len(SMALL))]); h, w = c.shape[:2]; c = c[int(.13 * h):int(.52 * h), int(.1 * w):int(.9 * w)]
        return cv2.GaussianBlur(cv2.resize(c, (W, H), interpolation=cv2.INTER_CUBIC), (0, 0), W / 260).astype(np.float32)
    if k < .85:                                           # squares and stripes
        yy, xx = np.mgrid[0:H, 0:W].astype(np.float32); a = r.uniform(0, 3.2); n = r.uniform(.03, .2) * W
        u, v = np.sin((xx * np.cos(a) + yy * np.sin(a)) / n * 6.28), np.sin((yy * np.cos(a) - xx * np.sin(a)) / n * 6.28)
        return np.where((u > 0 if r.random() < .5 else (u > 0) ^ (v > 0))[..., None], base, r.uniform(5, 245, 3)).astype(np.float32)
    if k < .92: base = r.uniform(4, 40) * np.ones(3)      # black, like a card's border
    return np.ones((H, W, 3), np.float32) * base + cv2.resize(r.normal(0, r.uniform(1, 12), (H // 6, W // 6)).astype(np.float32), (W, H), interpolation=cv2.INTER_CUBIC)[..., None]

def clutter(r, img, few):
    """Things that are not cards, some of a card's size: notes, phones, boxes, dice."""
    H, W = img.shape[:2]
    for _ in range(r.integers(0, few)):
        a = r.uniform(.05, .8) * H; q = cv2.boxPoints(((r.uniform(0, W), r.uniform(0, H)), (a * r.uniform(.2, 1), a), r.uniform(0, 180)))
        c = r.uniform(0, 255, 3); m = np.zeros((H, W), np.float32); cv2.fillConvexPoly(m, q.astype(np.int32), 1, cv2.LINE_AA); img = img * (1 - m[..., None]) + c * m[..., None]
        if r.random() < .5:
            q2 = q * .82 + q.mean(0) * .18; m[:] = 0; cv2.fillConvexPoly(m, q2.astype(np.int32), 1, cv2.LINE_AA); img = img * (1 - m[..., None]) + r.uniform(0, 255, 3) * m[..., None]
        if r.random() < .4:
            for t in np.linspace(.2, .8, int(r.integers(3, 9))):
                p, e = q[0] * (1 - t) + q[1] * t, q[3] * (1 - t) + q[2] * t; cv2.line(img, tuple(int(v) for v in p * .85 + e * .15), tuple(int(v) for v in p * .2 + e * .8), tuple(float(v) for v in 255 - c), max(1, H // 250))
    return img.astype(np.float32)

def lamp(r):
    k = r.random()
    if k < .5: return np.exp(r.normal(0, .07, 3))
    if k < .75: w = r.uniform(0, 1); return np.array([1 - .85 * w, 1 - .45 * w, 1.05])
    if k < .85: w = r.uniform(0, 1); return np.array([1.1, 1 - .1 * w, 1 - .4 * w])
    c = r.uniform(.15, 1, 3); return c / c.max()

def table(r, W, H, kind=None, big=False):
    """The picture, its cards [(id, corners, how much of it shows)], and which card each point shows (-1: none)."""
    kind = kind or r.choice(list(KINDS), p=np.array(list(KINDS.values())) / sum(KINDS.values()))
    C = np.array(layout(r, kind)).reshape(-1, 4); img = clutter(r, texture(r, W, H), 3 if len(C) else 7); who = np.full((H, W), -1, np.int8); out = []
    if len(C):
        a = r.normal(0, .12) if r.random() < .72 else r.uniform(-3.2, 3.2)
        P = C[:, :2] @ rot(a).T; ang = C[:, 2] + a; mid = (P.min(0) + P.max(0)) / 2; P = P - mid
        ext = np.array([np.abs(P[:, 0]).max() * 2 + (CW if abs(np.cos(a)) > .7 else CH), np.abs(P[:, 1]).max() * 2 + (CH if abs(np.cos(a)) > .7 else CW)])
        s = min(W / ext[0], H / ext[1]) * (r.uniform(.72, 1.02) if kind != "single" else r.uniform(.45, 1.0)) * (r.uniform(1, 1.5) if r.random() < .3 else 1)
        s = max(s, H * .24); at = np.array([W / 2, H / 2]) + r.normal(0, .05, 2) * (W, H) * (1 if r.random() < .8 else 3)
        rx, ry = r.normal(0, r.choice([.06, .28]), 2).clip(-.6, .6); R = np.array([[1, 0, 0], [0, np.cos(rx), -np.sin(rx)], [0, np.sin(rx), np.cos(rx)]]) @ np.array([[np.cos(ry), 0, np.sin(ry)], [0, 1, 0], [-np.sin(ry), 0, np.cos(ry)]])
        D = r.uniform(1.8, 4) * H / s                       # how far the camera is
        def project(p): q = p @ R.T; k = s * D / (D + q[:, 2]); return (q[:, :2] * k[:, None] + at).astype(np.float32)
        light = r.uniform(-1, 1, 2) * r.uniform(.5, 3); dark = r.uniform(.25, .75); sleeves = r.random() < .35; sleeve = r.uniform(5, 235, 3)
        faces = BIG if big else SMALL
        for i, (x, y, t, z) in enumerate(np.concatenate([P, ang[:, None], C[:, 3:]], 1)):
            path = faces[r.integers(len(faces))]; c = cv2.imread(path); h, w = c.shape[:2]; lift = r.normal(0, .02, 2) * (z > 0)
            box = np.array([[-CW / 2, -CH / 2], [CW / 2, -CH / 2], [CW / 2, CH / 2], [-CW / 2, CH / 2]])
            def corners(grow=0., up=0., move=(0, 0)):
                b = box * (1 + np.array([grow / CW, grow]) * 2); deep = -(z + up) - (b @ lift) ; return project(np.concatenate([b @ rot(t).T + (x, y) + move, deep[:, None]], 1))
            q = corners()
            if (q.max(0) < 0).any() or (q.min(0) > (W, H)).any(): continue
            def fill(q): m = np.zeros((H, W), np.float32); cv2.fillConvexPoly(m, np.round(q * 8).astype(np.int32), 1, cv2.LINE_AA, 3); return m
            sh = cv2.GaussianBlur(fill(corners(.004, 0, light * (z + .008))), (0, 0), max(.5, s * (.008 + z * .35))); img *= (1 - dark * sh)[..., None]
            if sleeves:
                m = fill(corners(.024))[..., None]; img = img * (1 - m) + (img * .4 + sleeve * .6 if sleeve[0] > 120 else sleeve) * m; who[m[..., 0] > .5] = -1
            px = c.astype(np.float32); k = np.linalg.norm(q[0] - q[3]) / h
            if k < .6: c = cv2.resize(c, None, fx=max(.2, k * 1.3), fy=max(.2, k * 1.3), interpolation=cv2.INTER_AREA); px = c.astype(np.float32); h, w = c.shape[:2]
            if r.random() < .2:
                yy, xx = np.mgrid[0:h, 0:w]; ph = (xx * r.uniform(-1, 1) + yy) / h * r.uniform(3, 9) + r.uniform(0, 6); sn = np.stack([np.sin(ph), np.sin(ph + 2.1), np.sin(ph + 4.2)], -1); px = np.clip(px * (1 + .22 * sn) + 14 * sn, 0, 255)
            if sleeves: v = r.uniform(.02, .16); px = px * (1 - v) + 235 * v
            a4 = np.zeros((h, w), np.float32); rad = max(2, int(w * .047)); cv2.rectangle(a4, (rad, 0), (w - rad, h), 1, -1); cv2.rectangle(a4, (0, rad), (w, h - rad), 1, -1)
            for u in ((rad, rad), (w - rad, rad), (rad, h - rad), (w - rad, h - rad)): cv2.circle(a4, u, rad, 1, -1)
            M = cv2.getPerspectiveTransform(np.array([[0, 0], [w, 0], [w, h], [0, h]], np.float32), q)
            m = cv2.warpPerspective(a4, M, (W, H), flags=cv2.INTER_LINEAR); img = img * (1 - m[..., None]) + cv2.warpPerspective(px * r.uniform(.88, 1.08), M, (W, H), flags=cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE) * m[..., None]
            who[m > .5] = len(out); area = abs(cv2.contourArea(q)); out.append([os.path.basename(path)[:36], q, area])
        if r.random() < .15:                                # a hand, a die on the cards
            for _ in range(r.integers(1, 4)):
                m = np.zeros((H, W), np.float32); cv2.ellipse(m, (int(r.uniform(0, W)), int(r.uniform(0, H))), (int(r.uniform(.03, .06) * H), int(r.uniform(.04, .16) * H)), r.uniform(0, 180), 0, 360, 1, -1, cv2.LINE_AA)
                img = img * (1 - m[..., None]) + np.array([r.uniform(60, 170), r.uniform(85, 190), r.uniform(120, 230)]) * m[..., None]; who[m > .5] = -1
        out = [(i, q, float((who == k).sum()) / a) for k, (i, q, a) in enumerate(out)]
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32); t = r.uniform(0, 6.3); side = ((xx / W - .5) * np.cos(t) + (yy / H - .5) * np.sin(t))[..., None]
    img = img * lamp(r) * (1 + r.uniform(0, .8) * side) * (r.uniform(.15, .6) if r.random() < .3 else r.uniform(.6, 1.25))
    if r.random() < .2: img = img * (1 - r.uniform(.3, .75) / (1 + np.exp(-(side - r.uniform(-.3, .3)) * r.uniform(15, 200))))
    if r.random() < .12: img = img * r.uniform(.4, .8) + r.uniform(20, 110)
    if r.random() < .4:
        for _ in range(r.integers(1, 3)): gx, gy, sx, sy = r.uniform(0, W), r.uniform(0, H), r.uniform(.03, .14) * H, r.uniform(.03, .18) * H; img = img + (r.uniform(70, 260) * np.exp(-((xx - gx) / sx) ** 2 - ((yy - gy) / sy) ** 2))[..., None]
    img = np.clip(img, 0, 255)
    if r.random() < .6: img = cv2.GaussianBlur(img, (0, 0), r.uniform(.3, 1.1) * (H / 900 + .3))
    return np.clip(img + r.normal(0, r.uniform(0, 7), img.shape), 0, 255).astype(np.uint8), out, who, kind

MOST = 24
if __name__ == "__main__":
    what, out, many, seed = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]); r = np.random.default_rng(seed)
    if os.environ.get("KINDS"): KINDS = {k: 1 for k in os.environ["KINDS"].split(",")}
    if what == "shard":
        W, H = int(sys.argv[5]), int(sys.argv[6]); I = np.zeros((many, H, W, 3), np.uint8); Q = np.zeros((many, MOST, 4, 2), np.float32); V = np.zeros((many, MOST), np.float32); O = np.zeros((many, H // STRIDE, W // STRIDE), np.int8)
        for i in range(many):
            img, cards, who, _ = table(r, W, H); I[i] = img; O[i] = who[STRIDE // 2::STRIDE, STRIDE // 2::STRIDE]
            for k, (_, q, v) in enumerate(cards[:MOST]): Q[i, k] = q; V[i, k] = v
            O[i][O[i] >= MOST] = -1
        np.savez(out, I=I, Q=Q, V=V, O=O)
    else:
        os.makedirs(out, exist_ok=True); L = []
        for i in range(many):
            W, H = (1080, 1440) if i % 4 else (1440, 1080); img, cards, _, kind = table(r, W, H, big=True); f = f"{kind}_{seed}_{i}.jpg"; cv2.imwrite(f"{out}/{f}", img, [cv2.IMWRITE_JPEG_QUALITY, 86])
            L.append({"file": f, "level": kind, "cards": [{"id": c, "corners": (q / (W, H)).tolist(), "shows": round(v, 3)} for c, q, v in cards]})
        json.dump({"photos": L}, open(f"{out}/photos_{seed}.json", "w"))
