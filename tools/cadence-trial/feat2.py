from dev import *
import os
NOSTATE='NOSTATE' in os.environ
def nk(name):  # tonic tpc
    L={'F':-1,'C':0,'G':1,'D':2,'A':3,'E':4,'B':5}; t=L[name[0].upper()]
    for c in name[1:]: t+= 7 if c=='#' else -7
    return t
def beat(S,at):  # end time of the beat in which slice at lies (next slice of level 2 or more), at most 1.5
    t=S[at][0]
    for s in S[at+1:]:
        if s[3]>=2 or s[0]>=t+1.5-1e-6: return min(s[0],t+1.5)
    return t+1.5
def basslines(S,at,back=8.0):
    t=S[at][0]; L=set()
    for s in S[max(0,at-200):min(len(S),at+20)]:
        if t-back<=s[0]<=t+2 and len(s[6])>1: L.add((s[6][0][3],s[6][0][4]))
    return L
def bassseq(S,frm,to,L):  # struck lowest notes of the bass lines, as (index, midi, tpc, level)
    q=[]
    for i in range(frm,to):
        n=[x for x in S[i][6] if (x[3],x[4]) in L]
        if n and n[0][2]: 
            low=min(n,key=lambda x:x[0]); q.append((i,low[0],low[1],S[i][3]))
    return q
def prune(q):  # leave out a note that only returns above lower notes of an alternating figure
    out=[]
    for k,b in enumerate(q):
        prev=q[k-1] if k>=1 else None; pp=q[k-2] if k>=2 else None; nx=q[k+1] if k+1<len(q) else None; nn=q[k+2] if k+2<len(q) else None
        ret=pp and prev and pp[1]==b[1] and prev[1]<b[1]
        fwd=nx and nn and nn[1]==b[1] and nx[1]<b[1]
        between=prev and nx and prev[1]<b[1] and nx[1]<b[1]
        if (ret or fwd) and prev and prev[1]<b[1] : continue
        out.append(b)
    return out
def bass_before(S,at,ton,back=8.0):
    L=basslines(S,at); t=S[at][0]; f=at
    while f>0 and S[f-1][0]>=t-back: f-=1
    e=at
    while e<len(S) and S[e][0]<t+1.5: e+=1
    q=prune(bassseq(S,f,e,L)); b=[x for x in q if x[0]<at]; a=[x for x in q if x[0]>=at]
    return b,a
def c1(S,at,ton):
    b,_=bass_before(S,at,ton)
    if not b: return None
    if b[-1][2]==ton+1: return True
    if b[-1][2]==ton-1 and len(b)>1 and b[-2][2]==ton+1: return True
    return False
def c2(S,at,ton):
    _,a=bass_before(S,at,ton); end=S[at][0]+1.0
    if len(S[at][6])>1 or not a: return True
    a=[x for x in a if S[x[0]][0]<end-1e-6]
    n=S[at][6]
    if not n: return False
    L=basslines(S,at)
    if (n[0][3],n[0][4]) in L and len(L)==1 : return True
    # a lone note: the first note of another, lower line within the beat
    for i in range(at+1,len(S)):
        if S[i][0]>=end-1e-6: break
        low=S[i][6][0] if S[i][6] else None
        if low and low[0]<n[0][0]: return low[1]==ton
    return True
def c1(S,at,ton):
    b,_=bass_before(S,at,ton); root=ton+1; V={root,root+4,root+1,root-2}
    if not b: return None
    for i in range(len(b)-1,-1,-1):
        x=b[i]
        if x[2]==root:
            later=b[i+1:]
            ok=all((y[2] in V and y[1]>x[1]) or (y[2]==root) or (y[2]==ton-1 and abs(y[1]-x[1])<=3) for y in later)
            return ok
        if x[2] not in V: return False
    return False
V7=lambda root:{root,root+4,root+1,root-2}
def rootholds(S,b,root,ton):
    for i in range(len(b)-1,-1,-1):
        x=b[i]
        if x[2]==root:
            # a broken chord that rises by leap from another of its notes within the beat has that note as its bass
            k=i-1
            if x[3]<=1 and k>=0 and b[k][2] in V7(root) and b[k][2]!=root and x[1]-b[k][1]>=3 and b[k][3]>=x[3]: return False
            for y in b[i+1:]:
                if y[2]==root or (y[2]==ton-1 and abs(y[1]-x[1])<=3): continue
                if y[1]>x[1] and y[3]<=max(1,x[3]) and (y[2] in V7(root) or y[3]<=x[3]) : continue
                return False
            return True
        if x[2] not in V7(root) and x[3]>=1 and not (i>0 and any(z[2]==root and z[1]<x[1] and z[3]>x[3] for z in b[max(0,i-4):i])): return False
    return False
