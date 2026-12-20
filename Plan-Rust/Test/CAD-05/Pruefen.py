"""Prüft die Modellparameter, SQLite-Stände und Kurvendaten außerhalb von KIONOV.plan."""
from collections import Counter
import json,math,re,sqlite3,sys
from pathlib import Path
import xml.etree.ElementTree as ET
root=Path(__file__).resolve().parent
def read(p):
    return json.loads(p.read_text(encoding="utf-8-sig"))
def xy(p):
    return complex(p["x"],p["y"])
def check(x,y,tol=1.e-10):
    assert abs(x-y)<=tol,(x,y,abs(x-y),tol)
def polygon(path,n=16384):
    a=xy(path["start"])
    yield a
    for edge in path["edges"]:
        d=xy(edge["end"]);kind=edge["kind"]
        if kind=="arc":
            w=xy(edge["through"])
            # Kreis aus den Mittelsenkrechten in einem um die Sehne gedrehten System
            u=(w-a)/(d-a)
            assert abs(u.imag)>1.e-11
            center=a+(d-a)*complex(.5,(abs(u)**2-u.real)/(2*u.imag))
            r=abs(d-center)
            alpha=lambda q:math.atan2((q-center).imag,(q-center).real)
            start=alpha(a);theta=(alpha(d)-start)%math.tau
            if (alpha(w)-start)%math.tau>theta:theta-=math.tau
            for i in range(1,n):
                t=start+theta*i/n
                yield center+r*complex(math.cos(t),math.sin(t))
        elif kind=="cubic":
            b=xy(edge["first"]);c=xy(edge["last"])
            for i in range(1,n):
                t=i/n;s=1.-t
                yield s**3*a+3*s*s*t*b+3*s*t*t*c+t**3*d
        else:assert kind=="line"
        yield d
        a=d
    assert a==xy(path["start"])
def measure(path):
    pts=list(polygon(path))
    cross=[(a.conjugate()*b).imag for a,b in zip(pts,pts[1:])]
    signed=math.fsum(cross)*.5
    center=sum((a+b)*v for a,b,v in zip(pts,pts[1:],cross))/(6*signed)
    return abs(signed),center,math.fsum(abs(b-a)for a,b in zip(pts,pts[1:])),len(pts)
def examine(drawing,metrics):
    g=drawing["shape"]
    rings=[measure(q) for q in [g["outside"]]+g["holes"]]
    area=rings[0][0]-sum(q[0]for q in rings[1:])
    center=(rings[0][1]*rings[0][0]-sum(q[1]*q[0]for q in rings[1:]))/area
    length=sum(v[2]for v in rings)
    check(xy(metrics["center"]),center,2e-7)
    check(metrics["length"],length,2e-7)
    check(metrics["area"],area,2e-7)
    for (a,c,l,_),r in zip(rings,metrics["rings"]):
        check(abs(r["signed_area"]),a,2e-7)
        check(xy(r["center"]),c,2e-7)
        check(r["length"],l,2e-7)
    return {"flaeche":area,"umfang":length,"schwerpunkt":[center.real,center.imag],"punkte":sum(q[3]for q in rings),"abweichung_m2":area-metrics["area"]}
def database(file):
    with sqlite3.connect(file.as_uri()+"?mode=ro",uri=True)as db:
        assert db.execute("pragma integrity_check").fetchone()==("ok",)
        x=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
        rev=list(db.execute("select number,written,removed from revisions order by number"))
        chain=list(db.execute("select content,parent,digest from revisions order by number"))
        assert all(a[2]==b[1] for a,b in zip(chain,chain[1:]))
        return x["sketches"],rev,chain
def curves(path):
    content=path.read_text(encoding="utf-8").splitlines()
    assert len(content)%2==0
    pairs=list(zip(map(int,content[::2]),content[1::2]))
    i=pairs.index((9,"$INSUNITS"))
    assert pairs[i+1]==(70,"6")
    i=pairs.index((2,"ENTITIES"))+1
    j=pairs.index((0,"ENDSEC"),i)
    sections=[]
    for k,v in pairs[i:j]:
        if k==0:sections.append({})
        sections[-1].setdefault(k,[]).append(v)
    order=[s[0][0] for s in sections]
    assert order==["LINE","LINE","ARC","LINE","LINE","SPLINE"]+["LINE"]*5+["ARC","ARC"],order
    assert len({q[5][0] for q in sections})==13
    assert all(q[8]==["KIONOV_PROFILE"]for q in sections[:11])
    assert all(q[8]==["KIONOV_CUT"]for q in sections[11:])
    def pt(s,k=0,row=0):
        return complex(float(s[10+k][row]),-float(s[20+k][row]))
    line=sections[0]
    check(pt(line),0);check(pt(line,1),6)
    spline=sections[5]
    assert (spline[71],spline[72],spline[73])==(["3"],["8"],["4"])
    assert list(map(float,spline[40]))==[0]*4+[1]*4
    for i,w in enumerate([4+5j,10/3+6j,8/3+6j,2+5j]):check(pt(spline,0,i),w)
    for i,c,r,v in [(2,6+3j,1.,7+3j),(11,2+2j,.65,2+2.65j),(12,2+2j,.65,2+1.35j)]:
        a=sections[i];check(pt(a),c);check(float(a[40][0]),r)
        u,w=[math.radians(float(a[k][0]))for k in (50,51)]
        theta=(w-u)%math.tau;check(theta,math.pi)
        h=u+theta*.5
        check(c+r*complex(math.cos(h),-math.sin(h)),v)
    return dict(Counter(order))
