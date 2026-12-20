"""Integrale, Schnitte und Topologie unabhängig aus OBJ, CSV, SVG und KPLAN prüfen.
Das Verfahren liest die erzeugten Dateien und verwendet keinen CAD-Code.
"""
from pathlib import Path
import math,sys,sqlite3,csv,json,re,xml.etree.ElementTree as ET
here=Path(__file__).resolve().parent
key=sys.argv[1] if len(sys.argv)>1 else (here/"Letzter-Koerper.txt").read_text().strip()
assert re.fullmatch(r"[0-9.]+-(Lokal|Koerper)-\d+",key)
folder=here/key
sys.path.insert(0,str(here.parents[1]/"target"/"scan-qa"))
import numpy as np
pi=math.pi

def close(a,b,t=5e-9):
    assert math.isfinite(a) and abs(a-b)<=t,(a,b,abs(a-b),t)

def analytic(name):
    if name in ("Terrasse","Korrektur","Abdeckung"):
        # Halbkreis rechts, kubische Ausbuchtung unten, Rechtecknische, Schacht
        gross=6*5+pi/2+1-0.6
        hole=pi*(.65 if name=="Terrasse" else .825)**2
        height=.065 if name=="Abdeckung" else .36
        return gross,hole,height,gross-hole
    arc=pi*(.21**2)*.5
    footprint=.42*.43+arc
    bore=pi*.085**2
    # Symmetrisches Profil. Linksdrehung in den lokalen Bildkoordinaten
    # verkürzt den um 120 mm versetzten Innenbogen.
    path={"Ring":1.76*1.5*pi,"Vollring":1.76*2*pi,"Gartenkante":8+(2-.12)*pi/2}[name]
    return footprint,bore,path,(.42-2*.085)*path

def obj(file,z):
    pts=[];faces=[];groups=set()
    for line in file.read_text(encoding="utf-8").splitlines():
        if line.startswith("v "):pts.append(list(map(float,line.split()[1:])))
        elif line.startswith("f "):faces.append(list(map(int,line.split()[1:])))
        elif line.startswith("g "):groups.add(line.split()[1])
    v=np.asarray(pts);idx=np.asarray(faces)-1
    assert idx.min()==0 and idx.max()==len(v)-1
    assert len(np.unique(idx))==len(v)
    # Ungerichtete Kanten müssen genau zweimal mit verschiedenen Vorzeichen auftreten.
    e=np.concatenate([idx[:,[0,1]],idx[:,[1,2]],idx[:,[2,0]]])
    nb=len(v)
    lower=e.min(axis=1);upper=e.max(axis=1)
    ids=lower*nb+upper
    signed=np.sort(ids*2+(e[:,0]<e[:,1]))
    assert len(signed)%2==0 and np.all(signed[::2]%2==0) and np.all(signed[1::2]-signed[::2]==1)
    assert np.all(np.diff(signed)>0)
    assert len(v)-len(signed)//2+len(idx)==0
    assert {"Mantel","Innen_1"}<=groups
    if file.stem=="Vollring":assert groups=={"Mantel","Innen_1"}
    else:assert {"Beginn","Ende"}<=groups
    a,b,c=v[idx].transpose((1,0,2));n=np.cross(b-a,c-a)
    assert np.all(np.linalg.norm(n,axis=1)>0.)
    # Alternatives Volumenintegral nach Gauß. Fluss durch alle Dreiecke
    # des vertikalen Vektorfelds (0,0,z), inklusive negativer Innenflächen.
    volume=math.fsum(n[:,2]*(a[:,2]+b[:,2]+c[:,2])/6.)
    # Schnittintegral unabhängig von den Sollkonturen aus den Dreieckskanten.
    section=0.;pieces=0
    tri=v[idx];below=tri[:,:,2]<z
    for p,normal,mask in zip(tri,n,below):
        if mask[0]==mask[1]==mask[2]:continue
        cuts=[]
        for i,j in [(0,1),(1,2),(2,0)]:
            if mask[i]!=mask[j]:
                t=(z-p[i,2])/(p[j,2]-p[i,2])
                cuts.append((p[i]+t*(p[j]-p[i]))[:2])
        assert len(cuts)==2
        x,y=cuts
        if np.dot(y-x,[-normal[1],normal[0]])<0:x,y=y,x
        section+=.5*(x[0]*y[1]-y[0]*x[1])
        pieces+=1
    assert pieces>=6 and volume>0 and section>0
    return volume,section,len(v),len(idx),float(v[:,2].min()),float(v[:,2].max())