def bassat(S,at,ton):
    """'at': root then the tonic struck here; ('since',i): the tonic's bass was struck before, at slice i; False: no 5-1 in the bass"""
    b,a=bass_before(S,at,ton); root=ton+1
    if not b: return 'none'
    if b[-1][2]==ton and not(a and a[0][0]==at and a[0][2]!=ton):
        k=len(b)-1
        while k>0 and b[k-1][2]==ton: k-=1
        if S[at][0]-S[b[k][0]][0]<=2.0+1e-6 and rootholds(S,b[:k],root,ton): return ('since',b[k][0])
        return False
    return 'at' if rootholds(S,b,root,ton) else False
c1=lambda S,at,ton: bassat(S,at,ton) is not False
def scale(name):
    t=nk(name); m=name[0].islower()
    return {t+d for d in ((0,2,-3,-1,1,-4,-2,3,5) if m else (0,2,4,-1,1,3,5))}
def bassidx(S,at,ton):
    x=bassat(S,at,ton); return x[1] if isinstance(x,tuple) else at
def mode_ok(S,at,key):
    t=nk(key); m=key[0].islower(); own,oth=(t-3,t+4) if m else (t+4,t-3); T=S[at][0]
    def first(xs):
        for s in xs:
            n={x[1] for x in s[6]}; a,b=own in n,oth in n
            if a and not b: return 1
            if b and not a: return -1
        return 0
    before=first(s for s in reversed(S[:at]) if s[0]>=T-8); after=first(s for s in S[at:at+60] if s[0]<T+2)
    return not((before==-1 and after!=1) or (after==-1 and not m))
def foreign(S,at,key,home,back=4.0):  # a note of the cadence's key that the key held lacks, in the lead-up
    a,h=scale(key),scale(home); T=S[at][0]
    return any(x[1] in a and x[1] not in h for s in S[max(0,at-80):at] if s[0]>=T-back for x in s[6])
def plays(o): return {p for w in o['ways'] if w[3] for p in w[4]}
def est(p): return p.split('|')[0].strip('?!')
def topkind(S,at,ton,chord=(0,)):
    """top voice over the arrival: the arrival's own top note, or where only the bass line sounds, the first top note after it that belongs to the tonic chord"""
    L=basslines(S,at); T=S[at][0]
    for s in S[at:at+40]:
        if s[0]>=T+2-1e-6: break
        up=[x for x in s[6] if (x[3],x[4]) not in L or len(s[6])>=3]
        if not up: continue
        top=max(s[6],key=lambda x:x[0])
        if top[1]-ton in (0,1,4,-3): return top[1]-ton
        # a note outside the chord: look on for its resolution
    return None
def lone_upper(S,at):
    n=S[at][6]; L=basslines(S,at); T=S[at][0]
    if len(n)!=1 or (n[0][3],n[0][4]) in L: return False
    for s in S[at+1:at+30]:
        if s[0]>=T+1-1e-6: return True
        if any((x[3],x[4]) in L for x in s[6]): return False
    return True
def c2(S,at,ton):
    n=S[at][6]
    if len(n)!=1: return True
    T=S[at][0]
    for s in S[at+1:at+30]:
        if s[0]>=T+1-1e-6: break
        low=[x for x in s[6] if x[2] and x[0]<n[0][0] and (x[3],x[4])!=(n[0][3],n[0][4])]
        if low: return False
        if any(x[2] and (x[3],x[4])==(n[0][3],n[0][4]) for x in s[6]) and len(s[6])==1: continue
    return True
def pac_ok(S,at,key):
    t=nk(key); return c1(S,at,t) and c2(S,at,t) and mode_ok(S,at,key) and topkind(S,at,t) in (0,None)
def fermata_or_rest(S,at):  # a fermata or silence just before the arrival
    if at==0: return False
    if S[at][4]>S[at-1][4]: return True
    return not S[at-1][6]
def begun(S,at):  # quarters since the last fermata or silence, or the start
    i=at
    while i>0 and not (S[i][4]>S[i-1][4] or not S[i-1][6]): i-=1
    return S[at][0]-S[i][0]
