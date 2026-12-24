import json,collections,sys,os
D=sys.argv[1]; K={x['name']:x for x in json.load(open(D+'/key/key.json'))}; V=collections.defaultdict(list)
for f in sorted(os.listdir(D)):
    if f[0] in 'abcd' and f.endswith('.json'):
        for x in json.load(open(D+'/'+f)): V[x['name']].append((x['verdict'],x['reason']))
print('judged by two',sum(len(v)==2 for v in V.values()),'agree on wrong',sum((v[0][0]=='wrong')==(v[1][0]=='wrong') for v in V.values() if len(v)==2))
g=collections.defaultdict(list)
for n,x in K.items(): g[x['kind'],x['side']].append(n)
for k,ns in sorted(g.items()):
    c=collections.Counter(v for n in ns for v,_ in V[n]); t=sum(c.values()); print(k,'places',len(ns),'wrong',c['wrong'],'/',t,f"{100*c['wrong']/max(t,1):.0f}%",dict(c))
if len(sys.argv)>2:
    for n,x in sorted(K.items(),key=lambda t:(t[1]['kind'],t[1]['side'])):
        if any(v=='wrong' for v,_ in V[n]) and x['side'] in sys.argv[2].split(','): print(n,x['kind'],x['side'],x['piece'][-32:],x['time'],x['key'],x['label'],'|'.join(v[0]+':'+r[:90] for v,r in V[n]))