def check(record):
    name=record["datei"]
    d=json.loads((folder/(name+".json")).read_bytes())
    gross,void,path,area=analytic(name)
    exact=(gross-void)*path
    q=d["mengen"]
    for field,t in [("gross",gross*path),("section_area",gross-void),("effective_length",path),("deduction",void*path),("volume",exact)]:
        close(q[field],t)
    close(record["volumen_m3"],exact)
    close(d["schnitt"]["flaeche_m2"],area)
    assert d["einheit"]=="m" and d["bauteil"]["sketch"]==record["querschnitt"]
    assert bool(d["leitweg"])==(name=="Gartenkante")
    assert len(d["schnitt"]["konturen"])==(2 if name in ["Ring","Vollring","Gartenkante"] else 1)
    z=d["schnitt"]["z_projekt_m"]
    volume,section,p,f,z0,z1=obj(folder/(name+".obj"),z)
    assert f==d["ansicht"]["flaechen"] and p==d["ansicht"]["punkte"] and d["ansicht"]["geschlossen"]
    close(q["z0"]+d["geschosshoehe_m"],z0);close(q["z1"]+d["geschosshoehe_m"],z1)
    close(volume,d["ansicht"]["volumen_m3"],2e-8)
    assert abs(volume/exact-1)<.001 and abs(section/area-1)<.0025,(name,volume,exact,section,area)
    assert f>record["grob_dreiecke"] and abs(volume-exact)<abs(record["grob_m3"]-exact)
    with (folder/(name+".csv")).open(encoding="utf-8",newline="")as h:
        rows=list(csv.reader(h,delimiter=";"))
    assert len(rows)==13
    by={k:(float(v.replace(",",".")),u)for k,v,u in rows[1:]}
    for k,target,unit in [("Netto",exact,"m³"),("Brutto",gross*path,"m³"),("Abzug",void*path,"m³"),("Schnitthoehe_Projekt",z,"m"),("Schnittflaeche",area,"m²")]:
        close(by[k][0],target);assert by[k][1]==unit
    svg=ET.parse(folder/(name+".svg")).getroot()
    paths=svg.findall(".//{*}path")
    assert len(paths)==len(d["schnitt"]["konturen"])
    for q in paths:
        path=q.get("d")
        assert " A " in path and "Z" in path and q.get("fill-rule")=="evenodd"
    return dict(volumen=exact,netzdifferenz_prozent=100*(volume/exact-1),schnitt=area,schnittdifferenz_prozent=100*(section/area-1),punkte=p,dreiecke=f)

def database(records,origin):
    with sqlite3.connect((folder/"Gartenhaus.kplan").as_uri()+"?mode=ro",uri=True)as db:
        assert db.execute("pragma integrity_check").fetchone()==("ok",)
        x=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
        rev=list(db.execute("select number,written,removed from revisions order by number"))
        chain=list(db.execute("select content,parent,digest from revisions order by number"))
        assert all(a[2]==b[1]for a,b in zip(chain,chain[1:]))
        assert len(set(q[0]for q in chain))==6 and rev==[(1,116,0)]+[(k,0,0)for k in range(2,7)],rev
        assert len(x["solids"])==4 and len(x["sketches"])==4
        for name in ("Korrektur","Ring","Gartenkante","Abdeckung"):
            q=records[name]
            b=json.loads((folder/(name+".json")).read_bytes())
            assert x["solids"][q["id"]]==b["bauteil"]
            assert x["sketches"][q["querschnitt"]]==b["profil"]
            if q["leitweg"]:assert x["sketches"][q["leitweg"]]==b["leitweg"]
        assert records["Terrasse"]["id"]==records["Korrektur"]["id"]!=records["Abdeckung"]["id"]
        assert records["Korrektur"]["querschnitt"]==records["Abdeckung"]["querschnitt"]
        assert records["Ring"]["id"]==records["Vollring"]["id"]
        b=x["solids"][records["Korrektur"]["id"]]
        assert b["origin"]==origin
        close(origin["request"]["motion"]["height"],.32)
        close(b["form"]["motion"]["height"],.36)
        close(b["form"]["base"],-.08)
        assert bool(origin["model"])==("-Lokal-" in key)
        return rev

def main():
    report=json.loads((folder/"Pruefung.json").read_bytes())
    records={q["datei"]:q for q in report["modelle"]}
    assert len(records)==6 and report["hand_gleich"]
    assert len(report["folgen"])==2 and len(report["sperren"])==2
    out={name:check(v)for name,v in records.items()}
    for k,q in out.items():print(k,*[round(x,7)for x in q.values()])
    out["Revisionen"]=database(records,report["vorschlag"])
    close(out["Terrasse"]["volumen"]-out["Korrektur"]["volumen"],pi*(.825**2-.65**2)*.36)
    print("Gegenprobe",key,report["projekt"],report["zeit_s"],report["vorschlag"]["model"])
    (folder/"Gegenprobe.json").write_text(json.dumps(out,ensure_ascii=False,indent=2),encoding="utf-8")
if __name__=="__main__":main()
