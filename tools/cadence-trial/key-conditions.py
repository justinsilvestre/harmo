exec(open('runs/pool3.py').read()); import pickle
O='/tmp/claude-1000/s/618160983288/scratchpad/every-history/'
FE=pickle.load(open('runs/fixed2.pkl','rb'))
EV={r['piece']:r['events'] for r in map(json.loads,open(O+'kc60b.jsonl'))}; ST={r['piece']:r for r in map(json.loads,open(O+'k60.jsonl'))}
V=collections.defaultdict(list)
import os
for f in sorted(os.listdir(O+'jC')):
    if f.endswith('.json'):
        for x in json.load(open(O+'jC/'+f)): V[x['name']].append(x['verdict'])
K=json.load(open(O+'jC/key/key.json'))
def triad(k): t=nk(k); return {t,t+1,(t-3 if k[0].islower() else t+4)}
def feats(p,a,b,x,y):
    S=A[p]['slices']; T,U=S[a][0],S[b][0]; f={}
    C=sorted((S[i][0],k) for i,kd,k in FE[p][0] if kd in('PAC','IAC'))
    after=[(t,k) for t,k in C if t>=T-1e-6]; f['cadnext']=bool(after) and after[0][1]==y; f['cad8']=any(k==y and T<=t<=U+8 for t,k in C); f['cad16']=any(k==y and T<=t<=U+16 for t,k in C)
    before=[k for t,k in C if t<T]; f['lastcadK']=(before[-1]==x) if before else None
    def tonicpos(k,lo,hi): return [s[0] for s in S if lo<=s[0]<hi and triad(k)<={n[1] for n in s[6]}]
    kx=tonicpos(x,T-8,T); ky=tonicpos(y,T-8,T); f['Ktonic']=bool(kx); f['Ktonic4']=any(t>=T-4 for t in kx); f['XnotBefore']=not ky; f['KlaterthanX']=bool(kx) and (not ky or kx[-1]>ky[-1])
    f['Xtonic']=bool(tonicpos(y,T,U+8)); f['Kback']=any(t>U for t in tonicpos(x,T+.01,U+8))
    ax,ay=scale(x),scale(y); new=ay-ax; f['sign']=any(n[1] in new for s in S if T<=s[0]<=U+8 for n in s[6]); old=ax-ay
    f['noK']=not any(n[1] in old for s in S if U<s[0]<=U+8 for n in s[6])
    return f
R=[]
for x in K: u,v=x['key'].split('>'); R.append((x,feats(x['piece'],x['at'],x['to'],u,v)))
ALL={p:[(tuple(e),feats(p,*e)) for e in EV[p]] for p in EV if p in A}; STO={p:[((t,t,x,y),feats(p,t,t,x,y)) for t,x,y in ST[p]['stored']] for p in ALL}
ex=lambda r:[(e[i][0],e[i-1][1],e[i][1]) for e in r['expert'][:1] for i in range(1,len(e)) if e[i][1]!=e[i-1][1]]
def ev(n,g):
    o=''
    for s in('kept','added'):
        q=[v for x,f in R if x['side']==s and g(f) for v in V[x['name']]]; o+=f"{s} {q.count('wrong')}/{len(q)} pl {q.count('plausible')} | "
    for nm,D in(('events',ALL),('stored',STO)):
        m=t0=k=0
        for p,L in D.items():
            T=ST[p]['times']; Q=[e for e,f in L if g(f)]; k+=len(Q)
            for t,x,y in ex(ST[p]): t0+=1; m+=any((q[2],q[3])==(x,y) and T[q[0]]-1<=t<=T[q[1]]+1 for q in Q)
        o+=f"{nm} {k} met {m}/{t0} | "
    print(f'{n:34}',o)
