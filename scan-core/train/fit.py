#!/usr/bin/env python3
"""The second look (src/find.rs, `Fitter`): each card the finder proposes is drawn flat with a margin around it, and a
small network says: is this one card, is it upside down, and how far off is each corner. Needs PyTorch.
fit.py train <folder of shards> <out.pt> <minutes> [start.pt] | fit.py export <net.pt> <out.onnx>"""
import glob, multiprocessing, os, sys, time
import numpy as np, torch, torch.nn as nn, torch.nn.functional as F
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from find import conv, together, DEV

W, H, MX, MY = 72, 96, .22, .18                             # the drawing, and its margin around the card
UNIT = torch.tensor([[0., 0], [1, 0], [1, 1], [0, 1]])
class Fitter(nn.Module):
    def __init__(self):
        super().__init__()
        self.f = nn.Sequential(conv(3, 16, 5, 2), conv(16, 32, 3, 2), conv(32, 32), conv(32, 64, 3, 2), conv(64, 64), conv(64, 96, 3, 2), conv(96, 96), conv(96, 32, 1))
        self.g = nn.Sequential(nn.Flatten(), nn.Linear(32 * 6 * 5, 128), nn.ReLU(), nn.Linear(128, 14))   # card, upside down, 8 offsets, 4 doubts
    def forward(self, x): return self.g(self.f(x))

def homography(q):
    p0, p1, p2, p3 = q.unbind(1); s = p0 - p1 + p2 - p3; a, b = p1 - p2, p3 - p2; det = a[:, 0] * b[:, 1] - b[:, 0] * a[:, 1]
    det = torch.where(det.abs() < 1e-3, torch.full_like(det, 1e-3), det); g = (s[:, 0] * b[:, 1] - b[:, 0] * s[:, 1]) / det; h = (a[:, 0] * s[:, 1] - s[:, 0] * a[:, 1]) / det
    c0, c1 = p1 - p0 + g[:, None] * p1, p3 - p0 + h[:, None] * p3; o = torch.ones_like(g)
    return torch.stack([torch.stack([c0[:, 0], c1[:, 0], p0[:, 0]], 1), torch.stack([c0[:, 1], c1[:, 1], p0[:, 1]], 1), torch.stack([g, h, o], 1)], 1)
def through(M, p): r = torch.cat([p, torch.ones_like(p[..., :1])], -1) @ M.transpose(1, 2); return r[..., :2] / r[..., 2:].clamp(min=1e-3)
gy, gx = torch.meshgrid((torch.arange(H) + .5) / H * (1 + 2 * MY) - MY, (torch.arange(W) + .5) / W * (1 + 2 * MX) - MX, indexing="ij"); GRID = torch.stack([gx, gy], -1).reshape(1, -1, 2)
def flat(I, at, q):
    """Each quad drawn flat from its picture; blue first, even light. I: n x 3 x h x w."""
    p = through(homography(q), GRID.to(q.device).expand(len(q), -1, -1)); h, w = I.shape[2:]; g = torch.stack([p[..., 0] / w, p[..., 1] / h], -1) * 2 - 1
    x = F.grid_sample(I[at], g.reshape(len(q), H, W, 2), align_corners=False, padding_mode="border"); m = x.mean((1, 2, 3), keepdim=True); return (x - m) / (x.std((1, 2, 3), keepdim=True, unbiased=False) + 8)

def proposals(r, Q, V):
    """For one picture's cards: quads a little or a lot off, and what is right about each: (quad, true or None, turned)."""
    out = []; has = [k for k in range(len(V)) if V[k] >= .08]
    for k in has:
        for _ in range(2):
            q = Q[k]; h = np.linalg.norm(q[0] - q[3]); s = r.choice([.015, .05, .1], p=[.3, .4, .3]) * h; c = q.mean(0); a = r.normal(0, s / h * .8); R = np.array([[np.cos(a), -np.sin(a)], [np.sin(a), np.cos(a)]])
            p = (q - c) @ R.T * (1 + r.normal(0, s / h)) + c + r.normal(0, s * .6, 2) + r.normal(0, s * .45, (4, 2)); turn = r.random() < .15; out.append((p[[2, 3, 0, 1]] if turn else p, q[[2, 3, 0, 1]] if turn else q, turn))
    for _ in range(2 if has else 4):                        # where no card is: far from each, or between two
        if has and r.random() < .7:
            q = Q[has[r.integers(len(has))]]; h = np.linalg.norm(q[0] - q[3]); t = r.uniform(0, 6.3); p = q + np.array([np.cos(t), np.sin(t)]) * h * r.uniform(.3, .8) if r.random() < .6 else (q - q.mean(0)) * r.choice([r.uniform(.4, .68), r.uniform(1.45, 1.9)]) + q.mean(0)
        else: h = r.uniform(60, 280); a = r.uniform(0, 6.3); b = np.array([[-.36, -.5], [.36, -.5], [.36, .5], [-.36, .5]]) * h; p = b @ np.array([[np.cos(a), -np.sin(a)], [np.sin(a), np.cos(a)]]).T + r.uniform(20, 240, 2)
        if any(np.linalg.norm(p - o, axis=1).mean() < .25 * np.linalg.norm(o[0] - o[3]) for k in range(len(V)) if V[k] > 0 for o in (Q[k], Q[k][[2, 3, 0, 1]])): continue
        out.append((p, None, False))
    return out

