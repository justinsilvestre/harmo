import sys; sys.path.insert(0,'runs')
import importlib; mod=sys.argv[1]; m=importlib.import_module(mod); sys.modules['feat2']=m; exec(open('runs/u2.py').read().split("if __name__")[0])
for r in A.values(): r['final']=m.final(r); r['fe']=m.ends(r)
for k in ('PAC','IAC','HC'):
    X=[j for j in J if j['kind']==k and (j['at'],k,j['key']) in A[j['p']]['final']]; stat(k,X)
X=[j for j in J if j['kind']=='END' and j['at'] in A[j['p']]['fe']]; stat('END',X)
R=[r for r in A.values() if r['labelled'] and 'sonatas' in r['piece']]
for k in ('PAC','IAC','HC'):
    L=[(r,t) for r in R for t,kk,_ in r['labels'] if kk==k]; f=lambda key:sum(any(o[1]==k and abs(r['slices'][o[0]][0]-t)<=1.0001 for o in r[key]) for r,t in L); n=lambda key:{(r['piece'],o[0]) for r in R for o in r[key] if o[1]==k}; u=lambda key:sum(not lab(A[p],a,k) for p,a in n(key))
    print(k,'labels',len(L),'met main',f('main'),'trial',f('final'),'offered',len(n('main')),len(n('final')),'unexplained',u('main'),u('final'))
R=[r for r in A.values() if r['phrase_ends'] and r['labelled']]
for c in ('sonatas','choral','variations'):
    Q=[r for r in R if c in r['piece']]; g=lambda key:(sum(any(abs(r['slices'][a][0]-t)<=1.0001 for a in r[key]) for r in Q for t in r['phrase_ends']),sum(len(r[key]) for r in Q))
    print('END',c,sum(len(r['phrase_ends']) for r in Q),'main',g('mainends'),'trial',g('fe'))