def group_after(S,at,within=4.0):  # a new group (gap) begins within so many quarters after the arrival
    return any(s[5] or (s[4]>S[at][4]) or not s[6] for s in S[at+1:at+80] if s[0]<=S[at][0]+within)
def hcf(S,at,key,ahead=8.0):
    ton=nk(key); root=ton+1; T=S[at][0]; f={}
    b,_=bass_before(S,at,ton); L=basslines(S,at)
    f['level']=S[at][3]
    # what came before: V already sounding
    V=V7(root)
    pre=[x for x in b if S[x[0]][0]>=T-4]
    f['already']=bool(pre) and pre[-1][2]==root and all(x[1] in V for x in S[at-1][6]) if at else False
    f['begins']=at==0 or fermata_or_rest(S,at) or S[at][5]
    # the dominant's end: the first struck bass note that is not a member of V7 above or on the root
    end=None; nxt=None; brk=None
    for i in range(at+1,len(S)):
        t=S[i][0]
        if t>T+ahead: break
        if brk is None and (S[i][5] or S[i][4]>S[at][4] or not S[i][6]): brk=t-T
        n=[x for x in S[i][6] if (x[3],x[4]) in L and x[2]]
        if n and end is None:
            low=min(n,key=lambda x:x[0])
            if low[1] not in V: end=t-T; nxt=low[1]-ton; f['endlevel']=S[i][3]
            elif not all(x[1] in V for x in S[i][6]) and S[i][3]>=2 and low[1]!=root: end=t-T; nxt=low[1]-ton; f['endlevel']=S[i][3]
    f['len']=end if end is not None else ahead; f['next']=nxt
    f['brk']=brk; f['brk_in']=brk is not None and brk<=f['len']+1e-6
    sev=next((S[i][0]-T for i in range(at,len(S)) if S[i][0]<=T+min(2,f['len']) and any(x[1]==root-2 for x in S[i][6])),None); f['seventh']=sev
    f['third']=any(x[1]==root+4 for s in S[at:at+40] if s[0]<T+min(2,f['len']) for x in s[6])
    # approach through the dominant's own dominant in root position, raised fourth last heard
    f['fifthbass']=bool(b) and b[-1][2]==ton+2
    r=next((1 if any(x[1]==ton+6 for x in s[6]) else -1 for s in reversed(S[:at]) if s[0]>=T-4 and any(x[1] in (ton+6,ton-1) for x in s[6])),0); f['raised4']=r==1
    a=next((1 if any(x[1]==ton+6 for x in s[6]) else -1 for s in S[at:at+100] if s[0]<=T+ahead and any(x[1] in (ton+6,ton-1) for x in s[6])),0); f['after4']=a
    return f
_mel={}
def melody_groups(S):
    """times at which the top line begins a new group: after a gap (from onset to onset, plus the silence) larger than the gaps on both sides (Temperley 2001, p. 68, on a melody)"""
    k=id(S)
    if k in _mel: return _mel[k]
    c=collections.Counter()
    for s in S:
        if s[6]: x=max(s[6],key=lambda x:x[0]); c[x[3],x[4]]+=s[1]
    line=c.most_common(1)[0][0] if c else None
    on=[]; 
    for s in S:
        n=[x for x in s[6] if (x[3],x[4])==line]
        if any(x[2] for x in n): on.append([s[0],s[0]+s[1]])
        elif n and on: on[-1][1]=s[0]+s[1]
    g=[]
    gap=[(on[i+1][0]-on[i][0])+max(0,on[i+1][0]-on[i][1]) for i in range(len(on)-1)]
    for i in range(1,len(gap)-1):
        if gap[i]>gap[i-1]+1e-6 and gap[i]>gap[i+1]+1e-6: g.append((on[i+1][0],gap[i],on[i][0]))
    _mel[k]=g; return g
def mbreak(S,at,ln):
    T=S[at][0]
    for t,gap,last in melody_groups(S):
        if t>T+1e-6 and last>=T-1e-6 and t<=T+ln+1e-6: return (t-T,gap,last-T)
    return None
def sig(S,i,span=2.0):
    T=S[i][0]; out=set()
    for s in S[i:i+60]:
        if s[0]>=T+span-1e-6: break
        for x in s[6]:
            if x[2]: out.add((round(s[0]-T,2),x[0]))
    return out
_sig={}
def beginnings(S):
    k=('b',id(S))
    if k not in _sig:
        mg={round(t,3) for t,_,_ in melody_groups(S)}
        first=next((i for i,s in enumerate(S) if s[6]),0)
        _sig[k]=[i for i,s in enumerate(S) if i==first or s[5] or i and (s[4]>S[i-1][4] or not S[i-1][6]) or round(s[0],3) in mg]
    return _sig[k]
