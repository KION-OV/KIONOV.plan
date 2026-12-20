"""Datei, Punkte, Projektion und Messung getrennt von der Rust-Anwendung prüfen."""
import csv, hashlib, json, re, struct, sys, time, zlib
from pathlib import Path
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parents[1]/"target"/"scan-qa"))
import numpy as np
import cv2
cv2.setNumThreads(1)
clock=time.monotonic()
name=sys.argv[1] if len(sys.argv)>1 else "0.9.7"
assert re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*",name)
folder=here/name
read=lambda p: json.loads(p.read_text(encoding="utf-8-sig"))
m=read(folder/"Messung.json")
memory=read(folder/"Speicher.json")
file=here/"Wohnblock.kpc"
assert m["adapter"]["typ"]!="Cpu" and m["pixel"]==[1920,1200]
assert file.stat().st_size==m["datei_byte"]
assert memory["peak_working_set"]>0 and len(memory["programm"])==64
count=100_000_000
origin=[38_400_000.125,5_189_000.25,1450.375]
targets=[12_504_969,12_505_033]
found={}
seen=np.zeros(count,dtype=np.bool_)
digest=lambda b:hashlib.sha256(b).hexdigest()
identity=digest("KIONOV · Messhaus 01 · 4 x 10000 x 2500 · Meter".encode("utf-8"))
def decode(data,n):
    # Die Datei hat 38 Bytespalten. Die ersten 32 enthalten vier
    # Folgen aus Differenzen der binären Werte in Little-Endian-Darstellung.
    raw=zlib.decompress(data)
    assert len(raw)==n*38
    col=np.frombuffer(raw,dtype=np.uint8).reshape((38,n))
    val=col[:32].reshape(4,8,n).transpose((0,2,1)).copy().view("<u8").reshape(4,n)
    np.cumsum(val,axis=1,dtype="<u8",out=val)
    rows=val[3].view("<i8")
    assert rows[0]>0 and rows[-1]<=count and np.all(rows[1:]>rows[:-1])
    return rows,val[:3].view("<f8"),col[32:],col[35:]
def check(rows,xyz,info,rgb):
    # Die erwartete Oberfläche wird aus den Quellnummern separat rekonstruiert.
    index=rows-1
    face=index//25_000_000
    assert np.array_equal(info[0],face) and not info[1].any() and np.all(info[2]==1)
    u=index%10_000
    z=index//10_000%2500
    a,b=u%500,z%500
    glass=(a>=130)&(a<370)&(b>=120)&(b<390)&((a<245)|(a>=255))&((b<320)|(b>=330))
    frame=(a>=120)&(a<380)&(b>=110)&(b<400)
    door=(face==0)&(z>=62)&(z<400)&(u>=2100)&(u<2400)
    d=np.where(glass,16,np.where(frame,10,np.where(door,24,0)))
    # Bei der Lastprobe unterbricht das Fenster den Rücksprung an der Eingangstür.
    along=[u,d,9999-u,9999-d]
    if face[0]==face[-1]:
        k=int(face[0])
        x,y=along[[0,3,2,1][k]],along[[1,0,3,2][k]]
    else:
        x=np.choose(face,[u,9999-d,9999-u,d])
        y=np.choose(face,[d,u,9999-d,9999-u])
    for i,correct in enumerate((x,y,z)):
        original=(xyz[i]-origin[i])*128.
        if not np.array_equal(original,correct):
            j=np.flatnonzero(original!=correct)[0]
            raise ValueError(f"Fassade {face[j]}, Nr. {rows[j]}, Achse {i}, erwartet {correct[j]} statt {original[j]}")
    for value in targets:
        if rows[0]<=value<=rows[-1]:
            pos=np.searchsorted(rows,value)
            if pos<len(rows) and rows[pos]==value:
                assert rgb[:,pos].tolist()==[252,154,31]
                found[value]=xyz[:,pos].tolist()
