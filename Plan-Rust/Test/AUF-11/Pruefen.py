"""Unabhängige Flächenanpassung und geometrische Prüfung am Zweiflächenversuch."""
from pathlib import Path
import sys, csv, json, hashlib, re
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parents[1]/"target"/"scan-qa"))
import numpy as np
name=sys.argv[1] if len(sys.argv)>1 else "0.9.7"
assert re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*",name)
folder=here/name
raw=(folder/"Eckraum.ply").read_bytes()
sha=hashlib.sha256(raw).hexdigest()
head,b=raw.split(b"end_header\n",1)
order=[(n.split()[2].decode(),"<f8" if b"double" in n else "u1") for n in head.splitlines() if n.startswith(b"property")]
a=np.frombuffer(b,dtype=np.dtype(order))
assert len(a)==int(re.search(rb"element vertex (\d+)",head)[1])
q=np.stack([a[s] for s in ("x","y","z")],axis=1)
read=lambda f:json.loads(f.read_text(encoding="utf-8-sig"))
def value(seq):return np.array(seq,float)
def report(label):
    files=folder/label
    survey=read(files/"Flaechen.json")
    assert survey["quelle"]["hash"]==sha and survey["quelle"]["points"]==len(a)==survey["ausgewertet"]
    assert abs(survey["toleranz_m"]-.008)<1e-8
    mapped=np.zeros(len(q),int)
    results={}
    for entry in survey["flaechen"]:
        f=entry["messung"]
        ix=np.array(f["rows"])-1
        assert np.all(mapped[ix]==0) and np.all(ix[1:]>ix[:-1])
        mapped[ix]=entry["nr"]
        pts=q[ix]
        o=pts.mean(axis=0)
        _,singular,vt=np.linalg.svd(pts-o,full_matrices=False)
        normal=vt[-1]
        assert abs(normal@f["normal"])>1.-1e-9 and np.linalg.norm(o-f["origin"])<1e-7
        errors=np.abs((pts-o)@normal)
        assert np.max(errors)<=f["tolerance"]+1e-7
        rms=float(np.sqrt((errors**2).mean()))
        p95=float(np.percentile(errors,95,method="inverted_cdf"))
        assert abs(rms-f["rms"])<1e-7 and abs(p95-f["p95"])<1e-7
        angle=float(np.degrees(np.arccos(min(abs(normal[2]),1))))
        support=f["support"]
        uv=(pts-o)@value([f["u"],f["v"]]).T
        assert np.max(abs(uv.min(axis=0)-f["min"]))<1e-7
        assert np.max(abs(uv.max(axis=0)-f["max"]))<1e-7
        assert sum(support["counts"])==len(pts)
        span=np.ptp(uv,axis=0)
        if angle<35:
            key="boden"
            assert angle<.05
        elif angle>89.5:
            key="zweite_wand"
            assert angle>89.95 and abs(span[0]-4.)<.08
        else:
            key="geneigte_wand"
            assert abs(angle-np.degrees(np.arctan(1/.024)))<.03 and abs(span[0]-6.)<.08
            hole=value([1.25+2.35,2.50+.024*1.6,-.16+1.6])
            u,v=((hole-o)@value([f["u"],f["v"]]).T-f["min"])/span
            assert 0<u<1 and 0<v<1
            index=int(v*support["rows"])*support["columns"]+int(u*support["columns"])
            assert support["counts"][index]==0
        assert rms<.002 and key not in results
        results[key]={"nr":entry["nr"],"n":len(pts),"neigung":angle,"groesse":span.tolist(),"rms_mm":1000*rms,"p95_mm":p95*1000}
    with (files/"Messwerte.csv").open("r",encoding="utf-8-sig") as src:
        lines=list(csv.DictReader(src,delimiter=";"))
    assert len(lines)==len(q)
    listed=np.array([int(r["Quellnummer"]) for r in lines])-1
    assert (listed==np.arange(len(q))).all()
    assert np.array_equal(q,value([[r[i] for i in ("X_m","Y_m","Z_m")] for r in lines]))
    assert set(r["Quelle_SHA256"] for r in lines)=={sha}
    assert [int(r["Flaeche"] or 0) for r in lines]==mapped.tolist()
    if "eckpunkte" in survey:
        with open(files/"Eckpunkte.csv",encoding="utf-8",newline="") as src:
            records=list(csv.DictReader(src,delimiter=";"))
        corners=survey["eckpunkte"]
        assert len(corners)==int(label=="Automatik") and len(records)==3*len(corners)
        if corners:
            p=corners[0]
            fs=[next(row["messung"] for row in survey["flaechen"] if row["nr"]==j) for j in p["faces"]]
            normals=np.array([row["normal"] for row in fs])
            origins=np.array([row["origin"] for row in fs])
            point=np.linalg.solve(normals,np.sum(normals*origins,axis=1))
            assert np.linalg.norm(point-p["xyz"])<1e-8 and np.linalg.norm(point-[1.25,2.5,-.16])<.00015
            for k,f in enumerate(fs):
                ix=np.array(f["rows"])-1
                dist=np.linalg.norm(q[ix]-point,axis=1)
                assert p["nearest"][k]==ix[dist.argmin()]+1==int(records[k]["Naechste_Quellnummer"])
                assert abs(p["distances"][k]-dist.min())<1.e-8 and dist.min()<.09
            assert .035<max(p["vertical"])<.042
            results["abgeleitet"]=p
    wall=results["geneigte_wand"]
    if label=="Manuell":
        assert len(results)==1 and len(survey["ausgangspunkte"])==3
        assert all(mapped[i-1]==wall["nr"] for i in survey["ausgangspunkte"])
    else:
        if label=="Auswahl":assert "boden" not in results and len(results)==2 and survey["ausgeschlossen"]==[1]
        if label=="Automatik":assert set(results)-{"abgeleitet"}=={"geneigte_wand","zweite_wand","boden"} and np.count_nonzero(mapped==0)>=1200
        second=results["zweite_wand"]
        line=next(e["schnitt"] for e in survey["schnittkanten"] if {e["a"],e["b"]}=={wall["nr"],second["nr"]})
        length=float(np.linalg.norm(value(line["start"])-line["end"]))
        assert abs(length-2.8)<.13 and abs(line["angle"]-103.)<0.2
        for pt in value([line["start"],line["end"]]):
            x,y,z=pt-[1.25,2.50,-.16]
            assert abs(y-z*.024)<.00015 and abs(x-y/np.tan(np.deg2rad(103)))<.00015
        results["ecke"]={"laenge_m":length,"winkel":line["angle"]}
    return results
data={i:report(i) for i in ("Automatik","Manuell","Auswahl")}
auto=data["Automatik"]["geneigte_wand"]
manual=data["Manuell"]["geneigte_wand"]
assert abs(auto["neigung"]-manual["neigung"])<.05
out={"punkte":len(a),"sha256":sha,"vergleich":data}
(folder/"Gegenprobe.json").write_text(json.dumps(out,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")
print(json.dumps({"punkte":len(a),"automatik":auto,"manuell":manual,"ecke":data["Automatik"]["ecke"]}))