def restates(S,i):
    """a return of music that began a group before: the same notes at the same distances over two quarters"""
    a=sig(S,i)
    if len(a)<3: return False
    for b in beginnings(S):
        if S[b][0]>S[i][0]-4: break
        c=sig(S,b)
        if len(a&c)>=0.8*max(len(a),len(c)): return True
    return False
def authentic(r,o,f=None):
    """the authentic cadences, sound by their own conditions, that arrive on the tonic after this dominant"""
    S=r['slices']; at=o['at']; ton=nk(o['key']); T=S[at][0]
    for x in r['offers']:
        if x['kind'] in('PAC','IAC') and x['at']>at and nk(x['key'])==ton:
            t=S[x['at']][0]-T
            if t>8: continue
            bi=bassidx(S,x['at'],ton)
            ok=pac_ok(S,x['at'],x['key']) if x['kind']=='PAC' else (bassat(S,x['at'],ton)=='at' and c2(S,x['at'],ton))
            if ok and bi>at: return bi
    return None
def after(r,o,f):
    """how the music goes on from a dominant"""
    S=r['slices']; at=o['at']; ton=nk(o['key']); T=S[at][0]
    hard=next((S[i][0]-T for i in range(at+1,len(S)) if S[i][0]<=T+8 and (S[i][4]>S[at][4] or not S[i][6])),None)
    f['hard']=hard; ar=authentic(r,o); f['auth']=None if ar is None else S[ar][0]-T
    f['auth_restates']=ar is not None and restates(S,ar)
    # the first beat after the dominant's own beat on which a group that has begun before returns
    f['ret']=next((S[i][0]-T for i in range(at+1,len(S)) if S[i][0]<=T+min(8,f['len']+1e-6) and restates(S,i)),None)
    bars=[i for i in range(at+1,len(S)) if S[i][3]==4 and S[i][0]<=T+8]
    L=basslines(S,at); f['stands']=False
    for i in bars[:1]:
        n=S[i][6]; f['stands']=bool(n) and n[0][1]==ton+1
    return f
def hc_all(P,js,off):
    for j in js: r=P[j['p']]; o=r['new'][j['at'],'HC',j['key']]; j['f']['mb']=mbreak(r['slices'],j['at'],j['f']['len']); after(r,o,j['f']); j['f']['est']=any(nk(est(p))==nk(j['key']) for p in plays(o))
    for r,o,f in off: f['mb']=mbreak(r['slices'],o['at'],f['len']); after(r,o,f); f['est']=any(nk(est(p))==nk(o['key']) for p in plays(o))
def hmode(S,at,key):
    t=nk(key); m=key[0].islower(); own,oth=(t-3,t+4) if m else (t+4,t-3); T=S[at][0]
    for s in reversed(S[:at]):
        if s[0]<T-8: break
        n={x[1] for x in s[6]}
        if own in n and oth not in n: return True
        if oth in n and own not in n: return False
    return True
def hc_ok(f):
    pen=f['auth'] is not None and not (f['hard'] is not None and f['hard']<=f['auth']+1e-6) and not f['auth_restates']
    ton=f['fifthbass'] and f['raised4'] and f['after4']!=-1
    ends=bool(f['mb'] or f['brk_in']); goal=f['raised4'] and not f['fifthbass'] and f['level']>=3 and f['stands']
    return f['third'] and not pen and not ton and not f['already'] and (ends or goal or f['len']>=4)
def iac_ok(S,at,key):
    t=nk(key); return bassat(S,at,t)=='at' and c2(S,at,t) and mode_ok(S,at,key) and topkind(S,at,t) in (4,-3) and not fermata_or_rest(S,at) and not S[at][5] and begun(S,at)>=4
def sounded(S,at,root):  # the dominant already sounds through the quarter before
    T=S[at][0]; w=[s for s in S[max(0,at-40):at] if s[0]>=T-1-1e-6 and s[6]]; V=V7(root)
    n={x[1] for s in w for x in s[6]}
    return bool(w) and n<=V and root in n and (root+4 in n or root-2 in n)
