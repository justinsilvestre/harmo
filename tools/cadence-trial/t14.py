exec(open('runs/t12.py').read().split("def met(R")[0])
def earliest(o):
    d=[(w[0],w[3]) for w in o['ways'] if w[2] and not '/' in w[2]]
    w=[x for x in o['ways']]; t=[x for x in w if nk(x[1])==nk(o['key'])]
    if not t: return True
    m=min(x[0] for x in t); return any(x[3] for x in t if x[0]==m)
tot=lost=back=0; cause=collections.Counter(); ex=[]
for r in P.values():
    S=r['slices']
    for t,k,ky in r['labels']:
        if k!='PAC' or 'sonatas' not in r['piece']: continue
        n=[o for o in r['offers'] if o['kind']=='PAC' and abs(S[o['at']][0]-t)<=1.0001]
        if not n: continue
        tot+=1
        fin=any(x[1]=='PAC' and abs(S[x[0]][0]-t)<=1.0001 for x in r['final'])
        if not any(earliest(o) for o in n):
            lost+=1; back+=fin
            if fin and len(ex)<8:
                o=n[0]; b,_=bass_before(S,o['at'],0); ex.append((r['piece'][-9:],round(S[o['at']][0],2),o['key'],[(round(S[x[0]][0]-S[o['at']][0],2),x[2]-nk(o['key'])) for x in b[-5:]]))
        if not fin:
            o=n[0]; a=o['at']; kk=o['key']; cause['bass' if not c1(S,a,nk(kk)) else 'tonic bass' if not c2(S,a,nk(kk)) else 'mode' if not mode_ok(S,a,kk) else 'melody']+=1; print('lost now',r['piece'][-9:],round(S[a][0],2),kk,'bass' if not c1(S,a,nk(kk)) else 'tonic bass' if not c2(S,a,nk(kk)) else 'mode' if not mode_ok(S,a,kk) else 'melody',topkind(S,a,nk(kk)))
print('found',tot,'lost by earliest',lost,'of these kept now',back,cause); print(*ex,sep='\n')
print('wrong left')
for j in J:
    if j['kind']!='END' and 'wrong' in j['v'] and (j['at'],j['kind'],j['key']) in P[j['p']]['final']: print(j['kind'],j['p'][-26:],round(P[j['p']]['slices'][j['at']][0],2),j['key'],j['v'],j['why'][0][:80])
