"""Unabhängige Prüfung der CAD-Ausgabe mit der Python-Standardbibliothek.

Eine Stammfunktion der positiven linearen Höhe über einem Rechteck liefert
die Mengen direkt aus den Sollhöhen. Kein Geländenetz und kein Rust-Code.
"""
from pathlib import Path
import math
import csv
import json
import re
import sqlite3
import sys
import xml.etree.ElementTree as ET

base=Path(__file__).resolve().parent
key=sys.argv[1] if len(sys.argv)>1 else (base/"Letzter.txt").read_text().strip()
assert re.fullmatch(r"[0-9.]+-Keil-[0-9]{2,3}",key)
folder=base/key
def near(x,y,tol=2.e-8):
    assert math.isfinite(x)and abs(x-y)<=tol,(x,y,abs(x-y),tol)
def read(p):
    return json.loads(p.read_bytes())
def number(s):
    return float(s.replace(",","."))
def integral(x,y,w,h,dx,dy,c,power):
    # ∫∫ max(0, c + dx·X + dy·Y)^power, einschließlich Höhendifferenz null
    c+=dx*x+dy*y
    def positive(z,p):
        return z**p if z>0 else 0.
    if abs(dx)<1.e-14:
        if abs(dy)<1.e-14:return w*h*positive(c,power)
        return w*(positive(c+dy*h,power+1)-positive(c,power+1))/(dy*(power+1))
    if abs(dy)<1.e-14:return h*(positive(c+dx*w,power+1)-positive(c,power+1))/(dx*(power+1))
    total=math.fsum(sa*sb*positive(c+dx*i+dy*j,power+2)for i,sa in ((0,-1),(w,1))for j,sb in ((0,-1),(h,1)))
    return total/(dx*dy*(power+1)*(power+2))
def ref(bounds,ground,target):
    left,top,w,h=bounds
    coeff=tuple(v-u for u,v in zip(ground,target))
    values={}
    for s,k in ((1,"fill"),(-1,"cut")):
        for i in [1,0]:
            values[k+("_area" if i==0 else "")]=integral(*bounds,*(s*a for a in coeff),i)
    values["common"]=w*h
    return values
def definition(name):
    if name=="Hofwiese":
        # Der Höhenzuschlag beträgt am Bruch Y=3 genau 330 mm.
        times=[(-4,0),(3,.33),(11,0),(16,0)]
        result={}
        for (u,m),(v,n)in zip(times,times[1:]):
            slope=(n-m)/(v-u)
            part=ref((-6,u,24,v-u),(-.04,-.045+slope,129+m-u*slope),(.007,-.01,128.55))
            for k,val in part.items():result[k]=result.get(k,0)+val
        def z(x,y):
            boost=0 if y>11 else .33*(y+4)/7 if y<=3 else .33*(11-y)/8
            return 129-.04*x-.045*y+boost
        return result,z,lambda x,y:128.55+.007*x-.01*y,(0,0)
    targets={"Keil":(0,0,129),"Teilflaeche":(0,0,129),"Ausgleich":(.02,-.01,128.92),"Korrektur":(.02,-.01,129.045)}
    a,b,c=targets[name];partial=name=="Teilflaeche"
    return ref((8,0,4,6) if partial else (0,0,12,8),(.25,0,127.5),(a,b,c)),lambda x,y:127.5+.25*x,lambda x,y:a*x+b*y+c,((72,48)if partial else(0,0))
def contents(f,fn):
    t=f.read_text(encoding="utf-8-sig").splitlines()
    points={};bounds=[];breaks=[]
    for line in t:
        row=line.split(";")
        if row[0]=="P":
            _,name,x,y,z=row
            assert name not in points
            x,y,z=map(float,(x,y,z))
            near(z,fn(x,y))
            points[name]=(x,y)
        elif row[0]=="B":breaks.append(row[1:])
        elif row[0]=="G":bounds=[points[n]for n in row[1:]]
    return bounds,breaks,len(points)
def polygon(q):
    return abs(math.fsum(a*d-b*c for (a,b),(c,d)in zip(q,q[1:]+q[:1])))*.5
