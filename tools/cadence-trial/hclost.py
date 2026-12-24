exec(open('runs/pool.py').read()); H=load('runs/fresh3.jsonl','runs/freshmain3.jsonl'); A.update(H)
C=collections.Counter(); ex=collections.defaultdict(list); n=0
for r in A.values():
    if not r['labelled']: continue
    r['final']=final(r); S=r['slices']; p={(a,y) for a,k,y in r['final'] if k=='PAC'}
    for t,k,ky in r['labels']:
        if k!='HC': continue
        n+=1; near=lambda X:[o for o in X if o[1]=='HC' and abs(S[o[0]][0]-t)<=1.0001]
        if near(r['final']): C['found']+=1; continue
        N=near(r['new'])
        if not N: C['no history hears it']+=1; continue
        why=set()
        for a,_,y in N:
            f=hcf(S,a,y); f['mb']=mbreak(S,a,f['len']); after(r,r['new'][a,'HC',y],f); ton=nk(y)
            pen=f['auth'] is not None and not (f['hard'] is not None and f['hard']<=f['auth']+1e-6) and not f['auth_restates']
            nobreak=not(f['mb'] or f['brk_in'] or (f['raised4'] and not f['fifthbass'] and f['level']>=3 and f['stands']) or f['len']>=4)
            w=[]
            if nobreak: w.append('no ending heard after V')
            if pen: w.append('V goes on to an authentic cadence')
            if not hmode(S,a,y): w.append('mode')
            if not home_heard(S,a,ton): w.append('home key not heard before')
            b,_=bass_before(S,a,ton); 
            if (b and b[-1][2]==ton+1) or not(S[a][6] and S[a][6][0][1]==ton+1 and S[a][6][0][2]): w.append('bass does not move to 5 here')
            if f['fifthbass'] and f['raised4']: w.append('own root-position dominant')
            if f['seventh'] is not None and f['seventh']<1: w.append('seventh')
            if not stated(S,a,ton+1,f['len']): w.append('triad not stated')
            why.add(tuple(w) or ('other',))
        w=min(why,key=len); C[w if len(w)==1 else 'several']+=1; ex[w].append((r['piece'][-9:],round(t,1)))
print(n); [print(v,k) for k,v in C.most_common()]
print(ex[('no ending heard after V',)][:14])
