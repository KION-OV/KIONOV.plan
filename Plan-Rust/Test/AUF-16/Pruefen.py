"""Nachrechnung der Kontrollstichprobe aus den Quelldaten ohne CAD-Funktionen."""
from pathlib import Path
import math, json, sqlite3, csv, sys
root=Path(__file__).resolve().parent
pick=sys.argv[1] if len(sys.argv)>1 else (root/"Letzter-Test.txt").read_text(encoding="utf-8").strip()
folder=root/pick
def close(a,b,tol=1e-6): assert math.isclose(a,b,abs_tol=tol,rel_tol=0),(a,b)
def dec(s):return float(s.replace(",","."))
def read(path):return json.loads(path.read_text(encoding="utf8"))
with sqlite3.connect((folder/"Kontrollen.kplan").as_uri()+"?mode=ro",uri=True)as db:
    assert db.execute("pragma integrity_check").fetchone()==("ok",)
    rev=list(db.execute("select number,written,removed from revisions order by number"))
    body=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
    obj={n:json.loads(b)["item"] for n,b in db.execute("select local_id,body from objects")}
assert len(obj)==116 and len(rev)==5 and len(body["inspections"])==2
assert [r[1]for r in rev]==[116,0,0,1,1]
log=body["inspections"]
assert log[0]["part"]["role"]=="detail" and log[1]["part"]["role"]=="fabrication"
assert log[1]["previous"]==log[0]["proof"]
assert len(body["survey"]["observations"])==4
sets={}
for name,role,passed,count,matching in [
    ("Gebaeude","building",False,2,1),("Detail","detail",True,1,1),
    ("Tuer","fabrication",False,1,0),("VorOrt","fabrication",True,1,1),
    ("Versetzt","fabrication",False,1,0),("Ruecknahme","fabrication",True,1,1),
    ("Haus-19","building",True,20,19),("Haus-18","building",False,20,18),
    ("Anschluss-19","detail",True,20,19),("Anschluss-18","detail",False,20,18)
]:
    case=folder/name
    data=read(case/"Pruefstand.json")
    s=data["stand"]
    assert s["part"]["role"]==role and s["part"]["group"]is None
    assert data["uebung"] and bool(data["bestaetigt"])==passed
    with (case/"Messpunkte.csv").open("r",encoding="utf-8-sig",newline="")as f:
        rows={v["Beobachtung"]:v for v in csv.DictReader(f,delimiter=";")}
    assert len(rows)==len(s["rows"])==count
    errs=[]
    ok=0
    limit={"building":20,"detail":5,"fabrication":None}[role]
    for v in s["rows"]:
        a=v["obs"];ref=rows[a["id"]]
        assert None not in ref
        endpoints=v["current"]
        raw=math.dist(*endpoints)*1000
        e=raw-a["measured_mm"]
        close(raw,v["predicted_mm"]);close(e,v["error_mm"])
        close(dec(ref["Differenz_mm"]),e)
        for t,point in zip("AB",endpoints):
            for axis,coord in zip("XYZ",point):close(dec(ref[t+"_"+axis]),coord)
        if "element" in a["segment"]:
            refa=a["segment"]["element"];objid=refa["id"]
            original=obj[objid]
            close(original["a"]["x"],endpoints[0][0])
            close(original["a"]["y"]+(.125 if name=="Versetzt"else 0.),endpoints[0][1])
            moved=any(abs(x-y)>1 for x,y in zip(refa["position"],[c*1e6 for c in (*endpoints[0][:2],*endpoints[1][:2],endpoints[0][2])]))
            assert moved==v["moved"]
        else:
            assert a["segment"]["points"]["metric"]
            assert endpoints==[a["segment"]["points"][k]for k in ("a","b")]
            moved=False
        if limit is None:
            ok+=int(bool(a["verification"]) and a["source"]in("laser","tape") and abs(e)<=a["sigma_mm"] and not moved)
        else:
            ok+=int(abs(e)<=limit+1e-6 and a["sigma_mm"]<=limit and not moved)
        errs.append(abs(e))
    q=sorted(errs)[math.ceil(.95*count)-1]
    close(q,s["count"]["p95"]);close(max(errs),s["count"]["largest"])
    assert ok==s["count"]["matching"]==matching and count==s["count"]["tests"]
    assert (ok==count if limit is None else 100*ok>=95*count)==passed
    if passed:assert s["fingerprint"]==s["last"]["fingerprint"]
    sets[name]={"N":count,"im_ziel":ok,"p95_mm":q,"status":data["status"],"uebung":True}
assert read(folder/"VorOrt/Pruefstand.json")==read(folder/"Ruecknahme/Pruefstand.json")
assert read(folder/"Versetzt/Pruefstand.json")["stand"]["fingerprint"]!=read(folder/"VorOrt/Pruefstand.json")["stand"]["fingerprint"]
(folder/"Gegenrechnung.json").write_text(json.dumps({"revisionen":rev,"messreihen":sets},ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
print(folder.name,rev)
for k,q in sets.items():print(k,q)