def check(name):
    where=folder/name
    data=read(where/"Erdarbeiten.json")
    want,prior,after,gaps=definition(name)
    ext,br,points=contents(where/"Bestand.csv",prior)
    ext2,_,n=contents(where/"Planung.csv",after)
    assert (len(br),points,n)==((3,16,16)if name=="Hofwiese"else(0,4,4))
    t=data["berechnung"]["totals"]
    assert t==data["parameter"]["totals"]
    for k,v in want.items():near(t[k],v)
    near(t["outside_before"],gaps[0]);near(t["outside_after"],gaps[1])
    near(t["surplus"],want["cut"]-want["fill"])
    near(polygon(ext),want["common"]+gaps[0]);near(polygon(ext2),want["common"]+gaps[1])
    pieces=data["berechnung"]["pieces"]
    groups={}
    with (where/"Erdarbeiten.csv").open("r",encoding="utf-8",newline="")as f:
        rows=list(csv.DictReader(f,delimiter=";"))
    for v in rows:groups.setdefault(int(v["Feld"]),[]).append(v)
    assert len(groups)==len(pieces)
    sums={"Abtrag":0,"Auftrag":0,"Unverändert":0}
    for i,chunk in groups.items():
        p=pieces[i-1]
        assert len(chunk)==len(p["rim"])
        assert all(not row["Menge_m3"]and not row["Flaeche_m2"]for row in chunk[1:])
        first=chunk[0]
        area=number(first["Flaeche_m2"]);value=number(first["Menge_m3"])
        kind=first["Art"]
        sums[kind]+=value
        near(p["volume"],value);near(p["area"],area)
        q=[]
        for j,r in enumerate(chunk):
            assert (int(r["Bestand"]),int(r["Planung"]),int(r["Punkt"]))==(1+p["origin"],1+p["target"],1+j)
            x,y,z,h,dz=map(number,(r[k]for k in ["X_m","Y_m","Z_Bestand_m","Z_Planung_m","Delta_m"]))
            near(z,prior(x,y));near(h,after(x,y));near(dz,h-z)
            if kind=="Abtrag":assert dz<=1.e-8
            if kind=="Auftrag":assert dz>=-1.e-8
            near(p["rim"][j]["at"]["x"],x);near(p["rim"][j]["at"]["y"],y)
            q.append((x,y))
        near(area,polygon(q))
    near(sums["Abtrag"],want["cut"]);near(sums["Auftrag"],want["fill"])
    svg=ET.parse(where/"Erdarbeiten.svg")
    labels=[x for x in svg.iter() if x.tag.endswith("}polygon") and "data-kind"in x.attrib]
    bounds=ext+ext2
    x,y=zip(*bounds)
    scale=min(1000/(max(x)-min(x)),492/(max(y)-min(y)))
    assert len(labels)==len(pieces)
    for i,path in enumerate(labels):
        assert path.get("id")==f"F{i+1}"
        pts=[tuple(map(float,v.split(",")))for v in path.get("points").split()]
        near(polygon(pts)/scale**2,pieces[i]["area"],2.e-7)
        near(float(path.get("data-volume")),pieces[i]["volume"])
    lines=[x for x in svg.iter()if x.get("class")=="contour"]
    assert lines
    unique=set()
    for path in lines:
        xy=list(map(float,re.findall(r"-?\d+(?:\.\d+)?",path.get("d"))))
        a,b,c,d=xy
        pair=tuple(sorted(((a,b),(c,d))))
        assert pair not in unique
        unique.add(pair)
        for u,v in pair:
            measured=prior((u-560)/scale+(min(x)+max(x))/2,(v-412)/scale+(min(y)+max(y))/2)
            near(measured,round(measured*2)/2,1.e-7)
    return {"Felder":len(pieces),"Hoehenlinien":len(unique),"Flaeche":t["common"],"Abtrag":t["cut"],"Auftrag":t["fill"],"Saldo":t["surplus"],"Ohne_Vergleich":gaps,"Fehler_max":max(abs(t[k]-v)for k,v in want.items())}
def project(name,expected):
    with sqlite3.connect((folder/name).as_uri()+"?mode=ro",uri=True)as db:
        assert db.execute("pragma integrity_check").fetchone()==("ok",)
        x=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]["site"]
        rev=list(db.execute("select number,written,removed from revisions order by number"))
        chain=list(db.execute("select content,parent,digest from revisions order by number"))
        assert all(a[2]==b[1] for a,b in zip(chain,chain[1:]))
        m=read(folder/expected/"Erdarbeiten.json")
        assert x["work"]==m["parameter"] and x["land"]==m["bestand"]
        assert x["work"]["design_3d"] and x["datum"]==129
        if expected=="Korrektur":
            assert len(chain)==5 and chain[0][0]==chain[2][0]
            assert rev==[(1,116,0)]+[(k,0,0)for k in range(2,6)],rev
            near(x["work"]["origin"]["request"]["z"],128.92)
            near(x["work"]["design"]["plane"]["z"],129.045)
        return rev
def main():
    report=read(folder/"Pruefung.json")
    assert "Ränder" in report["teilflaeche"]
    out={name:check(name)for name in("Keil","Teilflaeche","Ausgleich","Korrektur","Hofwiese")}
    out["Revisionen"]=project("Baugrund.kplan","Korrektur")
    project("Hofwiese.kplan","Hofwiese")
    (folder/"Gegenprobe.json").write_text(json.dumps(out,ensure_ascii=False,indent=2),encoding="utf-8")
    print(folder.name,json.dumps(out,ensure_ascii=False))
if __name__=="__main__":main()
