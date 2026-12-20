"""Nachrechnung der synthetischen Belegketten und Wandflächen, ohne CAD-Bibliothek."""
from pathlib import Path
import math, json, sqlite3, hashlib, csv, sys
root = Path(__file__).resolve().parent
pick = sys.argv[1] if len(sys.argv)>1 else (root/"Letzter-Test.txt").read_text(encoding="utf-8").strip()
folder = root/pick

def csv_rows(file):
    with file.open("r", encoding="utf-8-sig", newline="") as src:
        return list(csv.DictReader(src, delimiter=";"))

def proof(info):
    ids, tail = {}, ""
    for n, x in enumerate(info,1):
        field=x["basis"]["field"]
        key=(x["basis"]["subject"]["key"],field)
        assert x["seq"]==n and x["prior"]==ids.get(key), (key,x)
        data=[1,n,x["prior"],x["basis"],x["action"],x["note"],tail]
        tail=hashlib.sha256(json.dumps(data,ensure_ascii=False,sort_keys=True,separators=(",",":")).encode()).hexdigest()
        assert tail==x["digest"],(key,x,tail)
        ids[key]=n
    return tail

def project(name):
    with sqlite3.connect((folder/name).as_uri()+"?mode=ro",uri=True)as db:
        assert db.execute("pragma integrity_check").fetchone()==("ok",)
        rev=list(db.execute("select number,content,written,removed from revisions order by number"))
        body=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
        obj={n:json.loads(b)["item"] for n,b in db.execute("select local_id,body from objects")}
        assert len(obj)==116
        proof(body["sources"])
        return rev,body,obj

def length(x):
    return math.hypot(x["b"]["x"]-x["a"]["x"],x["b"]["y"]-x["a"]["y"])

def report(name,nr):
    key=folder/name
    data=json.loads((key/"Belege.json").read_bytes())
    short=csv_rows(key/"Eigenschaften.csv")
    log=csv_rows(key/"Verlauf.csv")
    assert len(data["werte"])==len(short)
    assert len(data["verlauf"])==len(log)
    assert all(int(x["Nr"])==nr and x["Kennung"]==data["bauteil"]["key"] for x in short)
    assert all(x["subject"]==data["bauteil"] for x in data["werte"])
    assert [x["Prüfsumme"] for x in log]==[x["digest"] for x in data["verlauf"]]
    return ({x["field"]:x for x in data["werte"]},{x["Eigenschaft"]:x for x in short},data["verlauf"])

rev,b,obj=project("Quellen.kplan")
log=folder/"Feldbuch.csv"
if log.exists():
    with log.open("r",encoding="utf-8-sig",newline="")as handle:
        m={row["Beobachtung"]:row for row in csv.DictReader(handle,delimiter=";")}
    assert m["WH-122"]["Status"]=="Zum Anpassen verwendet" and abs(float(m["WH-122"]["Differenz_mm"].replace(",",".")))<1e-6
    assert m["WH-121"]["Status"]=="Im Zielbereich" and m["WH-127"]["Status"]=="Vor Ort prüfen"
print("Version",pick,"Vorgänge",len(rev))
assert [r[0]for r in rev]==list(range(1,7))
assert rev[2][1]==rev[4][1] and rev[3][1]==rev[5][1] and rev[2][1]!=rev[3][1]
assert [r[2] for r in rev][:3]==[116,0,0] and rev[3][2]==rev[4][2]==rev[5][2]>0
assert all(not r[3] for r in rev)
first,old,_=report("Ausgang",122)
win,ws,_=report("Fenster",125)
same,check,entries=report("Befund",122)
new,last,chain=report("Angepasst",122)
assert same==first and same!=new
assert chain==b["sources"] and chain[:-1]==entries
assert [x["prior"] for x in chain]==[None,1,None,2,4,None]
assert [x["action"] for x in entries]==["unknown","confirm","unknown","reject","confirm"]
assert check["Tragschicht"]["Herkunft"]=="Manuell bestätigt"
assert check["Dämmstoff"]["Herkunft"]=="Ungeklärt"
assert last["Tragschicht"]["Herkunft"]=="Ungeklärt" and last["Tragschicht"]["Veraltet"]=="Ja"
assert last["Länge"]["Herkunft"]=="Gemessen" and last["Länge"]["Veraltet"]=="Nein"
o=next(o for o in b["survey"]["observations"] if o["id"]=="WH-122")
assert o==first["length"]["observation"]==new["length"]["observation"]
assert o["sigma_mm"]==2 and o["measured_mm"]==5973 and o["segment"]["element"]["initial_mm"]==6000
assert first["length"]["value"]==dict(size=6000000)
assert old["Länge"]["Herkunft"]=="Gemessen" and "+27 mm" in old["Länge"]["Prüfhinweis"]
assert chain[-1]["action"]["adopt"]["before"]==first["length"]
assert chain[-1]["basis"]==new["length"]
assert math.isclose(length(obj[122]),5.973,abs_tol=1e-8)
assert new["length"]["location"]==[round(z*1e6)for z in [obj[122]["a"]["x"],obj[122]["a"]["y"],obj[122]["b"]["x"],obj[122]["b"]["y"],obj[122]["sill"]]]
assert first["length"]["location"]!=new["length"]["location"]
wall=obj[122]
cuts={n:x for n,x in obj.items() if x["kind"] in ("door","window")and x["host"]==122}
assert 125 in cuts and {c["item"]["id"]for c in new["net"]["value"]["area"]["cuts"]}==set(cuts)
area=length(wall)*wall["height"]-sum(length(i)*i["height"] for i in cuts.values())
for s,expected in [(last["Nettofläche"],area),(old["Nettofläche"],area+.027*wall["height"]),(ws["Öffnungsfläche"],length(obj[125])*obj[125]["height"])]:
    assert s["Herkunft"]=="Geometrisch abgeleitet"
    assert abs(float(s["Plan"].split()[0].replace(",","."))-expected)<.00001
_,agent,items=project("Testantwort.kplan")
a,read,answers=report("Testantwort",122)
assert answers==agent["sources"]
proposal={x["basis"]["field"]:x["action"]["agent"] for x in answers}
assert proposal["core_size"]["suggested"]==dict(size=185000)
assert a["core_size"]["value"]==dict(size=175000)and agent["walls"]["122"]["core"]==175
assert proposal["fibre_size"]["suggested"]==dict(size=195000)
assert a["fibre_size"]["value"]==dict(size=205000)and agent["walls"]["122"]["insulation"]==205
assert proposal["core"]["suggested"]=={"material":"clt"}
assert {field for field,s in proposal.items() if s["user_changed"]}=={"core_size","fibre_size"}
assert all(q["origin"]==a["core"]["subject"] and not q["shared"] and "Synthetische Antwort"in q["reason"] for q in proposal.values())
assert read["Kerndicke"]["Herkunft"]=="KI-Vorschlag"
summary={"ausgang_mm":6000,"messung_mm":5973,"sigma_mm":2,"neue_laenge_mm":round(1000*length(obj[122]),6),"oeffnungen":sorted(cuts),"wand_netto_m2":round(area,6),"aenderung_m2":round(-.027*wall["height"],6),"revisionen":len(rev),"geschrieben":[x[2]for x in rev],"belege":len(chain),"belegkette":proof(chain),"eigenschaften_testantwort":sorted(proposal),"korrekturen":["core_size","fibre_size"],"echte_modellabfrage":False}
(folder/"Gegenrechnung.json").write_text(json.dumps(summary,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
print(json.dumps(summary,ensure_ascii=False))