with file.open("rb") as f:
    assert f.read(8)==b"KPLTILE1"
    end=f.seek(-40,2)
    length=struct.unpack("<Q",f.read(8))[0]
    sha=f.read(32)
    assert 20<=length<=64*1024*1024
    f.seek(end-length)
    raw=f.read(length)
    assert hashlib.sha256(raw).digest()==sha
    meta=json.loads(raw)
    assert meta["source"]["points"]==count and meta["source"]["hash"]==identity and meta["source"]==m["quelldaten"]
    pages=meta["pages"]
    assert m["kacheln"]==len(pages)
    assert meta["first"]["count"]==m["uebersicht"]==98_304
    f.seek(8)
    for i,p in enumerate(pages+[meta["first"]]):
        assert p["start"]==f.tell()
        packet=f.read(p["bytes"])
        assert digest(packet)==p["sha"]
        rows,xyz,info,rgb=decode(packet,p["count"])
        assert (xyz.min(axis=1)==p["bounds"]["min"]).all() and (xyz.max(axis=1)==p["bounds"]["max"]).all()
        check(rows,xyz,info,rgb)
        if i<len(pages):
            assert not seen[rows-1].any() and p["count"]<=8192
            seen[rows-1]=True
        else:
            assert np.all(seen[rows-1])
    assert f.tell()==end-length and seen.all()
assert len(found)==2
measure=m["mass"]
assert measure["punktnummern"]==targets and measure["orte"]==[found[i] for i in targets]
assert np.linalg.norm(np.diff(measure["orte"],axis=0))==0.5==measure["abstand_m"]
assert measure["delta_z_m"]==0
with (folder/"Messpunkte.csv").open("r",encoding="utf-8-sig") as f:
    report=list(csv.DictReader(f,delimiter=";"))
assert len(report)==2
for expected,r in zip(targets,report):
    assert int(r["Quellnummer"])==expected and float(r["Abstand_m"])==0.5 and r["Quelle_SHA256"]==identity
    assert found[expected]==[float(r[k]) for k in ("X_m","Y_m","Z_m")]
orbit=m["orbit"]
times=sorted(orbit["intervalle_ms"])
assert len(times)+1==orbit["bilder"] and len(times)>20 and min(times)>0
assert orbit["upload_vor_nach"]==[1,1]
median=times[(len(times)-1)//2]
p95=times[int(np.ceil(len(times)*0.95))-1]
assert abs(orbit["median_fps"]-1000./median)<1e-5 and abs(p95-orbit["p95_ms"])<1e-5
detail=m["detail"]
assert detail["punkte"]<=detail["budget"]==491520 and len(detail["kacheln"])>0
assert all(0<=idx<len(pages) for idx in detail["kacheln"])
assert detail["punkte"]==detail["eingereicht"] and detail["uploads"]>1
# Nur auswerten. Die aus der Anwendung aufgenommenen PNGs bleiben unverändert.
screens=[]
for frame in ("01-Uebersicht","02-Mass"):
    raw=(folder/(frame+".png")).read_bytes()
    pic=cv2.imdecode(np.frombuffer(raw,dtype="u1"),cv2.IMREAD_COLOR)
    assert pic.shape==(1200,1920,3)
    crop=pic[220:805,120:1800,:]
    surface=int((crop[:,:,2]<225).sum())
    assert surface>1500
    screens.append({"datei":frame,"sha256":digest(raw),"geometrie":surface})
assert screens[0]["sha256"]!=screens[1]["sha256"]
for x,y in np.rint(measure["pixel"]).astype(int):
    assert 10<x<1910 and 10<y<1190
    mark=pic[y-7:y+8,x-7:x+8,:].astype(int)
    assert ((mark[:,:,0]>80)&(mark[:,:,1]>75)&(mark[:,:,2]<55)).sum()>=10
res={"datei":name,"punkte":count,"einmalige_quellnummern":int(seen.sum()),"koordinaten_exakt":3*count,
     "seiten":len(pages),"erstansicht_ms":m["erste_ansicht_ms"],"drehung_ms":m["erste_drehung_ms"],
     "bilder":len(times)+1,"median_fps":1000./median,"p95_ms":p95,"detail_ms":detail["warten_ms"],
     "punkte_im_detail":detail["punkte"],"mass_m":0.5,"spitze_mib":memory["peak_working_set"]/1048576.,
     "sekunden_gegenprobe":time.monotonic()-clock}
(folder/"Gegenprobe.json").write_text(json.dumps({**res,"abbildungen":screens,"speicher":memory},indent=2)+"\n",encoding="utf-8")
print(json.dumps(res))
