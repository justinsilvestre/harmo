# the places judged wrong under the two old conditions, one by one, under the new ones
import sys; sys.path.insert(0,'runs'); from feat2 import *
P=load(); 
for r in P.values(): r['final']=final(r)
for p,t,k in (('k545-2',99,'g'),('op002-no2-1',563,'C'),('k284-3',462,'D'),('k282-2',55.5,'Bb'),('k331-3',238,'D'),('k310-2',103,'C'),('k283-2',56,'G'),('jungling',6.5,'Bb'),('op34',393,'F'),('k279-3',8.5,'C'),('k331-1',258,'A'),('op053-1',936,'C'),('k284-3',542,'D'),('k331-3',95,'a')):
    r=next((x for n,x in P.items() if n.endswith(p) or p in n),None)
    if not r: print(p,'not in dev'); continue
    S=r['slices']; a=min(range(len(S)),key=lambda i:abs(S[i][0]-t)); T=nk(k)
    b,_=bass_before(S,a,T); now=sorted({x[1:] for x in r['final'] if x[0]==a})
    print(p,'bar',S[a][2]+1,t,k,'offered by the every-history engine:',(a,'PAC',k) in r['new'],'| bass 5-1:',c1(S,a,T),'tonic bass:',c2(S,a,T),'mode:',mode_ok(S,a,k),'top:',topkind(S,a,T),'| bass',[q[2]-T for q in b[-4:]],'| now',now)