G={'all':lambda f:1,'cad8':lambda f:f['cad8'],'cad16':lambda f:f['cad16'],'cadnext':lambda f:f['cadnext'],'lastcadK':lambda f:f['lastcadK'] is not False,'Ktonic':lambda f:f['Ktonic'],'KlaterthanX':lambda f:f['KlaterthanX'],'Xtonic':lambda f:f['Xtonic'],'sign':lambda f:f['sign'],'Xtonic+K>X':lambda f:f['Xtonic'] and f['KlaterthanX'],'+sign':lambda f:f['Xtonic'] and f['KlaterthanX'] and f['sign'],'cad8+K>X':lambda f:f['cad8'] and f['KlaterthanX'],'cadnext+K>X':lambda f:f['cadnext'] and f['KlaterthanX'],'cad16+K>X+sign':lambda f:f['cad16'] and f['KlaterthanX'] and f['sign'],'Xtonic+K>X+sign+noKback':lambda f:f['Xtonic'] and f['KlaterthanX'] and f['sign'] and not f['Kback'],'cadnext+lastcadK':lambda f:f['cadnext'] and f['lastcadK'] is not False}
for n,g in G.items(): ev(n,g)
print('--- split at confirming cadences')
def split(p,ahead,kinds=('PAC','IAC')):
    T=ST[p]['times']; out=[]; en=collections.defaultdict(list)
    for a,x,y,*_ in ST[p]['every']: en[x,y].append(a)
    C=collections.defaultdict(list)
    for i,kd,k in FE[p][0]:
        if kd in kinds: C[k].append(i)
    for a,b,x,y in EV[p]:
        tu=sorted(set([a,b]+[t for t in en[x,y] if a<=t<=b])); cs=sorted(C[y]); i=0
        while i<len(tu):
            f=tu[i]; c=next((c for c in cs if c>=f and (i==0 or c>=f)),None)
            if c is None or c<f: break
            m=[t for t in tu[i:] if t<=c]
            if T[c]-T[m[-1]]<=ahead: out.append((m[0],m[-1],x,y,c))
            i+=len(m)
            # further turns must follow the cadence
    return out
def evs(n,D):
    m=t0=k=ch=0; L=[]
    for p,Q in D.items():
        T=ST[p]['times']; k+=len(Q); L+=[T[q[1]]-T[q[0]] for q in Q]
        for t,x,y in ex(ST[p]):
            t0+=1; m+=any((q[2],q[3])==(x,y) and T[q[0]]-1<=t<=T[q[1]]+1 for q in Q)
            z=[(max(0,T[q[0]]-1),min(T[-1],T[q[1]]+1)) for q in Q if (q[2],q[3])==(x,y)]; z.sort(); u=-1; s=0
            for a,b in z: s+=max(0,b-max(a,u)); u=max(u,b)
            ch+=s/T[-1]
    L.sort(); print(f'{n:30} events {k} met {m}/{t0} by chance {ch:.0f} range median {L[len(L)//2]} p90 {L[int(.9*len(L))]} max {L[-1]}')
evs('all',{p:[tuple(e) for e in EV[p]] for p in ALL}); evs('cad8 whole range',{p:[e for e,f in L if f['cad8']] for p,L in ALL.items()}); evs('stored',{p:[e for e,f in L] for p,L in STO.items()}); evs('stored cad8',{p:[e for e,f in L if f['cad8']] for p,L in STO.items()})
for h in(4,8,16): evs(f'split, cadence within {h}',{p:split(p,h) for p in ALL})
print('=== in force')
def force(p,ahead):
    T=ST[p]['times']; C=sorted((i,k) for i,kd,k in FE[p][0] if kd in('PAC','IAC')); out=[]
    en=collections.defaultdict(list)
    for a,x,y,*_ in ST[p]['every']: en[x,y].append(a)
    for a,b,x,y in EV[p]:
        tu=sorted(set([a,b]+[t for t in en[x,y] if a<=t<=b]))
        # each cadence in the new key not preceded by another in it since the last in some other key
        prev=None
        for i,(c,k) in enumerate(C):
            if k!=y: prev=c if prev is None or True else prev; continue
            before=[(d,q) for d,q in C if d<c]
            if before and before[-1][1]==y: continue
            lo=before[-1][0] if before else -1
            m=[t for t in tu if lo<=t<=c]
            if m and T[c]-T[m[-1]]<=ahead: out.append((m[0],m[-1],x,y,c))
    return sorted(set(out))
for h in(4,8,16): evs(f'in force, cadence within {h}',{p:force(p,h) for p in ALL})
Q={p:force(p,8) for p in ALL}
c=collections.Counter(); L=[]
for p in ALL:
    T=ST[p]['times']; cad=[(T[i],k) for i,kd,k in FE[p][0] if kd in('PAC','IAC')]
    for t,x,y in ex(ST[p]):
        st=any(abs(T[a]-t)<=1 and (u,v)==(x,y) for a,u,v in ST[p]['stored']); nw=any((q[2],q[3])==(x,y) and T[q[0]]-1<=t<=T[q[1]]+1 for q in Q[p]); al=any((q[2],q[3])==(x,y) and T[q[0]]-1<=t<=T[q[1]]+1 for q in EV[p])
        c['main' if st else '-','new' if nw else '-']+=1
        nx=min([u for u,_,_ in ex(ST[p]) if u>t]+[T[-1]]); hc=any(k==y and t<=u<=nx for u,k in cad)
        if st and not nw: L.append((p[-34:],t,x,y,'in events' if al else 'left','cadence in it' if hc else 'no cadence','lasts',nx-t))
print(c); print(*L[:60],sep='\n')
