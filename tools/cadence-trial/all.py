# everything on the 775 pieces: labels met and cadences offered, main against the trial; and the wrong ones left, by cause
exec(open('runs/pool.py').read())
H=load('runs/fresh3.jsonl','runs/freshmain3.jsonl'); A.update(H)
for r in A.values(): r['final']=final(r); r['fe']=ends(r)
print(len(A),'pieces')
R=[r for r in A.values() if r['labelled']]
for c in ('piano-sonatas-mozart','piano-sonatas-beethoven',''):
    Q=[r for r in R if r['piece'].startswith(c)]
    for k in ('PAC','IAC','HC'):
        L=[(r,t) for r in Q for t,kk,_ in r['labels'] if kk==k]
        if not L: continue
        f=lambda key:sum(any(o[1]==k and abs(r['slices'][o[0]][0]-t)<=1.0001 for o in r[key]) for r,t in L)
        typed=[r for r in Q if any(kk for _,kk,_ in r['labels'])]; n=lambda key:{(r['piece'],o[0]) for r in typed for o in r[key] if o[1]==k}; u=lambda key:sum(not lab(A[p],a,k) for p,a in n(key))
        print(c or 'all',k,'labels',len(L),'met',f('main'),f('final'),'offered',len(n('main')),len(n('final')),'unexplained',u('main'),u('final'))
for c in ('sonatas','choral','variations',''):
    Q=[r for r in A.values() if r['phrase_ends'] and c in r['piece']]; g=lambda key:(sum(any(abs(r['slices'][a][0]-t)<=1.0001 for a in r[key]) for r in Q for t in r['phrase_ends']),sum(len(r[key]) for r in Q))
    print('END',c or 'all',sum(len(r['phrase_ends']) for r in Q),'main',g('mainends'),'trial',g('fe'))
T=collections.Counter()
for r in A.values():
    for a,k,y in r['main']: T['main',k]+=1
    for a,k,y in r['final']: T['trial',k]+=1
    T['main','END']+=len(r['mainends']); T['trial','END']+=len(r['fe'])
print(T)
