import sys,os,random,json; sys.path.insert(0,'runs'); from feat2 import *
os.makedirs(B+'cadence-lit/ce4/blind',exist_ok=True); os.makedirs(B+'cadence-lit/ce4/key',exist_ok=True)
exec(open('runs/pool3.py').read()); BB=B; P=A; Bx=BB+'cadence-lit/ce4/'
seen=collections.defaultdict(list)
for j in J: seen[j['p']].append(P[j['p']]['slices'][j['at']][0])
B=Bx; print(len(P),'pieces')
N=['Fb','Cb','Gb','Db','Ab','Eb','Bb','F','C','G','D','A','E','B','F#','C#','G#','D#','A#','E#','B#']
def nm(m,t):
    i=t+8; b=N[i] if 0<=i<len(N) else ('?'); 
    if b=='?': b='FCGDAEB'[(t+1)%7]+('#'*((t+1)//7) if t>5 else 'b'*(-((t+1)//7)))
    base={'C':0,'D':2,'E':4,'F':5,'G':7,'A':9,'B':11}[b[0]]+b.count('#')-b[1:].count('b')
    return b+str((m-base)//12-1)
for r in P.values():
    S=r['slices']; r['final']=final(r); r['fends']=ends(r); mv=set()
    for a,k,y in r['main']:
        if k=='PAC':
            i=bassat(S,a,nk(y)); a=i[1] if isinstance(i,tuple) else a
        mv.add((a,k,y))
    r['main2']=mv
rnd=random.Random(66113); out=[]
want={('HC','kept'):40,('HC','added'):44}
for (k,side),n in want.items():
    c=[]
    for p in sorted(P):
        r=P[p]
        if k=='END': M={(a,'END','') for a in r['mainends']}; F={(a,'END','') for a in r['fends']}
        else: M={x for x in r['main2'] if x[1]==k}; F={x for x in r['final'] if x[1]==k}
        c+=[(p,)+x for x in sorted({'kept':M&F,'added':F-M,'dropped':M-F}[side])]
    c=[x for x in c if all(abs(P[x[0]]['slices'][x[1]][0]-t)>16 for t in seen[x[0]])]
    size=len(c); rnd.shuffle(c); per=collections.Counter(); got=[]
    for x in c:
        if per[x[0]]<2: per[x[0]]+=1; got.append(x)
        if len(got)==n: break
    print(k,side,'of',size,'drawn',len(got),'pieces',len(per)); out+=[dict(side=side,piece=p,at=a,kind=kk,key=y) for p,a,kk,y in got]
rnd.shuffle(out)
W={'PAC':'a perfect authentic cadence','IAC':'an imperfect authentic cadence','HC':'a half cadence'}
for i,x in enumerate(out):
    r=P[x['piece']]; S=r['slices']; x['name']=f'Q{i+1:03d}'; T=S[x['at']][0]; x['time']=T; k=x['key']
    x['label']=[kk for t,kk,_ in r['labels'] if abs(t-T)<=1.0001]
    c=f"{W[x['kind']]} in {k[0].upper()+k[1:]} {'major' if k[0].isupper() else 'minor'} arrives at the moment marked >" if x['kind']!='END' else 'a phrase, or a part of one that a listener would hear as closed off, ends with the note or chord struck at the moment marked >'
    L=[]; last=None
    for j,s in enumerate(S):
        if T-9<=s[0]<=T+9:
            e=r['expert'][j]; f='  (fermata before this)' if j and s[4]>S[j-1][4] else ''
            L.append(f"{'>' if j==x['at'] else ' '} bar {s[2]+1:<4} {s[0]:8.2f} L{s[3]} {' '.join(('' if n[2] else '_')+nm(n[0],n[1]) for n in s[6]) or '(silence)':44} {e if e and e!=last else ''}{f}".rstrip()); last=e
    if S[-1][0]<=T+9: L.append('  (end of the piece)')
    open(f"{B}blind/{x['name']}.txt",'w').write(f"{x['name']}\nTO JUDGE: {c}\nColumns: bar, time in quarter notes, metrical strength (L4 = downbeat), notes sounding from the lowest (_ = held on), an expert's key and numeral where it changes\n\n"+'\n'.join(L)+'\n')
json.dump(out,open(B+'key/key.json','w'),indent=0); print(len(out),'places')
