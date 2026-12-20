"""Unabhängige Kontrolle der Achsflächen, Öffnungen und Schichtmengen am synthetischen Testprojekt."""
from pathlib import Path
import math, json, sqlite3, csv, sys, decimal
root=Path(__file__).resolve().parent
pick=sys.argv[1] if len(sys.argv)>1 else (root/"Letzter-Test.txt").read_text(encoding="utf-8").strip()
folder=root/pick

def length(x):
    return math.hypot(x["b"]["x"]-x["a"]["x"],x["b"]["y"]-x["a"]["y"])

def load_csv(path):
    with path.open(encoding="utf-8-sig",newline="")as f:
        return list(csv.DictReader(f,delimiter=";"))

def close(a,b,tol=1e-8):
    assert math.isclose(a,b,abs_tol=tol,rel_tol=0),(a,b)

def as_float(n):
    return float(n.replace(",","."))

def check_state(s):
    geo=s["shape"]
    w=geo["wall"]
    gross=length(w)*w["height"]
    deduct=sum(length(o["item"])*o["item"]["height"] for o in geo["holes"])
    close(s["gross"],gross);close(s["deductions"],deduct);close(s["net"],gross-deduct)
    for o in geo["holes"]:
        i=o["item"]
        assert i["host"]==w["id"]
        along=sorted(math.dist([w["a"]["x"],w["a"]["y"]],[pt["x"],pt["y"]]) for pt in (i["a"],i["b"]))
        for x,y in zip(along,o["range"]):close(x,y)
    for q in s["prices"]:
        rate=q["rate"]
        if q["opening"]:
            amount=1.
        else:
            amount=q["volume"]
            close(q["area"]*q["mm"]/1000.,q["volume"])
            if not q["edge"]:
                amount+=sum(length(o["item"])*o["item"]["height"] for o in geo["holes"]
                    if length(o["item"])*o["item"]["height"]<=rate["threshold"])*q["mm"]/1000.
        close(amount,q["billed"])
        if rate["unit"] is None:assert q["charge"] is None
        else:
            rounded=decimal.Decimal(str(amount*rate["unit"])).quantize(decimal.Decimal("0.01"),rounding=decimal.ROUND_HALF_UP)
            close(q["charge"],float(rounded))
    if w["id"]==122:
        # Achse 6 m, rechtswinklige Außenecken, gleiche Querschnitte der beiden
        # Nachbarn. Kern ohne Laibung. Die Längen an den Kernrändern ergeben
        # sich aus den entsprechenden Rändern der beiden Nachbarn.
        core=next(q for q in s["prices"]if q["label"]=="Mauerwerk")
        side_left=side_right=0.32/2-0.010-0.12
        inside=0.32/2-0.015
        average=(6+side_left+side_right+6-2*inside)*.5
        close(core["volume"],(average*3-deduct)*0.175,2e-7)
        assert any(v["id"]==125 and v["direct"] for v in s["drawings"])
        assert [v["nr"] for v in s["drawings"]]==["A-01","A-01","A-03"]

with sqlite3.connect((folder/"Wandvergleich.kplan").as_uri()+"?mode=ro",uri=True)as db:
    assert db.execute("pragma integrity_check").fetchone()==("ok",)
    rev=list(db.execute("select number,written,removed from revisions order by number"))
    body=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
    obj={n:json.loads(b)["item"] for n,b in db.execute("select local_id,body from objects")}
assert len(obj)==118 and len(rev)==5 and len(body["results"])==40
assert [r[1] for r in rev]==[118,1,1,2,0],rev
results={}
cases={"Ausgang":None,"Vorschlag":[122],"Verschoben":[122],"Breiter":[122],"Dicker":[121,122,123],"Preise":[],"Ergebnis":[]}
before=None
for name,affected in cases.items():
    path=folder/name
    with (path/"Vergleich.json").open(encoding="utf8")as f:data=json.load(f)
    walls={r["current"]["shape"]["wall"]["id"]:r for r in data["rows"]}
    assert len(walls)==40
    current=walls[122]["current"]
    if name=="Ausgang":
        before=walls[9111]["current"]
        assert (before["at"]["group"][1]).endswith("Gartenhaus")
    else:
        assert walls[9111]["current"]==before
        assert walls[9111]["prior"]["data"]==before
    rebuilt=sorted(k for k,r in walls.items() if r["calculated"])
    assert rebuilt==(affected if affected is not None else sorted(walls)),(name,rebuilt)
    assert sorted(k for k,r in walls.items() if r["repriced"])==([122]if name=="Preise"else [])
    for r in walls.values():
        s=r["current"];check_state(s)
        if name=="Ergebnis":
            assert s==body["results"][s["wall"]]["data"]==r["prior"]["data"]
            assert s["shape"]["wall"]==obj[s["shape"]["wall"]["id"]]
    if name=="Vorschlag":agent=data
    if name=="Verschoben":assert agent==data
    v=walls[122]
    if name in ("Vorschlag","Verschoben"):
        assert not v["change"]["net"] and v["change"]["documents"] and v["change"]["openings"]==[125]
    if name=="Breiter":
        assert v["change"]["net"]and v["change"]["material"]
    if name=="Preise":
        assert v["change"]["cost"]and not v["change"]["documents"]
    net=current["net"];opening=current["shape"]["holes"][0]
    close(opening["range"][0],.8 if name=="Ausgang"else .925)
    close(net,13.576 if name in ("Ausgang","Vorschlag","Verschoben")else 13.26)
    csvw=[r for r in load_csv(path/"Wandflaechen.csv")if r["Stand"]=="Heute"]
    assert len(csvw)==40
    for q in csvw:close(as_float(q["Netto_m2"]),walls[int(q["Wand"])]["current"]["net"])
    csvp=[r for r in load_csv(path/"Positionen.csv")if r["Stand"]=="Heute"]
    assert len(csvp)==sum(len(r["current"]["prices"]) for r in walls.values())
    co=[r for r in load_csv(path/"Oeffnungen.csv")if r["Stand"]=="Heute"]
    assert len(co)==39
    for q in co:
        hole=next(o for o in walls[int(q["Wand"])]["current"]["shape"]["holes"] if o["item"]["id"]==int(q["Öffnung"]))
        close(as_float(q["Links_m"]),hole["range"][0]);close(as_float(q["Rechts_m"]),hole["range"][1])
    results[name]={"neu":len(rebuilt),"wiederverwendet":40-len(rebuilt),"netto_122":net,"laibung_125":opening["range"],"kosten_kern":next(q["charge"] for q in current["prices"]if q["label"]=="Mauerwerk")}
(folder/"Gegenrechnung.json").write_text(json.dumps({"revisionen":rev,"faelle":results},ensure_ascii=False,indent=2)+"\n",encoding="utf8")
print(folder.name,rev)
for name,q in results.items():print(name,q)
