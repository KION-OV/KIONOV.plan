"""Fensterfamilien auf unabhängigen Wegen im Modell, in beiden Planformaten und in IFC nachmessen."""
import csv
import json
import math
import os
from pathlib import Path
import re
import sqlite3
import sys
import xml.etree.ElementTree as ET

base = Path(__file__).resolve().parent
tools = base.parents[1] / "target"
sys.path[:0] = [str(tools / x) for x in ("ifc-referenz", "ifc-regeln", "dxf-probe", "scan-qa")]
os.environ["EZDXF_DISABLE_C_EXT"] = "1"
import numpy as np
import ezdxf
import ifcopenshell as ifc
import ifcopenshell.geom as geom
import ifcopenshell.util.element as element
import ifcopenshell.util.shape as shape
import ifcopenshell.validate as schema

import hashlib

def read(path):
    return json.loads(path.read_bytes())

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def content(row):
    return hashlib.sha256(json.dumps(row["entry"],ensure_ascii=False,separators=(",",":")).encode("utf-8")).hexdigest()

def near(x,y,tol=1.1e-6):
    assert abs(x-y)<=tol,(x,y,abs(x-y),tol)

def project(path,revision,release):
    with sqlite3.connect(path.as_uri()+"?mode=ro",uri=True) as db:
        assert db.execute("pragma integrity_check").fetchone()==("ok",)
        rev=list(db.execute("select number,written,removed from revisions order by number"))
        chain=list(db.execute("select parent,content,digest from revisions order by number"))
        state=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
        obj={i:(token,level,json.loads(body)) for i,token,level,body in db.execute("select local_id,token,storey,body from objects")}
    assert len(obj)==116 and len(rev)==revision and rev[0]==(1,116,0)
    assert all(a[2]==b[0] for a,b in zip(chain,chain[1:]))
    if revision==5:
        assert chain[1][1]==chain[3][1] and chain[2][1]==chain[4][1] and chain[1][1]!=chain[2][1]
    definitions=state["types"]["definitions"]
    family,=[d["family"] for d in definitions.values() if d.get("family")]
    assert family==release
    for n,wid in [(124,121),(125,122)]:
        data=obj[n][2]
        assert data["item"]["host"]==wid
        assert data["parameters"]["opening"]["host"]["token"]==obj[wid][0]
        near(data["parameters"]["opening"]["width"],2.80 if n==125 else (1.75 if revision==2 else 1.68))
    return dict(revisions=rev,objects=len(obj),uid=state["meta"]["uid"])

def plan(folder,label):
    svg=ET.parse(folder/(label+".svg"))
    group=svg.find(".//{*}g[@id='FENSTER']")
    svg_lines=[]
    for path in group:
        d=path.attrib["d"]
        numbers=list(map(float,re.findall(r"-?\d+(?:\.\d+)?",d)))
        assert "L" in d and len(numbers)==4
        svg_lines.append((complex(*numbers[:2]),complex(*numbers[-2:])))
    doc=ezdxf.readfile(folder/(label+".dxf"))
    assert doc.units==6 and doc.dxfversion=="AC1015"
    audit=doc.audit()
    assert not audit.errors and not audit.fixes
    xy=lambda p:complex(p.x,-p.y)
    dxf_lines=[(xy(e.dxf.start),xy(e.dxf.end)) for e in doc.modelspace() if e.dxf.layer=="FENSTER"]
    assert len(svg_lines)==len(dxf_lines)
    for (a,b),(c,d) in zip(svg_lines,dxf_lines):
        near(a,c,2e-5);near(b,d,2e-5)
    return svg_lines,dxf_lines

