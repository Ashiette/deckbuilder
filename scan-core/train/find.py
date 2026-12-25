#!/usr/bin/env python3
"""The finder: every card in a small picture of a table, also partly covered, also spilling out; nothing where there is
nothing. Each point of a grid (one every 8 pixels) says: does it show a card, where are that card's four corners (first
the top left one of the card itself), how sure of each, and how much of the card shows. Needs PyTorch.
find.py train <folder of shards> <out.pt> <minutes> [start.pt]
find.py check <net.pt> <check.npz>
find.py export <net.pt> <out.onnx>"""
import glob, os, sys, time
import numpy as np, torch, torch.nn as nn, torch.nn.functional as F

STRIDE, UNIT = 8, 64.0
DEV = "cuda" if torch.cuda.is_available() else "cpu"           # scripts/train-gpu.sh; the processor works too, slower
BATCH = 128 if DEV == "cuda" else 32
def conv(i, o, k=3, s=1, g=1): return nn.Sequential(nn.Conv2d(i, o, k, s, k // 2, groups=g, bias=False), nn.BatchNorm2d(o), nn.ReLU(inplace=True))
class Block(nn.Module):
    def __init__(self, i, o, s=1, k=3, grow=3):
        super().__init__(); m = i * grow; self.same = i == o and s == 1
        self.f = nn.Sequential(conv(i, m, 1), conv(m, m, k, s, m), nn.Conv2d(m, o, 1, bias=False), nn.BatchNorm2d(o))
    def forward(self, x): return x + self.f(x) if self.same else self.f(x)
class Finder(nn.Module):
    def __init__(self):
        super().__init__()
        self.a = nn.Sequential(conv(3, 16, 3, 2), Block(16, 24, 2), Block(24, 24))
        self.b = nn.Sequential(Block(24, 40, 2, 5), Block(40, 40, 1, 5), Block(40, 40))
        self.c = nn.Sequential(Block(40, 80, 2, 5), Block(80, 80, 1, 5), Block(80, 80, 1, 5), Block(80, 80))
        self.d = nn.Sequential(Block(80, 128, 2, 5), Block(128, 128, 1, 5), Block(128, 128, 1, 5), Block(128, 128, 1, 5))
        self.dc, self.cc, self.cb, self.bb = conv(128, 64, 1), conv(80, 64, 1), conv(64, 64, 1), conv(40, 64, 1)
        self.mc, self.mb = Block(64, 64, 1, 5, 2), nn.Sequential(Block(64, 64, 1, 5, 2), Block(64, 64, 1, 5, 2))
        self.out = nn.Conv2d(64, 14, 1)                    # shows, 8 corner offsets, 4 doubts, how much shows
    def forward(self, x):
        b = self.b(self.a(x)); c = self.c(b); d = self.d(c)
        up = lambda t: F.interpolate(t, scale_factor=2, mode="nearest")
        c = self.mc(self.cc(c) + up(self.dc(d))); return self.out(self.mb(self.bb(b) + up(self.cb(c))))

def ready(I):                                              # the same in Rust: find.rs
    x = I.float(); m = x.mean((1, 2, 3), keepdim=True); s = x.std((1, 2, 3), keepdim=True, unbiased=False); return ((x - m) / (s + 8)).permute(0, 3, 1, 2)
def grid(h, w): y, x = torch.meshgrid(torch.arange(h), torch.arange(w), indexing="ij"); return torch.stack([x, y], -1).float() * STRIDE + STRIDE // 2
def loss(p, Q, V, O):
    p = p.permute(0, 2, 3, 1).float(); on = O >= 0; t = on.float()
    # A card of which almost nothing shows is neither asked for nor refused.
    b = torch.arange(len(O), device=O.device)[:, None, None].expand_as(O); k = O.clamp(min=0).long(); v = V[b, k]; care = ~(on & (v < .06))
    ce = F.binary_cross_entropy_with_logits(p[..., 0], t, reduction="none"); pt = torch.exp(-ce); shows = ((1 - pt) ** 1.5 * ce)[care].mean() * 6
    use = on & (v >= .06); q = Q[b, k][use]; g = grid(*O.shape[1:]).to(p.device).expand(len(O), -1, -1, -1)[use]
    want = (q - g[:, None]) / UNIT; got = p[..., 1:9][use].reshape(-1, 4, 2); size = ((q[:, 0] - q[:, 3]).norm(dim=1) + (q[:, 1] - q[:, 2]).norm(dim=1)) / 2 / UNIT
    e = (got - want).abs().sum(-1) / size[:, None].clamp(min=.3); s = p[..., 9:13][use].clamp(-6, 3)
    corner = (e * torch.exp(-s) + s).mean(); much = (torch.sigmoid(p[..., 13][use]) - v[use]).abs().mean()
    return shows + corner * .5 + e.mean() * 2 + much, (shows.item(), e.mean().item(), much.item())

def cards(p, least=.5):
    """One picture's grid read: [(corners, sure, how much shows)]."""
    p = p.transpose(1, 2, 0); h, w = p.shape[:2]; pr = 1 / (1 + np.exp(-p[..., 0])); at = np.argwhere(pr > least)
    if not len(at): return []
    c = p[at[:, 0], at[:, 1]]; pr = pr[at[:, 0], at[:, 1]]; q = (at[:, None, ::-1] * STRIDE + STRIDE // 2) + c[:, 1:9].reshape(-1, 4, 2) * UNIT
    s = np.exp(c[:, 9:13].clip(-6, 3)); order = np.argsort(s.mean(1) / pr); free = np.ones(len(at), bool); out = []
    size = (np.linalg.norm(q[:, 0] - q[:, 3], axis=1) + np.linalg.norm(q[:, 1] - q[:, 2], axis=1)) / 2
    for i in order:
        if not free[i]: continue
        near = free & (np.linalg.norm(q - q[i], axis=2).mean(1) < .13 * size[i]); free &= ~near
        if near.sum() < 2: continue
        k = (1 / s[near] ** 2)[..., None]; out.append(((q[near] * k).sum(0) / k.sum(0), pr[near].mean(), 1 / (1 + np.exp(-c[near, 13].mean())), int(near.sum())))
    return out

def check(net, path, n=1200):
    net.eval(); D = np.load(path); I, Q, V = D["I"][:n], D["Q"], D["V"]; H = {}; false = asked = empty = 0; E = []
    with torch.no_grad(): P = np.concatenate([net(ready(torch.from_numpy(I[k:k + 60]).to(DEV))).float().cpu().numpy() for k in range(0, len(I), 60)])
    for i in range(len(I)):
        got = cards(P[i]); used = set()
        for k in range(Q.shape[1]):
            if V[i, k] <= 0: continue
            size = np.linalg.norm(Q[i, k, 0] - Q[i, k, 3]); d = [np.linalg.norm(g[0] - Q[i, k], axis=1).mean() / size for g in got]; j = int(np.argmin(d)) if d else -1
            b = ">.9" if V[i, k] > .9 else ">.5" if V[i, k] > .5 else ">.25" if V[i, k] > .25 else ">.1" if V[i, k] > .1 else "less"; h = H.setdefault(b, [0, 0, 0]); h[0] += 1
            if j >= 0 and d[j] < .1: h[1] += 1; h[2] += d[j] < .03; used.add(j); E.append(d[j])
        false += len(got) - len(used); asked += len(got)
        if not (V[i] > 0).any(): empty += len(got) > 0
    n0 = sum(not (v > 0).any() for v in V[:len(I)]); net.train()
    return " ".join(f"{b}: {h[1]/h[0]:.3f}/{h[2]/h[0]:.3f} of {h[0]};" for b, h in sorted(H.items())) + f" false {false}/{asked}, on empty tables {empty}/{n0}, corners off {np.median(E or [9]):.4f}"

def together(files, k):                                    # one file at a time: they are big
    out = None
    for n, f in enumerate(files):
        d = np.load(f)[k]
        if out is None: out = np.empty((len(d) * len(files), *d.shape[1:]), d.dtype)
        out[n * len(d):(n + 1) * len(d)] = d
    return out

if __name__ == "__main__":
    what = sys.argv[1]; net = Finder()
    if what == "train":
        torch.set_num_threads(6); files = sorted(glob.glob(sys.argv[2] + "/t_*.npz")); minutes = float(sys.argv[4])
        if len(sys.argv) > 5: net.load_state_dict(torch.load(sys.argv[5], map_location="cpu"))
        net = net.to(DEV, memory_format=torch.channels_last); I, Q, V, O = (together(files, k) for k in "IQVO")
        print(len(I), "pictures", sum(p.numel() for p in net.parameters()), "weights", flush=True)
        opt = torch.optim.AdamW(net.parameters(), 2e-3, weight_decay=1e-2); r = np.random.default_rng(1); t0 = time.time(); step = 0; S = []; mark = t0; top = 2e-3 if len(sys.argv) <= 5 else float(os.environ.get("TOP", 8e-4))
        while (gone := (time.time() - t0) / 60 / minutes) < 1:
            lr = top * min(1, step / 300 + .02) * (.5 + .5 * np.cos(np.pi * gone)) + 1e-6
            for g in opt.param_groups: g["lr"] = lr
            at = np.sort(r.choice(len(I), BATCH, False)); x = torch.from_numpy(I[at]).to(DEV).float(); n = len(at)
            x = x * torch.from_numpy(np.exp(r.normal(0, .12, (n, 1, 1, 3)))).float().to(DEV) + torch.from_numpy(r.normal(0, 6, (n, 1, 1, 3))).float().to(DEV)   # other lamps
            x = 255 * (x.clamp(0, 255) / 255) ** torch.from_numpy(r.uniform(.7, 1.4, (n, 1, 1, 1))).float().to(DEV)
            q, o, v = (torch.from_numpy(t[at]).to(DEV) for t in (Q, O, V))
            if r.random() < .5:                             # the whole table turned round
                x = x.flip(1, 2); o = o.flip(1, 2); q = torch.tensor([I.shape[2] - 1., I.shape[1] - 1.], device=DEV) - q
            with torch.autocast(DEV, torch.bfloat16, enabled=DEV == "cuda"): p = net(ready(x).contiguous(memory_format=torch.channels_last))
            L, part = loss(p, q, v, o)
            opt.zero_grad(); L.backward(); nn.utils.clip_grad_norm_(net.parameters(), 5); opt.step(); step += 1; S.append(part)
            if step % 200 == 0: print(step, f"{time.time()-t0:.0f} s", np.mean(S, 0).round(4), flush=True); S = []
            if time.time() - mark > 420: mark = time.time(); torch.save(net.state_dict(), sys.argv[3]); print(check(net, sys.argv[2] + "/check.npz", 400), flush=True)
        torch.save(net.state_dict(), sys.argv[3]); print("end", check(net, sys.argv[2] + "/check.npz"), flush=True)
    else:
        net.load_state_dict(torch.load(sys.argv[2], map_location="cpu")); net.eval()
        if what == "check": print(check(net.to(DEV), sys.argv[3]))
        else: torch.onnx.export(net, (torch.zeros(1, 3, 320, 256),), sys.argv[3], input_names=["picture"], output_names=["grid"], dynamo=False, opset_version=17, dynamic_axes={"picture": {2: "h", 3: "w"}, "grid": {2: "gh", 3: "gw"}})
