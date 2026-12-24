exec(open('runs/u4.py').read().split("def info(r,a,ky)")[0])
H=load('runs/fresh3.jsonl','runs/freshmain3.jsonl'); J+=ce('ce3',H); A.update(H)
for r in H.values(): r['final']=final(r)
def seqstep(S,a,ton):  # the bass a fifth (or fourth) apart from chord to chord into the dominant and out of it
    return False
def tonic_here(r,a,ton):
    return any(x['at']==a and x['kind'] in('PAC','IAC') and nk(x['key'])==ton+1 for x in r['offers'])
def tonic_ok(r,a,ton): return any(x[0]==a and x[1] in('PAC','IAC') and nk(x[2])==ton+1 for x in r['final'])
def info(r,a,ky):
    S=r['slices']; ton=nk(ky); f=hcf(S,a,ky); f['mb']=mbreak(S,a,f['len']); after(r,r['new'][a,'HC',ky],f)
    o=r['new'][a,'HC',ky]; f['I']=tonic_here(r,a,ton); f['Iok']=tonic_ok(r,a,ton)
    rd=o['readings']; f['asI']=any(nk(k)==ton+1 and g in('I','i') for k,g,_ in rd); f['asV']=[i for i,(k,g,_) in enumerate(rd) if nk(k)==ton and g=='V']; f['first']=min(o['by'])==0; f['share']=len(o['by'])/max(1,len(rd))
    f['rankI']=min([i for i,(k,g,_) in enumerate(rd) if nk(k)==ton+1 and g in('I','i')] or [99]); f['rankV']=min(o['by'])
    n8=lambda t:any(x[1]==t for s in S[max(0,a-150):a] if s[0]>=S[a][0]-8 for x in s[6]); f['tonicbass']=any(q[2]==ton for q in bass_before(S,a,ton)[0])
    f['n4after']=f['after4']==-1; f['beg']=begun(S,a); f['main']=(a,'HC',ky) in r['main']; f['tonicchord']=any({ton,(ton-3 if ky[0].islower() else ton+4)}<={x[1] for x in s[6]} for s in S[max(0,a-150):a] if s[0]>=S[a][0]-8)
    return f
R=[r for r in A.values() if 'sonatas' in r['piece'] and r['labelled']]
js=[j for j in J if j['kind']=='HC' and (j['at'],'HC',j['key']) in A[j['p']]['final']]
for j in js: j['f']=info(A[j['p']],j['at'],j['key'])
off=[(r,x[0],info(r,x[0],x[2])) for r in R for x in r['final'] if x[1]=='HC']
def ev(n,g):
    ok=[j for j in js if g(j['f'])]; X=[(r,a) for r,a,f in off if g(f)]
    met=sum(any(r2 is r and abs(r['slices'][a][0]-t)<=1.0001 for r2,a in X) for r in R for t,k,_ in r['labels'] if k=='HC')
    t=sum(len(j['v']) for j in ok); w=sum(v=='wrong' for j in ok for v in j['v']); print(f"{n:34} judged {len(ok):4} wrong {100*w/max(t,1):3.0f}% ({w}/{t}) | offered {len({(r['piece'],a) for r,a in X}):5} labels met {met}")
if __name__=='__main__':
    brk=lambda f:bool(f['mb'] or f['brk_in'])
    G={'now':lambda f:True,'main too':lambda f:f['main'],'new':lambda f:not f['main'],'V also an authentic arrival':lambda f:f['I'],'.. ok one':lambda f:f['Iok'],'not an authentic arrival':lambda f:not f['I'],'offered as I too':lambda f:f['asI'],'not offered as I':lambda f:not f['asI'],'I ranked before V':lambda f:f['rankI']<f['rankV'],'V before I':lambda f:f['rankV']<f['rankI'],'level>=2':lambda f:f['level']>=2,'level<2':lambda f:f['level']<2,'begun<4':lambda f:f['beg']<4,'home tonic chord in 8':lambda f:f['tonicchord'],'no home tonic':lambda f:not f['tonicchord'],'break':brk,'no break':lambda f:not brk(f)}
    for n,g in G.items(): ev(n,g)
    a1=lambda f:not f['I'] and f['level']>=2
    print('--'); ev('not I, level>=2',a1); ev(' + home tonic',lambda f:a1(f) and f['tonicchord']); ev(' + home tonic + begun>=4',lambda f:a1(f) and f['tonicchord'] and f['beg']>=4); ev(' .. + break',lambda f:a1(f) and f['tonicchord'] and f['beg']>=4 and brk(f)); ev(' .. new',lambda f:a1(f) and f['tonicchord'] and f['beg']>=4 and not f['main']); ev(' .. main',lambda f:a1(f) and f['tonicchord'] and f['beg']>=4 and f['main']); ev(' .. break new',lambda f:a1(f) and f['tonicchord'] and f['beg']>=4 and not f['main'] and brk(f))