def svg(path):
    xml=ET.parse(path);svg="{http://www.w3.org/2000/svg}"
    g,=[q for q in xml.iter(svg+"g")if q.get("class")=="KIONOV_PROFILE"]
    shape,=list(g.iter(svg+"path"))
    assert shape.get("fill-rule")=="evenodd"
    d=shape.get("d").split()
    assert [d.count(x)for x in "MLACZ"]==[2,9,3,1,2],d
    j=d.index("C")
    for x,y in zip(map(float,d[j+1:j+7]),[10/3,6,8/3,6,2,5]):check(x,y)
    j=d.index("A");assert list(map(float,d[j+1:j+8]))==[1,1,0,0,1,6,4]
    lo,top,w,h=map(float,xml.getroot().get("viewBox").split())
    assert lo<0 and top<0 and lo+w>7 and top+h>5.75
    return {"linien":d.count("L"),"boegen":d.count("A"),"splines":d.count("C"),"konturen":d.count("M")}
def check_all(folder):
    report=read(folder/"Kontrolle.json")
    book,rev,chain=database(folder/"Nische.kplan")
    assert rev==[(1,116,0),(2,0,0),(3,0,0)],rev
    assert chain[0][0]==chain[2][0]and chain[1][0]!=chain[0][0]
    k=report["schluessel"];assert book=={k:report["ausgang"]}
    first=examine(book[k],report["werte"]);alt=examine(report["geaendert"],report["neue_werte"])
    assert alt["flaeche"]>first["flaeche"]
    holes=math.pi*.65**2
    exact=6*5+math.pi/2+1-.6-holes
    length=19.2+math.pi*2.3+math.sqrt(13)/2+2*math.asinh(1.5)/3
    check(report["werte"]["area"],exact)
    check(report["werte"]["length"],length,1.e-9)
    check(report["werte"]["deductions"],holes)
    results=report["darstellung"]
    assert len(results)==3 and len(set(v["punkte"]for v in results))==3
    assert all(m["werte"]==report["werte"] for m in results)
    assert [e["why"]for e in report["abgelehnt"]][:2]==["open","crossing"]
    assert len(report["abgelehnt"])==3
    final,_,_=database(folder/"Mit-Auftrag.kplan")
    other=report["auftrag_id"]
    assert other!=k and final=={k:book[k],other:report["korrigiert"]}
    extra=final[other]
    assert extra["source"]==report["anweisung"]
    assert extra["source"]["recipe"]==dict(breite=6000,tiefe=5000,start_x=0,start_y=0,durchmesser=1300,mitte_x=2000,mitte_y=2000)
    assert xy(report["kandidaten"]["outside"]["edges"][0]["end"])==6
    assert xy(extra["shape"]["outside"]["edges"][0]["end"])==6.1
    check(measure(extra["shape"]["outside"])[0],30.25)
    model=report["anweisung"]["model"]
    if "Lokal" in folder.name:assert model and report["zeit_ms"]>0
    else:assert model is None
    data=dict(ordner=folder.name,revisionen=rev,nettoflaeche=exact,gesamtlaenge=length,
              polygone=[s["punkte"]for s in results],referenz=first,anderer_bogen=alt,
              svg=svg(folder/"Nische.svg"),dxf=curves(folder/"Nische.dxf"),
              modell=model,auftrag_ms=report["zeit_ms"],korrektur_mm=100)
    (folder/"Gegenprobe.json").write_text(json.dumps(data,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
    print(json.dumps(data,ensure_ascii=False))
arg=sys.argv[1]if len(sys.argv)>1 else "Kontur"
if arg in ("Kontur","Lokal"):arg=(root/("Letzter-"+arg+".txt")).read_text(encoding="utf-8").strip()
assert re.fullmatch(r"[a-zA-Z0-9._-]+",arg)and arg not in (".","..")
check_all(root/arg)
