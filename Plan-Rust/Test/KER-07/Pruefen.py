"""Prüft die protokollierten Änderungen ohne einen Aufruf des CAD-Kerns."""
import json, math, sqlite3, sys, re, statistics
from pathlib import Path
root=Path(__file__).resolve().parent
name=sys.argv[1] if len(sys.argv)>1 else (root/"Letzter-Test.txt").read_text(encoding="utf-8").strip()
assert re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*",name)
folder=root/name
data=json.loads((folder/"Schritte.json").read_text(encoding="utf-8"))
home=data["wohnhaus"]
with sqlite3.connect((folder/"Zwei-Geschosse.kplan").as_uri()+"?mode=ro",uri=True)as db:
    assert db.execute("pragma integrity_check").fetchone()==("ok",)
    rev=list(db.execute("select number,written,removed from revisions order by number"))
    chain=list(db.execute("select parent,content,digest from revisions order by number"))
    objects={i:(token,level,json.loads(body)["item"]) for token,level,i,body in db.execute("select token,storey,local_id,body from objects")}
assert len(objects)==116 and rev==[(1,116,0),(2,2,0),(3,2,0),(4,2,0),(5,1,0)],rev
assert all(a[2]==b[0]for a,b in zip(chain,chain[1:]))
assert chain[0][1]==chain[2][1]and chain[1][1]==chain[3][1]and len({c[1] for c in chain})==3
assert len(home["zurueckgewiesen"])==3 and len(set(home["zurueckgewiesen"]))==3
def diff(lev,shift,actual):
    l,r=lev["changes"]
    assert len(l)==len(r)==1 and lev["count"][0]==lev["count"][1]
    assert 0<=l[0]["row"]<lev["count"][0]
    a,b=l[0],r[0]
    assert a["row"]==b["row"] and a["token"]==b["token"]
    p,q=a["part"],b["part"]
    omit=lambda v:{k:t for k,t in v.items()if k not in ("a","b")}
    assert p["kind"]=="window"and omit(p)==omit(q)
    assert p["id"]>0 and p["host"]>0 and p["id"]!=p["host"]
    if actual:
        assert objects[p["id"]]==(a["token"],lev["level"],q)
    if p["id"] in (125,57):
        h=objects[q["host"]][2]
        assert h["kind"]=="wall" and h["id"]==p["host"] and objects[q["host"]][1]==lev["level"]
        dx=h["b"]["x"]-h["a"]["x"];dy=h["b"]["y"]-h["a"]["y"]
        scale=shift/math.hypot(dx,dy)
        delta=(dx*scale,dy*scale)
    else:
        delta=(shift,0.)
    for k in ("a","b"):
        for t,v in zip(("x","y"),delta):
            assert abs(q[k][t]-p[k][t]-v)<1e-8,(q,v)
    return p["id"]
for k,label in enumerate(["auftrag","anderer_entwurf"],1):
    v=home[label]
    assert v["revisionen"]==[0,k] and len(v["aenderungen"])==2
    eg,og=v["aenderungen"]
    assert eg["level"]==1 and og["level"]==2
    assert diff(eg,.125,True)==125
    assert diff(og,.175 if k==1 else -.1,k==2)==57
    if k==2:
        assert og["changes"][0]==home["auftrag"]["aenderungen"][1]["changes"][0]
result={"dateirevisionen":rev,"fenster":[125,57],"konflikte":home["zurueckgewiesen"],"verlauf":[]}
assert len(data["buero"])==2
for run,n,s in zip(data["buero"],[107904,500000],[102,12]):
    assert run["objekte"]==n and len(run["schritte"])==s
    assert run["gehalten"]==min(s,100)
    assert run["werte"]==2*run["gehalten"]
    assert run["vorher_geometrie_bytes"]==run["gehalten"]*run["geschossobjekte"]*run["item_bytes"]
    assert run["jetzt_geometrie_bytes"]==run["werte"]*run["item_bytes"]
    prev=None
    for i,(version,lev)in enumerate(run["schritte"]):
        assert version==[i,i+1] and lev["level"]==0 and lev["count"]==[run["geschossobjekte"]]*2
        assert lev["count"][0]==lev["count"][1] and lev["count"][1]*({107904:8,500000:25}[n])==n
        assert diff(lev,-.125 if i%2 else .125,False)==run["fenster"]
        if prev is not None:assert prev==lev["changes"][0]
        prev=lev["changes"][1]
    assert prev==run["schritte"][0][1]["changes"][0]
    v={k:run[k]for k in ["objekte","fenster","gehalten","werte","vorher_geometrie_bytes","jetzt_geometrie_bytes"]}
    for key in ["einsetzen_ms","zurueck_ms","vor_ms"]:
        values=sorted(run[key])
        assert len(values)==(s if key=="einsetzen_ms"else run["gehalten"])
        assert min(values)>=0 and all(map(math.isfinite,values))
        v[key]={"median":statistics.median(values),"p95":values[math.ceil(.95*len(values))-1]}
    result["verlauf"].append(v)
(folder/"Gegenrechnung.json").write_text(json.dumps(result,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
print(name,json.dumps(result,ensure_ascii=False))
