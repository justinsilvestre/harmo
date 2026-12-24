exec(open('runs/pool3.py').read())
for r in A.values(): r['final']=final(r); r['fe']=ends(r)
for k in ('PAC','IAC','HC','END'):
    X=[j for j in J if j['kind']==k and ((j['at'] in A[j['p']]['fe']) if k=='END' else (j['at'],k,j['key']) in A[j['p']]['final'])]
    W=[j for j in X if j['v'].count('wrong')==2]; print('##',k,len(X),'places, wrong to both judges',len(W))
    if k!='END' or 1:
        for j in W: print('  ',j['p'][-26:],'bar',A[j['p']]['slices'][j['at']][2]+1,j['key'],'main' if (j['at'],k,j['key']) in A[j['p']]['main'] else 'new','|',j['why'][0][:95])
r=[x for x in A if 'op20-no2-3' in x]; print(r)
for p in r:
    S=A[p]['slices']; a=min(range(len(S)),key=lambda i:abs(S[i][0]-159)); print([x for x in A[p]['final'] if x[0]==a],[(x['kind'],x['key']) for x in A[p]['offers'] if x['at']==a])
