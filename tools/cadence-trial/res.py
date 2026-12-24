import json,collections,random,sys,os
B='/tmp/claude-1000/s/618160983288/scratchpad/cadence-lit/'+(sys.argv[1] if len(sys.argv)>1 else 'ce1')+'/'
K={x['name']:x for x in json.load(open(B+'key/key.json'))}; V={}
for f in sorted(os.listdir(B)):
    if f[0] in 'ab' and f.endswith('.json'):
        for x in json.load(open(B+f)): V.setdefault(x['name'],{})[f[0]]=x
two=[n for n in K if len(V.get(n,{}))==2]; print('judged by two',len(two),'same verdict',sum(V[n]['a']['verdict']==V[n]['b']['verdict'] for n in two),'same on wrong',sum((V[n]['a']['verdict']=='wrong')==(V[n]['b']['verdict']=='wrong') for n in two))
def c(ns): 
    v=[x['verdict'] for n in ns for x in V.get(n,{}).values()]; return len(v),v.count('wrong'),v.count('doubtful'),v.count('plausible')
rnd=random.Random(1)
for k in ('PAC','IAC','HC','END'):
    r={}
    for s in ('kept','added','dropped'):
        ns=[n for n in K if K[n]['kind']==k and K[n]['side']==s]
        if not ns: continue
        r[s]=ns; t,w,d,p=c(ns); print(f'{k:4}{s:8} places {len(ns):3} wrong {w:3}/{t:3} {100*w/max(t,1):3.0f}%  doubtful {d} plausible {p}')
    for a in ('added','dropped'):
        if a not in r or 'kept' not in r: continue
        ps=sorted({K[n]['piece'] for n in r[a]+r['kept']}); by=collections.defaultdict(lambda:{'x':[],'k':[]})
        for n in r[a]: by[K[n]['piece']]['x'].append(n)
        for n in r['kept']: by[K[n]['piece']]['k'].append(n)
        d=[]
        for _ in range(3000):
            q=rnd.choices(ps,k=len(ps)); x=c([n for p in q for n in by[p]['x']]); y=c([n for p in q for n in by[p]['k']])
            if x[0] and y[0]: d.append(100*(x[1]/x[0]-y[1]/y[0]))
        d.sort(); x=c(r[a]); y=c(r['kept']); print(f"     {a}-kept {100*(x[1]/x[0]-y[1]/y[0]):+.0f} [{d[75]:+.0f},{d[-75]:+.0f}]")
if '-l' in sys.argv:
    for n,x in sorted(K.items(),key=lambda t:(t[1]['kind'],t[1]['side'])):
        if any(v['verdict']=='wrong' for v in V.get(n,{}).values()): print(n,x['kind'],x['side'],x['piece'][-30:],round(x['time'],2),x['key'],[v['verdict'][0] for v in V[n].values()],x['label'],'|'.join(v['reason'][:85] for v in V[n].values()))
