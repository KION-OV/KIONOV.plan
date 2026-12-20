"""DXF als unabhängige Anwendung lesen, messen und auf Fehler prüfen.

Im Stammordner von Plan-Rust mit CPython 3.11 unter -I -S -B ausführen.
Die Bibliotheken für diese Gegenprobe bleiben im lokalen Testverzeichnis.
"""
import json
import math
from pathlib import Path
import re
import sys
import os

root=Path(__file__).resolve().parent
tools=root.parent.parent/"target"
sys.path[:0]=[str(tools/f) for f in ("dxf-probe","scan-qa")]
os.environ["EZDXF_DISABLE_C_EXT"]="1"
import ezdxf

arg=sys.argv[1] if len(sys.argv)>1 else (root/"Letzter-Kontur.txt").read_text().strip()
assert re.fullmatch(r"0\.[\d.]+-(Kontur|Lokal)-\d+",arg)
folder=root/arg
doc=ezdxf.readfile(folder/"Nische.dxf")
assert doc.units==6
m=doc.modelspace()
a=doc.audit()
assert not a.errors,[x.message for x in a.errors]
changes=[x.message for x in a.fixes]
assert not changes,changes
assert len(m)==13
standard={"KIONOV_PROFILE":11,"KIONOV_CUT":2}
for name,n in standard.items():
    assert name in doc.layers and sum(v.dxf.layer==name for v in m)==n
def check(x,y,tol=1.e-10):
    assert abs(x-y)<=tol,(x,y,abs(x-y),tol)
def point(q):
    check(q.z,0.)
    return complex(q.x,-q.y)
paths={}
sag=1.e-7
for e in m:
    typ=e.dxftype()
    if typ=="LINE":
        seq=[point(e.dxf.start),point(e.dxf.end)]
    elif typ=="ARC":
        seq=[point(q) for q in e.flattening(sag)]
        if e.dxf.layer=="KIONOV_PROFILE":
            check(point(e.dxf.center),6+3j)
            check(e.dxf.radius,1.)
            check(max(p.real for p in seq),7.,2.e-7)
        else:
            check(point(e.dxf.center),2+2j)
            check(e.dxf.radius,0.65)
    else:
        assert typ=="SPLINE"
        assert e.dxf.degree==3
        check(point(e.construction_tool().point(.5)),3+5.75j)
        seq=[point(q) for q in e.flattening(sag)]
    s=paths.setdefault(e.dxf.layer,[])
    if not s:
        if e.dxf.layer=="KIONOV_CUT" and seq[0].imag<2:s.extend(reversed(seq))
        else:s.extend(seq)
    else:
        if abs(s[-1]-seq[0])>1.e-9:seq.reverse()
        check(s[-1],seq[0],1.e-9)
        s.extend(seq[1:])
def calc(q):
    check(q[0],q[-1],1.e-9)
    pairs=list(zip(q,q[1:]))
    return abs(math.fsum((a.conjugate()*b).imag for a,b in pairs))*0.5,math.fsum(abs(b-a) for a,b in pairs)
(a,l),(b,r)=map(calc,paths.values())
check(a,30-.6+1+math.pi/2,1.e-6)
check(b,math.pi*.65**2,1.e-6)
check(l+r,29.024947552513254,2.e-6)
data={"ordner":arg,"ezdxf":ezdxf.__version__,"format":doc.dxfversion,"einheit":doc.units,"korrekturen":changes,"objekte":len(m),"aussen_m2":a,"schacht_m2":b,"netto_m2":a-b,"umfang_m":l+r,"punkte":sum(map(len,paths.values()))}
(folder/"DXF-Leser.json").write_text(json.dumps(data,ensure_ascii=False,indent=2),encoding="utf-8")
print(data)