def evaluate(folder,label,v,image,release):
    model=ifc.open(str(folder/(label+".ifc")))
    assert model.schema=="IFC4"
    report=schema.json_logger()
    schema.validate(model,report,express_rules=True)
    assert not report.statements,[str(entry)[:520] for entry in report.statements[:4]]
    window={int(i.Tag):i for i in model.by_type("IfcWindow")}
    instances=model.by_type("IfcWindowType")
    assert len(instances)==1
    family=instances[0]
    assert family.PartitioningType=="DOUBLE_PANEL_VERTICAL" and family.Name.endswith(f"V{v}")
    relation,=family.Types
    assert {int(i.Tag) for i in relation.RelatedObjects}=={124,125}
    svg,dxf=plan(folder,label)
    with (folder/(label+"-Fenster.csv")).open(encoding="utf-8-sig",newline="") as stream:
        table=list(csv.reader(stream,delimiter=";"))
    assert len(table[4])==21 and len(table)==43 and all(len(row)==21 for row in table)
    assert len([r for r in table[5:] if r[8]])==2
    rim,post,share,active=((.075,.106,.55,"A") if v==1 else (.072,.118,.575,"B"))
    cfg=geom.settings()
    cfg.set(cfg.USE_WORLD_COORDS,True)
    result=[]
    origin=complex(image["dwg_origin"]["x"],image["dwg_origin"]["y"])
    for n,host,axis,center,width,gap,recess in [
        (124,121,1,13.675+2j,1.750 if v==1 else 1.680,.012,.115),
        (125,122,1j,16+4.2j,2.800,.019,.094),
    ]:
        d=.082
        y=recess+(d-.36)/2
        height=1.58
        sill=.72
        fw=width-2*gap
        fh=height-2*gap
        aw=(fw-post-2*rim)*share
        bw=fw-post-2*rim-aw
        gh=fh-2*rim
        x=aw+rim+post*.5
        ga=(aw+bw)*gh
        p=center+axis*(-fw*.5+1j*y)
        frame_x=[0,rim,x-post/2,x+post/2,fw-rim,fw]
        for fmt,lines in [("svg",svg),("dxf",dxf)]:
            for a in frame_x:
                lo=p+axis*(a-.5j*d)
                hi=p+axis*(a+.5j*d)
                assert any(min(max(abs(r-lo),abs(t-hi)),max(abs(t-lo),abs(r-hi)))<=2.1e-5 for r,t in lines),(fmt,n,lo,hi)
        row,=[r for r in table[5:] if r[1].startswith("F-"+str(n)+" ")]
        assert row[2]=="W-"+str(host) and row[8]==release["entry"]["config"]["name"]
        assert row[9]==str(v) and row[20]==active
        for i,k in enumerate([width,height,sill,width*height],4):
            near(float(row[i].replace(",",".")),k,5.1e-5)
        for i,k in enumerate([1000*gap,1000*fw,1000*fh,1000*rim,1000*post,share*100,1000*aw,1000*bw,1000*gh,ga],10):
            near(float(row[i].replace(",",".")),k,5.1e-5 if i==19 else .0051)
        win=window[n]
        op=win.FillsVoids[0].RelatingOpeningElement
        assert int(op.VoidsElements[0].RelatingBuildingElement.Tag)==host
        assert win.PartitioningType=="DOUBLE_PANEL_VERTICAL"
        props=element.get_psets(win,should_inherit=False)["KIONOV"]
        assert props["WindowSeriesId"]==release["entry"]["series"]
        assert props["WindowSeriesSha256"]==release["digest"]
        assert props["WindowSeriesRevision"]==v
        assert props["WindowPrimaryLeaf"]==active
        for key,num in {"WindowLeftSharePermille":share*1000,"FrameDepth":d,"FrameRecess":recess,
                        "ModeledInstallationGap":gap,"WindowMeetingStile":post,"WindowFrameFace":rim,
                        "WindowMeetingAxis":x,"WindowLeftLight":aw,"WindowRightLight":bw,
                        "WindowClearHeight":gh,"WindowGlassArea":ga}.items():
            near(props[key],num)
        # Reale IFC-Festkörper unabhängig von den deklarierten Eigenschaften.
        solids=list(win.Representation.Representations[0].Items)
        assert len(solids)==7
        assert all(s.is_a("IfcExtrudedAreaSolid") and s.SweptArea.is_a("IfcRectangleProfileDef") for s in solids)
        lights=[s for s in solids if s.SweptArea.YDim<d-1e-5]
        assert len(lights)==2
        lights.sort(key=lambda i:i.Position.Location.Coordinates[0])
        for light,w,a in zip(lights,[aw,bw],[rim,x+post/2]):
            near(light.SweptArea.XDim,w)
            near(light.Depth,gh)
            local_x,local_y,local_z=light.Position.Location.Coordinates
            near(local_x,-fw/2+a+w/2);near(local_y,0);near(local_z,rim)
        body=geom.create_shape(cfg,win)
        points=np.asarray(body.geometry.verts).reshape(-1,3)
        coords=(points[:,0]-points[:,1]*1j-p)/axis
        near(coords.real.min(),0);near(coords.real.max(),fw)
        near(coords.imag.min(),-d/2);near(coords.imag.max(),d/2)
        near(points[:,2].min(),sill+gap);near(points[:,2].max(),sill+gap+fh)
        volume=(fw*fh-ga)*d+ga*lights[0].SweptArea.YDim
        near(shape.get_volume(body.geometry),volume,5e-6)
        # Tatsächlich im Bildkern angekommene Verglasung beider Flügel.
        triangles,=[k["triangles"] for k in image["windows"] if k["id"]==n]
        panes=np.array(triangles)
        assert panes.shape==(4,3,3),panes.shape
        xy=(panes[:,:,0]-panes[:,:,1]*1j+origin-p)/axis
        for zvalue in [sill+gap+rim,sill+gap+rim+gh]:
            assert np.max(np.min(abs(panes[:,:,2]-zvalue),axis=1))<5e-6
        np.testing.assert_allclose(np.max(abs(xy.imag)),0,atol=5e-6)
        for coeff,dx in [(rim,aw),(x+post/2,bw)]:
            found=[i for i in xy.real if abs(min(i)-coeff)<5e-6 and abs(max(i)-coeff-dx)<5e-6]
            assert len(found)==2,(n,coeff,dx,xy)
        actual=sum(np.linalg.norm(np.cross(b-a,c-a))*.5 for a,b,c in panes)
        near(actual,ga,5e-6)
        result.append(dict(window=n,raw=width,clear=[aw,bw,gh],area=ga,ifc_net=volume,triangles=4,
                           mask=props["WindowLocalMask"],uid=win.GlobalId,void=op.GlobalId))
    return dict(series=family.GlobalId,lines=len(svg),windows=result)

