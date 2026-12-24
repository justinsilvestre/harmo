import sys; sys.path.insert(0,'runs'); from feat2 import *
P=load(); J=judged(P)
for r in P.values(): r['final']=final(r); r['cad']={a for a,k,y in r['final']}; r['gaps']={i for i in range(len(r['slices'])) if any(x[2] for x in r['slices'][i][6]) and gap_end(r['slices'],i)}
def met(R,k,key='final'): return sum(any(o[1]==k and abs(r['slices'][o[0]][0]-t)<=1.0001 for o in r[key]) for r in R for t,kk,_ in r['labels'] if kk==k)
for c in ('sonatas','choral','variations'):
    R=[r for r in P.values() if c in r['piece'] and r['labelled']]
    for k in ('PAC','IAC','HC'):
        n=lambda key:len({(r['piece'],o[0]) for r in R for o in r[key] if o[1]==k}); u=lambda key:sum(not lab(r,a,k) for r in R for a in {o[0] for o in r[key] if o[1]==k})
        print(c,k,'labels',sum(kk==k for r in R for _,kk,_ in r['labels']),'met main/final',met(R,k,'main'),met(R,k),'offered',n('main'),n('final'),'unexplained',u('main'),u('final'))
    R=[r for r in R if r['phrase_ends']]
    for n,g in (('main',lambda r:r['mainends']),('new',lambda r:r['newends']),('cad',lambda r:r['cad']),('gaps',lambda r:r['gaps']),('cad+gaps',lambda r:r['cad']|r['gaps']),('FINAL',ends)):
        T=lambda r,a:r['slices'][a][0]
        print('   END',n,'ends',sum(len(r['phrase_ends']) for r in R),'met',sum(any(abs(T(r,a)-t)<=1.0001 for a in g(r)) for r in R for t in r['phrase_ends']),'offered',sum(len(g(r)) for r in R),'unexpl',sum(not any(abs(T(r,a)-t)<=1.0001 for t in r['phrase_ends']) for r in R for a in g(r)))
js=[j for j in J if j['kind']=='END']
for n,g in (('main',lambda r:r['mainends']),('cad',lambda r:r['cad']),('gaps',lambda r:r['gaps']),('cad+gaps',lambda r:r['cad']|r['gaps']),('main not cad+gaps',lambda r:r['mainends']-r['cad']-r['gaps']),('FINAL',ends),('gaps not cad',lambda r:r['gaps']-r['cad'])): stat(n,[j for j in js if j['at'] in g(P[j['p']])])
for k in ('PAC','IAC','HC'): 
    js=[j for j in J if j['kind']==k]; stat(k+' final',[j for j in js if (j['at'],k,j['key']) in P[j['p']]['final']]); stat(k+' main',[j for j in js if (j['at'],k,j['key']) in P[j['p']]['main']])
