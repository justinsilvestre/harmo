import json,collections
B='/tmp/claude-1000/s/618160983288/scratchpad/'
D={'cad1':'old-keys/cad1','cad2':'old-keys/cad2','cad3':'old-keys/cad3','ca1':'cadence-after/ca1','ca2':'cadence-after/ca2'}
def load(new='runs/dev.jsonl',main='runs/devmain.jsonl'):
    P={r['piece']:r for r in map(json.loads,open(new))}; M={r['piece']:r for r in map(json.loads,open(main))}
    for p,r in P.items():
        r['main']={(a,k,y) for a,k,y in M[p]['offers']}; r['mainends']=set(M[p]['ends'])
        r['new']={(o['at'],o['kind'],o['key']):o for o in r['offers']}; r['newends']={e[0] for e in r['ends']}
    return P
def judged(P):
    out=[]
    for d,f in D.items():
        V=[{x['name']:x for x in json.load(open(B+f+'/'+v))} for v in ('v1.json','v2.json')]
        for x in json.load(open(B+f+'/key/key.json')):
            r=P.get(x['piece']); 
            if not r: continue
            at=[i for i,s in enumerate(r['slices']) if abs(s[0]-x['time'])<.01]
            if not at: continue
            out.append(dict(d=d,x=x,p=x['piece'],at=at[0],kind=x['kind'],key=x['key'],v=[v[x['name']]['verdict'] for v in V if x['name'] in v],why=[v[x['name']]['reason'] for v in V if x['name'] in v]))
    return out
def stat(n,js):
    t=sum(len(j['v']) for j in js); w=sum(v=='wrong' for j in js for v in j['v']); print(f"{n:46} places {len(js):4} wrong {w:3}/{t:3} {100*w/max(t,1):3.0f}%")
def lab(r,at,kind):
    t=r['slices'][at][0]; return any(abs(t-a)<=1.0001 and k in (None,kind) for a,k,_ in r['labels'])
