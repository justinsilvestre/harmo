import sys; sys.path.insert(0,'runs'); exec(open('runs/u2.py').read().split("if __name__")[0])
G=load('runs/fresh2.jsonl','runs/freshmain2.jsonl'); J+=ce('ce2',G); A.update(G)
for r in A.values(): r['final']=final(r)
def home4(S,a,ton,back):  # the natural fourth degree of the key claimed sounds in the lead-up
    T=S[a][0]; return any(x[1]==ton-1 for s in S[max(0,a-150):a] if s[0]>=T-back for x in s[6])
def raised(S,a,ton,back):
    T=S[a][0]; return any(x[1]==ton+6 for s in S[max(0,a-150):a] if s[0]>=T-back for x in s[6])
def forms(S,a,ton,back):
    T=S[a][0]; n=q=0
    for s in S[max(0,a-150):a]:
        if s[0]>=T-back:
            for x in s[6]:
                if x[1]==ton-1: n+=s[1]
                if x[1]==ton+6: q+=s[1]
    return n,q
def notleft(S,a,ton):
    b,_=bass_before(S,a,ton); V=V7(ton+1)
    for x in reversed(b):
        if x[2]==ton+1: return True
        if x[2] not in V: return False
    return False
def info(r,a,ky):
    S=r['slices']; ton=nk(ky); f=hcf(S,a,ky); f['mb']=mbreak(S,a,f['len']); after(r,r['new'][a,'HC',ky],f)
    for k in (4,8): f['h%d'%k]=home4(S,a,ton,k); f['r%d'%k]=raised(S,a,ton,k); n,q=forms(S,a,ton,k); f['m%d'%k]=n>=q
    f['notleft']=notleft(S,a,ton); f['est']=1; return f
R=[r for r in A.values() if 'sonatas' in r['piece'] and r['labelled']]
js=[j for j in J if j['kind']=='HC' and (j['at'],'HC',j['key']) in A[j['p']]['final']]
for j in js: j['f']=info(A[j['p']],j['at'],j['key'])
off=[(r,x[0],info(r,x[0],x[2])) for r in R for x in r['final'] if x[1]=='HC']
def ev(n,g):
    ok=[j for j in js if g(j['f'])]; X=[(r,a) for r,a,f in off if g(f)]
    met=sum(any(r2 is r and abs(r['slices'][a][0]-t)<=1.0001 for r2,a in X) for r in R for t,k,_ in r['labels'] if k=='HC')
    t=sum(len(j['v']) for j in ok); w=sum(v=='wrong' for j in ok for v in j['v']); print(f"{n:40} judged {len(ok):4} wrong {100*w/max(t,1):3.0f}% ({w}/{t}) | offered {len({(r['piece'],a) for r,a in X}):5} labels met {met}")
if __name__=='__main__':
    brk=lambda f:bool(f['mb'] or f['brk_in'])
    for n,g in {'now':lambda f:True,'natural 4 in 4':lambda f:f['h4'],'natural 4 in 8':lambda f:f['h8'],'no natural 4 in 8':lambda f:not f['h8'],'raised in 8, no natural in 8':lambda f:f['r8'] and not f['h8'],'raised last':lambda f:f['raised4'],'raised last & more natural(8)':lambda f:f['raised4'] and f['m8'],'raised last & more raised(8)':lambda f:f['raised4'] and not f['m8'],'more raised (8)':lambda f:not f['m8'],'after natural':lambda f:f['after4']==-1,'after raised':lambda f:f['after4']==1,'after none':lambda f:f['after4']==0,
      'raised before and after':lambda f:f['raised4'] and f['after4']!=-1,'notleft':lambda f:f['notleft'],'break':brk,'no break':lambda f:not brk(f),
      'X: m8 & left':lambda f:f['m8'] and not f['notleft'],'X & not(raised&after!=nat)':lambda f:f['m8'] and not f['notleft'] and not (f['raised4'] and f['after4']!=-1),'X & break':lambda f:f['m8'] and not f['notleft'] and brk(f),
      'home: h8 or no r8; left':lambda f:(f['h8'] or not f['r8']) and not f['notleft']}.items(): ev(n,g)
