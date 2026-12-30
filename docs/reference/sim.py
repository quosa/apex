import numpy as np
from numba import njit, prange
import math

# metres, seconds, radians
DT = 1/60; REPEAT = 4
ACC, BRK, DRAG = 8.0, 14.0, 0.0032      # vmax = sqrt(8/0.0032) = 50 m/s
GRIP = 14.0; WB = 2.6; MAXSTEER = 0.5; STEER_RATE = 3.0
HALF_W = 6.0; CAR_L, CAR_W = 4.5, 2.0
NRAY = 13; RAY_MAX = 120.0
RAYS = np.deg2rad(np.array([-100, -70, -45, -30, -18, -8, 0, 8, 18, 30, 45, 70, 100.]))
NP_ = 256                                # centreline points per track


def make_track(rng):
    """random closed track: polar control points -> Catmull-Rom -> resample; reject bad ones"""
    while True:
        n = rng.integers(9, 15)
        a = np.sort((np.arange(n) + rng.uniform(-.3, .3, n)) * 2*np.pi/n)
        r = rng.uniform(60, 190, n)
        P = np.c_[r*np.cos(a), r*np.sin(a)]
        pts = []
        for i in range(n):
            p0, p1, p2, p3 = P[i-1], P[i], P[(i+1) % n], P[(i+2) % n]
            t = np.linspace(0, 1, 60, endpoint=False)[:, None]
            pts.append(.5*((2*p1)+(-p0+p2)*t+(2*p0-5*p1+4*p2-p3)*t**2+(-p0+3*p1-3*p2+p3)*t**3))
        c = np.concatenate(pts)
        d = np.r_[0, np.cumsum(np.hypot(*(np.roll(c, -1, 0)-c).T))]
        cc = np.r_[c, c[:1]]
        s = np.linspace(0, d[-1], NP_, endpoint=False)
        c = np.c_[np.interp(s, d, cc[:, 0]), np.interp(s, d, cc[:, 1])]
        ds = d[-1]/NP_
        T = np.roll(c, -1, 0)-np.roll(c, 1, 0); T /= np.linalg.norm(T, axis=1)[:, None]
        h = np.unwrap(np.arctan2(T[:, 1], T[:, 0]))
        k = np.abs(np.diff(np.r_[h, h[0]+2*np.pi]))/ds
        if k.max() > 1/10.: continue                  # min radius 10 m
        D = np.linalg.norm(c[:, None]-c[None], axis=2)
        idx = np.abs(np.arange(NP_)[:, None]-np.arange(NP_)[None]); idx = np.minimum(idx, NP_-idx)
        if D[idx*ds > 45].min() < 2*HALF_W+4: continue  # no overlap
        if rng.random() < .5:                            # both directions
            c = c[::-1].copy(); T = -T[::-1].copy()
        N = np.c_[-T[:, 1], T[:, 0]]
        return c, T, N, d[-1]


def pack(tracks):
    C = np.stack([t[0] for t in tracks]); T = np.stack([t[1] for t in tracks]); N = np.stack([t[2] for t in tracks])
    return C, T, N, C+HALF_W*N, C-HALF_W*N, np.array([t[3] for t in tracks])


@njit(fastmath=False)
def project(C, T, N, x, y, i0, win):
    """windowed nearest centreline point; returns idx, along, lateral"""
    n = C.shape[0]; b = 1e18; bi = i0
    for j in range(-win, win+1):
        i = (i0+j) % n
        d = (C[i, 0]-x)**2+(C[i, 1]-y)**2
        if d < b: b = d; bi = i
    dx = x-C[bi, 0]; dy = y-C[bi, 1]
    return bi, dx*T[bi, 0]+dy*T[bi, 1], dx*N[bi, 0]+dy*N[bi, 1]


@njit
def cast(L, R, x, y, ca, sa):
    best = RAY_MAX; n = L.shape[0]
    for B in (L, R):
        for i in range(n):
            j = i+1 if i+1 < n else 0
            ax = B[i, 0]-x; ay = B[i, 1]-y; ex = B[j, 0]-B[i, 0]; ey = B[j, 1]-B[i, 1]
            den = ca*ey-sa*ex
            if abs(den) < 1e-12: continue
            t = (ax*ey-ay*ex)/den; u = (ax*sa-ay*ca)/den
            if t >= 0 and t < best and u >= 0 and u <= 1: best = t
    return best


@njit(parallel=True)
def observe(S, tid, L, R, O):
    for e in prange(S.shape[0]):
        x, y, h, v, st = S[e, 0], S[e, 1], S[e, 2], S[e, 3], S[e, 4]
        for r in range(NRAY):
            O[e, r] = cast(L[tid[e]], R[tid[e]], x, y, math.cos(h+RAYS[r]), math.sin(h+RAYS[r]))/RAY_MAX
        O[e, NRAY] = v/50.; O[e, NRAY+1] = st/MAXSTEER
        O[e, NRAY+2] = min(1., v*v*abs(math.tan(st))/WB/GRIP)