def check(name):
    assert re.fullmatch(r"0\.[0-9.]+-(Familie|Lokal)-\d+",name)
    folder=base/name
    steps=read(folder/"Schritte.json")
    assert len(steps["blocked"])==6 and all(steps["blocked"])
    if not name.endswith("-01"):
        assert steps["a"]["removed"]==steps["b"]["removed"]==[]
    assert steps["hand"]["rows"]==steps["proposed"]["rows"]
    assert steps["hand"]["release"]==steps["proposed"]["release"]
    a,b=sorted([read(p) for p in (folder/"Buero").rglob("*.kfenster")],key=lambda q:q["entry"]["revision"])
    assert a["digest"]==content(a) and b["digest"]==content(b)
    assert a["entry"]["series"]==b["entry"]["series"]
    assert a["entry"]["predecessors"]==[] and b["entry"]["predecessors"]==[a["digest"]]
    bad,=[read(p) for p in (folder/"Beschaedigte-Kopie").glob("*.kfenster")]
    assert content(bad)!=bad["digest"]
    assert steps["a_hash"]==digest(folder/"Haus-A.kplan")
    projects=[project(folder/(stem+".kplan"),rev,r) for stem,rev,r in [("Haus-A",2,a),("Haus-B",5,b)]]
    assert projects[0]["uid"]!=projects[1]["uid"]
    images=steps["images"]
    for row,stem in zip(images,["Ausgang","Haus-A","Haus-B1","Haus-B2","A-neu","A-ohne","A-beschaedigt"],strict=True):
        assert digest(folder/(stem+".png"))==row["png"]
    assert images[1]==images[2]==images[4]==images[5]==images[6]
    assert len({i["png"] for i in images})==3
    result=[evaluate(folder,stem,v,images[i],rel) for stem,v,i,rel in [("Haus-A",1,1,a),("Haus-B2",2,3,b)]]
    output=dict(versions=result,projects=projects,seconds=steps["seconds"],ifcopenshell=ifc.version,
                ezdxf=ezdxf.__version__,unchanged=steps["a_hash"],images_checked=len(images))
    (folder/"Kontrolle.json").write_text(json.dumps(output,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")
    print(name,"OK",output["seconds"],[x["area"] for r in result for x in r["windows"]])

if __name__=="__main__":
    assert __debug__ and sys.argv[1:]
    for job in sys.argv[1:]:
        check(job)
