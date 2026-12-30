"""Prototype PPO trainer for the Apex plan. Needs numpy, numba, torch.

  python ppo.py many 0    300 random tracks, 9M decisions, about 7 min on 2 CPU cores
  python ppo.py one 0     a single training track
  (also: speed, alive = deliberately different rewards)
The 3M-decision rows in the plan used steps=3_000_000.
"""
import sys, time, json, numpy as np, torch, torch.nn as nn
from sim import *
torch.set_num_threads(2)


def net(i, o, g):
    l = [nn.Linear(i, 64), nn.Tanh(), nn.Linear(64, 64), nn.Tanh(), nn.Linear(64, o)]
    for m, s in ((l[0], 2**.5), (l[2], 2**.5), (l[4], g)): nn.init.orthogonal_(m.weight, s); nn.init.zeros_(m.bias)
    return nn.Sequential(*l)


def train(tracks, held, reward='progress', steps=9_000_000, seed=0, n=256, T=128, log=None, crash_pen=5.):
    torch.manual_seed(seed); env = Env(n, tracks, seed)
    pi, vf = net(NRAY+3, 2, .01), net(NRAY+3, 1, 1.); ls = nn.Parameter(torch.full((2,), -.5))
    P = [*pi.parameters(), *vf.parameters(), ls]; opt = torch.optim.Adam(P, 3e-4, eps=1e-5)
    gam, lam = .99, .95; its = steps//(n*T); hist = []; o = torch.from_numpy(env.obs()); t0 = time.time()
    act = lambda ob: pi(torch.from_numpy(ob)).detach().numpy()
    for it in range(its):
        for g in opt.param_groups: g['lr'] = 3e-4*(1-it/its)
        O, A, LP, R, D, V = [], [], [], [], [], []
        for _ in range(T):
            with torch.no_grad():
                d = torch.distributions.Normal(pi(o), ls.exp()); a = d.sample(); lp = d.log_prob(a).sum(-1); v = vf(o)[:, 0]
            pr, cr, to = env.step(a.numpy())
            if reward == 'progress': r = pr/3.3
            elif reward == 'speed': r = env.S[:, 3]*REPEAT*DT/3.3          # naive: speed, not direction
            elif reward == 'alive': r = np.full(n, .1)
            r = r-crash_pen*cr
            no = torch.from_numpy(env.obs())
            tr = to & ~cr
            if tr.any():
                with torch.no_grad(): r = r+gam*tr*vf(no)[:, 0].numpy()     # bootstrap time-outs
            dn = cr | to
            O.append(o); A.append(a); LP.append(lp); V.append(v)
            R.append(torch.tensor(r, dtype=torch.float32)); D.append(torch.tensor(dn, dtype=torch.float32))
            if dn.any(): env.reset(dn); no = torch.from_numpy(env.obs())
            o = no
        with torch.no_grad(): nv = vf(o)[:, 0]
        adv = [None]*T; g = 0
        for t in reversed(range(T)):
            g = R[t]+gam*nv*(1-D[t])-V[t]+gam*lam*(1-D[t])*g; adv[t] = g; nv = V[t]
        O, A, LP, V, adv = map(lambda z: torch.cat(z), (O, A, LP, V, adv)); ret = adv+V
        for _ in range(6):
            for ix in torch.randperm(n*T).split(4096):
                d = torch.distributions.Normal(pi(O[ix]), ls.exp()); lp = d.log_prob(A[ix]).sum(-1); q = (lp-LP[ix]).exp()
                ad = adv[ix]; ad = (ad-ad.mean())/(ad.std()+1e-8)
                loss = -torch.min(q*ad, q.clamp(.8, 1.2)*ad).mean()+.5*((vf(O[ix])[:, 0]-ret[ix])**2).mean()-.003*d.entropy().sum(-1).mean()
                opt.zero_grad(); loss.backward(); nn.utils.clip_grad_norm_(P, .5); opt.step()
        if it % 8 == 7 or it == its-1:
            lt, ft, _ = evaluate(act, tracks[:50]); lh, fh, L = evaluate(act, held)
            ok = ~np.isnan(lh)
            row = dict(steps=(it+1)*n*T, wall=round(time.time()-t0, 1), train_fin=float((~np.isnan(lt)).mean()), held_fin=float(ok.mean()),
                       held_far=float(fh.mean()), held_speed=float((L[ok]/lh[ok]).mean()) if ok.any() else None)
            hist.append(row); print(log, row, flush=True)
    return pi, act, hist


if __name__ == '__main__':
    name = sys.argv[1]; rng = np.random.default_rng(1); pool = [make_track(rng) for _ in range(300)]
    held = [make_track(np.random.default_rng(10_000+i)) for i in range(100)]
    cfg = dict(one=dict(tracks=pool[:1]), many=dict(tracks=pool), speed=dict(tracks=pool, reward='speed'),
               alive=dict(tracks=pool, reward='alive'))[name]
    seed = int(sys.argv[2]) if len(sys.argv) > 2 else 0
    pi, act, h = train(held=held, log=name, seed=seed, **cfg)
    lap, far, L = evaluate(act, held)
    json.dump(dict(hist=h, lap=np.nan_to_num(lap, nan=-1).tolist()), open(f'{name}{seed}.json', 'w')); torch.save(pi.state_dict(), f'{name}{seed}.pt')