def stated(S,at,root,ln):  # the dominant's plain triad, its third with it, in one moment or one quarter
    T=S[at][0]; W=[s for s in S[at:at+60] if s[0]<T+min(2,ln)-1e-6 or s is S[at]]; tri={root,root+4,root+1}
    one=lambda n:root+4 in n and root in n and n<=tri
    if any(one({x[1] for x in s[6]}) for s in W): return True
    return any(one({x[1] for s in W if b<=s[0]-T<b+1 for x in s[6]}) for b in (0,1))
def other_key(S,at,ton,pacs):
    """the last cadence confirmed the key of the dominant, and the fourth degree of the key claimed has not sounded since"""
    c=[a for a,y in pacs if a<at]
    if not c: return False
    a=max(c); return any(x==a and nk(y)==ton+1 for x,y in pacs) and not any(x[1]==ton-1 for s in S[a+1:at] for x in s[6])
def hc_more(S,a,ky,f):
    """the bass moves to the fifth degree here, under a plain triad, in the mode heard, and not from its own root-position dominant"""
    ton=nk(ky); b,_=bass_before(S,a,ton); n=S[a][6]
    moves=(not b or b[-1][2]!=ton+1) and bool(n) and n[0][1]==ton+1 and bool(n[0][2])
    return moves and hmode(S,a,ky) and not (f['fifthbass'] and f['raised4']) and not (f['seventh'] is not None and f['seventh']<1)
def home_heard(S,a,ton,back=8.0):
    """the key claimed is in force: over the two bars before, its own fourth degree sounds, or the raised one doesn't"""
    T=S[a][0]; n={x[1] for s in S[max(0,a-150):a] if s[0]>=T-back for x in s[6]}
    return ton-1 in n or ton+6 not in n
def not_left(S,a,ton):
    """the bass has not left the dominant's chord since its root last sounded"""
    b,_=bass_before(S,a,ton); V=V7(ton+1)
    for x in reversed(b):
        if x[2]==ton+1: return True
        if x[2] not in V: return False
    return False
def in_place(r,a,ton,minor):
    """on a beat, a bar or more after the phrase began, with the home tonic chord heard in the two bars before, and the dominant not itself the tonic of an authentic cadence"""
    S=r['slices']; T=S[a][0]; third=ton-3 if minor else ton+4
    tonic=any({ton,third}<={x[1] for x in s[6]} for s in S[max(0,a-150):a] if s[0]>=T-8)
    arrives=any(x['at']==a and x['kind'] in ('PAC','IAC') and nk(x['key'])==ton+1 for x in r['offers'])
    return S[a][3]>=2 and begun(S,a)>=4 and tonic and not arrives
def final(r):
    """the cadences offered under the conditions: {(slice, kind, key)}"""
    S=r['slices']; out=set()
    for o in r['offers']:
        a,k,ky=o['at'],o['kind'],o['key']
        if k=='PAC' and pac_ok(S,a,ky): out.add((bassidx(S,a,nk(ky)),k,ky))
        elif k=='IAC' and iac_ok(S,a,ky) and not restates(S,a): out.add((a,k,ky))
    p={(a,ky) for a,k,ky in out if k=='PAC'}
    out={x for x in out if not (x[1]=='IAC' and (x[0],x[2]) in p)}
    for o in r['offers']:
        a,k,ky=o['at'],o['kind'],o['key']
        if k=='HC':
            f=hcf(S,a,ky); f['mb']=mbreak(S,a,f['len']); after(r,o,f)
            if hc_ok(f) and hc_more(S,a,ky,f) and home_heard(S,a,nk(ky)) and not not_left(S,a,nk(ky)) and in_place(r,a,nk(ky),ky[0].islower()) and (stated(S,a,nk(ky)+1,f['len']) or NOSTATE) and not sounded(S,a,nk(ky)+1) and not other_key(S,a,nk(ky),p): out.add((a,k,ky))
    return out
def ends(r):
    """the phrase endings: at a cadence, and where the whole texture falls silent or a fermata ends"""
    S=r['slices']; e={a for a,k,y in r['final'] if k!='IAC' and not (k=='PAC' and fermata_or_rest(S,a))}
    for i in range(len(S)):
        if not any(x[2] for x in S[i][6]) : continue
        n=next((j for j in range(i+1,len(S)) if any(x[2] for x in S[j][6])),None)
        if n is None or S[n][5] and (S[n][4]>S[i][4] or any(not s[6] for s in S[i:n])): e.add(i)
    return e
def gap_end(S,i):  # the last onset before a new group begins in the texture
    for j in range(i+1,len(S)):
        if any(x[2] for x in S[j][6]): return S[j][5]
    return True
