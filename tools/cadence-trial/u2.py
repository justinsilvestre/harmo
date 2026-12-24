import sys; sys.path.insert(0,'runs'); from feat2 import *
import os
P=load(); F=load('runs/fresh.jsonl','runs/freshmain.jsonl')
def ce(name,F):
    C=B+'cadence-lit/'+name+'/'; V={}
    for f in sorted(os.listdir(C)):
        if f[0] in 'ab' and f.endswith('.json'):
            for x in json.load(open(C+f)): V.setdefault(x['name'],[]).append(x)
    return [dict(d=name,x=x,p=x['piece'],at=x['at'],kind=x['kind'],key=x['key'],v=[v['verdict'] for v in V[x['name']]],why=[v['reason'] for v in V[x['name']]]) for x in json.load(open(C+'key/key.json'))]
J=judged(P)+ce('ce1',F); A={**P,**F}
if __name__=='__main__':
    R=[r for r in P.values() if 'sonatas' in r['piece'] and r['labelled']]
    for r in A.values(): r['final']=final(r); 
    def info(r,a,ky):
        S=r['slices']; ton=nk(ky); b,_=bass_before(S,a,ton); f=hcf(S,a,ky); f['prev']=b[-1][2]-ton if b else None; f['mode']=hmode(S,a,ky); f['mb']=mbreak(S,a,f['len']); after(r,r['new'][a,'HC',ky],f); f['struck']=bool(S[a][6]) and S[a][6][0][1]==ton+1 and bool(S[a][6][0][2]); return f
    js=[j for j in J if j['kind']=='HC' and (j['at'],'HC',j['key']) in A[j['p']]['final']]
    for j in js: j['f']=info(A[j['p']],j['at'],j['key'])
    off=[(r,x[0],info(r,x[0],x[2])) for r in R for x in r['final'] if x[1]=='HC']
    def ev(n,g):
        ok=[j for j in js if g(j['f'])]; X=[(r,a) for r,a,f in off if g(f)]
        met=sum(any(r2 is r and abs(r['slices'][a][0]-t)<=1.0001 for r2,a in X) for r in R for t,k,_ in r['labels'] if k=='HC')
        t=sum(len(j['v']) for j in ok); w=sum(v=='wrong' for j in ok for v in j['v']); print(f"{n:40} judged {len(ok):4} wrong {100*w/max(t,1):3.0f}% ({w}/{t}) | offered {len({(r['piece'],a) for r,a in X}):5} labels met {met}")
    vv=lambda f:f['fifthbass'] and f['raised4']; mv=lambda f:f['prev']!=1 and f['struck']; brk=lambda f:bool(f['mb'] or f['brk_in'])
    for n,g in {'now':lambda f:True,'V/V root':vv,'not V/V root':lambda f:not vv(f),'mode wrong':lambda f:not f['mode'],'bass already':lambda f:f['prev']==1,'bass held':lambda f:not f['struck'],'a: no V/V':lambda f:not vv(f),'a+mode':lambda f:not vv(f) and f['mode'],'a+moves':lambda f:not vv(f) and mv(f),'a+mode+moves':lambda f:not vv(f) and mv(f) and f['mode'],
      '.. break':lambda f:not vv(f) and mv(f) and f['mode'] and brk(f),'.. no break':lambda f:not vv(f) and mv(f) and f['mode'] and not brk(f),'seventh at arrival':lambda f:f['seventh'] is not None and f['seventh']<.5,'a+moves+mode+no7':lambda f:not vv(f) and mv(f) and f['mode'] and not(f['seventh'] is not None and f['seventh']<1)}.items(): ev(n,g)
    # endings
    js=[j for j in J if j['kind']=='END']
    def src(r,a,k): return any(x[0]==a and x[1]==k for x in r['final'])
    def brkc(r,a):
        S=r['slices']; ln=4.0; return mbreak(S,a,ln) is not None or group_after(S,a,ln)
    for k in ('PAC','IAC','HC'):
        X=[j for j in js if src(A[j['p']],j['at'],k)]; stat('END at '+k,X); stat('   with a break after',[j for j in X if brkc(A[j['p']],j['at'])]); stat('   without',[j for j in X if not brkc(A[j['p']],j['at'])])