def draw(r, Q, V, n):
    """Which pictures, the light on each, and their proposals: the part the processor does."""
    at = r.integers(len(Q), size=n); L = [(i, *p) for i, k in enumerate(at) for p in proposals(r, Q[k], V[k])]
    return at, np.exp(r.normal(0, .12, (n, 1, 1, 3))).astype(np.float32), np.array([p[0] for p in L]), np.stack([p[1] for p in L]).astype(np.float32), np.array([p[2] is not None for p in L]), np.stack([p[2] if p[2] is not None else p[1] for p in L]).astype(np.float32), np.array([p[3] for p in L], np.float32)
def batch(I, drawn):
    at, light, i, q, yes, t, turn = (torch.from_numpy(a) for a in drawn); X = torch.from_numpy(I[at.numpy()]).to(DEV).float() * light.to(DEV); X = X.permute(0, 3, 1, 2); i, q, yes, t, turn = (a.to(DEV) for a in (i, q, yes, t, turn))
    # The true corners, as seen from the proposal.
    d = through(torch.linalg.inv(homography(q)), t) - UNIT.to(DEV); good = yes & (d.abs().amax((1, 2)) < .6); keep = good | ~yes
    return flat(X, i, q)[keep], yes[keep].float(), d[keep], turn[keep]
def loss(o, yes, d, turn):
    k = yes > 0; s = o[:, 10:14].clamp(-6, 2)[k]; e = (o[:, 2:10].reshape(-1, 4, 2)[k] * .1 - d[k]).abs().sum(-1); c = F.binary_cross_entropy_with_logits
    a, b = c(o[:, 0], yes), c(o[:, 1][k], turn[k]); return a + b + (e * 10).mean() + .3 * (e * 10 * torch.exp(-s) + s).mean(), (a.item(), b.item(), e.mean().item(), e.median().item())

def ahead(seed): return draw(np.random.default_rng(seed), *BOTH, SIZE)       # in a process of its own
SIZE = 96 if DEV == "cuda" else 16

if __name__ == "__main__":
    net = Fitter()
    if sys.argv[1] == "train":
        torch.set_num_threads(int(os.environ.get("N", 4))); files = sorted(glob.glob(sys.argv[2] + "/t_*.npz"))[:int(os.environ.get("SHARDS", 5 if DEV == "cpu" else 99))]; I, Q, V = (together(files, k) for k in "IQV")
        BOTH = (Q, V); pool = multiprocessing.get_context("fork").Pool(6 if DEV == "cuda" else 1); D = np.load(sys.argv[2] + "/check.npz"); T = [batch(D["I"], draw(np.random.default_rng(k), D["Q"], D["V"], 40)) for k in range(6)]
        if len(sys.argv) > 5: net.load_state_dict(torch.load(sys.argv[5], map_location="cpu"))
        net = net.to(DEV)
        opt = torch.optim.AdamW(net.parameters(), 2e-3, weight_decay=1e-2); r = np.random.default_rng(1); minutes = float(sys.argv[4]); t0 = time.time(); step = 0; S = []; drawn = [pool.apply_async(ahead, (k,)) for k in range(24)]
        while (g := (time.time() - t0) / 60 / minutes) < 1:
            for o in opt.param_groups: o["lr"] = 2.5e-3 * min(1, step / 200 + .02) * (.5 + .5 * np.cos(np.pi * g)) + 1e-6
            drawn.append(pool.apply_async(ahead, (step + 24,))); x, *y = batch(I, drawn.pop(0).get()); L, part = loss(net(x), *y); opt.zero_grad(); L.backward(); nn.utils.clip_grad_norm_(net.parameters(), 5); opt.step(); S.append(part); step += 1
            if step % 500 == 0:
                net.eval()
                with torch.no_grad(): P = [(net(x), y) for x, *y in T]
                net.train(); C = np.mean([loss(o, *y)[1] for o, y in P], 0); o, yes = torch.cat([o[:, 0] for o, _ in P]), torch.cat([y[0] for _, y in P])
                print(step, f"{time.time()-t0:.0f} s, card, turned, corner off (mean, median):", np.mean(S, 0).round(4), "new:", C.round(4), f"cards kept {(o[yes > 0] > 0).float().mean():.3f}, others refused {(o[yes < 1] < 0).float().mean():.3f}", flush=True); S = []; torch.save(net.state_dict(), sys.argv[3])
        torch.save(net.state_dict(), sys.argv[3])
    else:
        net.load_state_dict(torch.load(sys.argv[2], map_location="cpu")); net.eval(); torch.onnx.export(net, (torch.zeros(1, 3, H, W),), sys.argv[3], input_names=["card"], output_names=["says"], dynamo=False, opset_version=17, dynamic_axes={"card": {0: "n"}, "says": {0: "n"}})
