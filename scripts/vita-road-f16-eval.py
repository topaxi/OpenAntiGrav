#!/usr/bin/env python3
"""Evaluate 2048's six-light road vertex program's light term in f32 and with its f16 arithmetic.

    python3 scripts/vita-road-f16-eval.py <road.bin> [--jitter N]

`road.bin` is `cargo run -p oag-rcs --example psp2_road_dump` output (world-space triangles,
`x y z nx ny nz` per vertex). The lights are the Empire Climb grid's live read
(`docs/ghidra/functions/vita-2048-eu-v104/engine-light.md`). Reports R = sum(f16 law) / sum(f32 law),
area-weighted over triangle corners, per light and combined, for:
  A  only the world and light positions packed to f16 (the claim), everything else f32
  B  every operation rounded to f16 (an upper bound on what the f16 ALU can do)
  N  B with the normal left un-normalised (as the program does) against ours normalised
"""
import sys
import numpy as np

f16 = lambda a: np.asarray(a, dtype=np.float16)
f32 = lambda a: np.asarray(a, dtype=np.float32)

LIGHTS = np.array([
    (274.9, 5.87, 1355.6), (294.8, 6.22, 1335.8), (275.7, 6.50, 1316.0), (294.9, 6.78, 1295.9),
    (275.1, 7.44, 1276.1), (295.8, 7.87, 1256.3), (274.9, 8.06, 1235.1), (296.4, 8.59, 1215.2)],
    dtype=np.float32)
RANGE = np.array([30.23, 30.71, 30.13, 30.04, 29.33, 29.35, 29.77, 30.96], dtype=np.float32)
COL = np.array([3.0, 0.5, 0.1], dtype=np.float32)


def load(path):
    raw = np.fromfile(path, dtype="<f4").reshape(-1, 3, 6)
    p = raw[:, :, :3]
    area = 0.5 * np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1)
    w = np.repeat((area / 3.0)[:, None], 3, axis=1).reshape(-1)
    return raw.reshape(-1, 6)[:, :3], raw.reshape(-1, 6)[:, 3:], w


def term32(pos, nrm, wt, light, rng):
    n = nrm / np.maximum(np.linalg.norm(nrm, axis=1, keepdims=True), 1e-9)
    l = light - pos
    d = np.linalg.norm(l, axis=1)
    ndl = np.maximum(0.0, np.einsum("ij,ij->i", n, l / np.maximum(d, 1e-9)[:, None]))
    return wt * ndl * np.maximum(0.0, 1.0 - d / rng)


def term_a(pos, nrm, wt, light, rng):
    n = nrm / np.maximum(np.linalg.norm(nrm, axis=1, keepdims=True), 1e-9)
    l = f32(f16(light)) - f32(f16(pos))
    d = np.linalg.norm(l, axis=1)
    ndl = np.maximum(0.0, np.einsum("ij,ij->i", n, l / np.maximum(d, 1e-9)[:, None]))
    return wt * ndl * np.maximum(0.0, 1.0 - d * f32(f16(1.0 / rng)))


def term_b(pos, nrm, wt, light, rng, normalise):
    h = lambda a: f16(a)
    n = nrm / np.maximum(np.linalg.norm(nrm, axis=1, keepdims=True), 1e-9) if normalise else nrm
    n = h(n)
    world = h(pos)
    lp = h(light)
    w = h(1.0 / rng)
    l = h(lp - world)
    d2 = h(h(h(l[:, 0] * l[:, 0]) + h(l[:, 1] * l[:, 1])) + h(l[:, 2] * l[:, 2]))
    rsq = h(1.0 / np.sqrt(np.maximum(d2.astype(np.float32), 1e-6)))
    d = h(1.0 / rsq.astype(np.float32))
    lh = h(l * rsq[:, None])
    ndl = h(h(h(n[:, 0] * lh[:, 0]) + h(n[:, 1] * lh[:, 1])) + h(n[:, 2] * lh[:, 2]))
    ndl = np.maximum(f16(0.0), ndl)
    fall = np.maximum(f16(0.0), h(f16(1.0) - h(d * w)))
    return wt * h(ndl * fall).astype(np.float32)


def main():
    path = sys.argv[1]
    jit = int(sys.argv[sys.argv.index("--jitter") + 1]) if "--jitter" in sys.argv else 32
    pos, nrm, wt = load(path)
    print(f"{len(pos)} corners, |N| mean {np.linalg.norm(nrm, axis=1).mean():.4f}")
    for k, (lp, r) in enumerate(zip(LIGHTS, RANGE)):
        print(f"light {k}: vertices within range {int((np.linalg.norm(pos - lp, axis=1) < r).sum())}")
    rs = np.random.default_rng(int(sys.argv[sys.argv.index("--seed") + 1]) if "--seed" in sys.argv else 1)
    rows = []
    for k in list(range(8)) + ["all"]:
        ids = range(8) if k == "all" else [k]
        out = {"A": [], "B": [], "N": []}
        for t in range(jit + 1):
            s32 = sa = sb = sn = 0.0
            for i in ids:
                lp = LIGHTS[i] + (0 if t == 0 else rs.uniform(-0.5, 0.5, 3).astype(np.float32))
                s32 += term32(pos, nrm, wt, lp, RANGE[i]).sum()
                sa += term_a(pos, nrm, wt, lp, RANGE[i]).sum()
                sb += term_b(pos, nrm, wt, lp, RANGE[i], True).sum()
                sn += term_b(pos, nrm, wt, lp, RANGE[i], False).sum()
            out["A"].append(sa / s32)
            out["B"].append(sb / s32)
            out["N"].append(sn / s32)
        rows.append((k, out))
        f = lambda v: f"{v[0]:.4f} (jitter mean {np.mean(v[1:]):.4f} sd {np.std(v[1:]):.4f} min {np.min(v[1:]):.4f} max {np.max(v[1:]):.4f})"
        print(f"light {k}: A {f(out['A'])}  B {f(out['B'])}  N {f(out['N'])}")


main()