@njit(parallel=True)
def step(S, tid, pi, A, C, T, N, LEN, prog, crash):
    """S: x,y,h,v,steer. A: steer[-1,1], pedal[-1,1]. prog: metres advanced along centreline"""
    for e in prange(S.shape[0]):
        k = tid[e]; ds = LEN[k]/NP_
        i0, al0, _ = project(C[k], T[k], N[k], S[e, 0], S[e, 1], pi[e], 6)
        a0 = min(1., max(-1., A[e, 0])); a1 = min(1., max(-1., A[e, 1])); crash[e] = False
        for _ in range(REPEAT):
            tgt = a0*MAXSTEER; m = STEER_RATE*DT
            S[e, 4] += min(m, max(-m, tgt-S[e, 4]))
            v = S[e, 3]
            acc = (ACC*a1 if a1 > 0 else BRK*a1)-DRAG*v*v
            v = max(0., v+acc*DT)
            w = v*math.tan(S[e, 4])/WB
            wm = GRIP/max(v, .1)                       # grip-limited yaw -> understeer
            w = min(wm, max(-wm, w))
            S[e, 2] += w*DT; S[e, 3] = v
            S[e, 0] += v*math.cos(S[e, 2])*DT; S[e, 1] += v*math.sin(S[e, 2])*DT
            ch, sh = math.cos(S[e, 2]), math.sin(S[e, 2])
            for sx, sy in ((.5, .5), (.5, -.5), (-.5, .5), (-.5, -.5)):
                cx = S[e, 0]+sx*CAR_L*ch-sy*CAR_W*sh; cy = S[e, 1]+sx*CAR_L*sh+sy*CAR_W*ch
                _, _, lat = project(C[k], T[k], N[k], cx, cy, i0, 6)
                if abs(lat) > HALF_W: crash[e] = True
            if crash[e]: break
        i1, al1, _ = project(C[k], T[k], N[k], S[e, 0], S[e, 1], i0, 6)
        di = i1-i0
        if di > NP_//2: di -= NP_
        if di < -NP_//2: di += NP_
        prog[e] = di*ds+al1-al0; pi[e] = i1


class Env:
    def __init__(s, n, tracks, seed=0, horizon=900, random_start=True):
        s.C, s.T, s.N, s.L, s.R, s.LEN = pack(tracks); s.nt = len(tracks)
        s.n = n; s.rng = np.random.default_rng(seed); s.h = horizon; s.rs = random_start
        s.S = np.zeros((n, 5)); s.tid = np.zeros(n, np.int64); s.pi = np.zeros(n, np.int64)
        s.t = np.zeros(n, np.int64); s.dist = np.zeros(n)
        s.O = np.zeros((n, NRAY+3)); s.prog = np.zeros(n); s.crash = np.zeros(n, np.bool_)
        s.reset(np.ones(n, bool))

    def reset(s, m):
        k = m.sum()
        if not k: return
        s.tid[m] = s.rng.integers(0, s.nt, k)
        s.pi[m] = s.rng.integers(0, NP_, k) if s.rs else 0
        p, T = s.C[s.tid[m], s.pi[m]], s.T[s.tid[m], s.pi[m]]
        s.S[m, :2] = p; s.S[m, 2] = np.arctan2(T[:, 1], T[:, 0])
        s.S[m, 3] = s.rng.uniform(0, 15, k) if s.rs else 0; s.S[m, 4] = 0; s.t[m] = 0; s.dist[m] = 0

    def obs(s):
        observe(s.S, s.tid, s.L, s.R, s.O); return s.O.astype(np.float32)

    def step(s, A):
        step(s.S, s.tid, s.pi, A.astype(np.float64), s.C, s.T, s.N, s.LEN, s.prog, s.crash)
        s.t += 1; s.dist += s.prog
        return s.prog.copy(), s.crash.copy(), s.t >= s.h


def heuristic(o):
    """drive toward the longest-ray direction, brake for the distance ahead"""
    d = o[:, :NRAY]*RAY_MAX; v = o[:, NRAY]*50
    w = d[:, 1:-1]**2; ang = (w*RAYS[1:-1]).sum(1)/w.sum(1)
    ahead = d[:, 5:8].min(1)
    vt = np.sqrt(2*9*np.maximum(ahead-6, 0)+64)
    return np.c_[np.clip(ang*2.5, -1, 1), np.clip((vt-v)*.5, -1, 1)]


def evaluate(policy, tracks, secs=120):
    """one car per track, standing start; lap time or how far it got"""
    env = Env(len(tracks), tracks, random_start=False); n = env.n
    env.tid[:] = np.arange(n); env.S[:, :2] = env.C[:, 0]; env.S[:, 2] = np.arctan2(env.T[:, 0, 1], env.T[:, 0, 0])
    alive = np.ones(n, bool); lap = np.full(n, np.nan); far = np.zeros(n)
    for t in range(int(secs*15)):
        p, c, _ = env.step(policy(env.obs()))
        far = np.where(alive, env.dist/env.LEN, far)
        done = alive & (env.dist >= env.LEN); lap[done] = (t+1)/15; alive &= ~done & ~c
        if not alive.any(): break
    return lap, np.minimum(far, 1), env.LEN
