"""Prüft die RGB-Pixel, die lokale KI-Eingabe und den Bauteilbezug unabhängig vom CAD-Code."""
import hashlib, json, math, re, sqlite3, struct, sys, zlib
from pathlib import Path
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parents[1]/"target"/"scan-qa"))
import cv2
import numpy as np
cv2.setNumThreads(1)
def file(p):
    return json.loads(p.read_text(encoding="utf-8-sig"))
def sha(b):
    return hashlib.sha256(b).hexdigest()
def png(p):
    b=p.read_bytes()
    assert b[:8]==b'\x89PNG\r\n\x1a\n'
    off=8; chunks=[]
    while off<len(b):
        n,k=struct.unpack_from(">I4s",b,off)
        assert k in (b'IHDR',b'IDAT',b'IEND')
        chunks.append(k)
        assert zlib.crc32(b[off+4:off+8+n])==struct.unpack_from(">I",b,off+8+n)[0]
        off+=12+n
    assert off==len(b) and chunks[0]==b'IHDR' and chunks[-1]==b'IEND'
    return sha(b),cv2.imdecode(np.frombuffer(b,dtype=np.uint8),cv2.IMREAD_UNCHANGED)[:,:,::-1].copy()
def edges(g):
    h,w=g.shape
    d=max(1,min(5,w//260))
    votes=(np.abs(g[:,:w-2*d]-g[:,2*d:])>=38).sum(axis=0)
    candidates=sorted((int(n),i+d) for i,n in enumerate(votes) if n*100>=36*h)
    hits={}
    for n,x in sorted(candidates,key=lambda v:(-v[0],v[1])):
        if all(abs(x-y)*100>=4*w for y in hits):
            hits[x]=n
        if len(hits)>=8:break
    return [{"at":(x*1000+w//2)//w,"coverage":(hits[x]*100+h//2)//h}for x in sorted(hits)]
def run(folder):
    result=file(folder/"Ergebnis.json")
    with sqlite3.connect((folder/"Bildpruefung.kplan").as_uri()+"?mode=ro",uri=True)as db:
        assert db.execute("pragma integrity_check").fetchone()==("ok",)
        rev=list(db.execute("select number,written,removed from revisions order by number"))
        body=db.execute("select body from project where id=1").fetchone()[0]
        model=json.loads(body)["book"]
        objects={i:(token,json.loads(raw)["item"]) for token,i,raw in db.execute("select token,local_id,body from objects")}
    assert rev==[(1,116,0),(2,15,0)]
    record=model["stock"][0]
    assert record["sum"]==result["beleg"]
    receipt=record["snapshot"]
    annex=result["entscheidung"]
    assert annex["version"]==1
    i,j,k=annex["target"]["place"]
    wall=receipt["recipe"]["rooms"][i]["walls"][j]
    cut=wall["cuts"][k]
    assert cut["picture"]==annex
    assert "data:image" not in str(body) and "Original.png" not in str(body)
    assert cut["label"]==annex["selected"]=="Window"
    assert result["manuell_identisch"] and result["ruecknahme"] and result["wiederholung"]
    proof=annex["proof"]; assert proof["sample"]
    assert proof["bounds"]==[142,58,620,368]
    x,y,w,h=proof["bounds"]
    a,u=png(folder/"Original.png"); b,v=png(folder/"Anderes-Umfeld.png")
    c,z=png(folder/"Ausschnitt.png")
    assert a==proof["source"] and a!=b
    assert c==proof["clip"] and sha(z.tobytes())==proof["rgb"]
    assert list(u.shape[:2][::-1])==proof["original"]
    assert list(z.shape[:2][::-1])==proof["transmitted"]==[w,h]
    assert np.array_equal(u[y:y+h,x:x+w],z)
    assert np.array_equal(v[y:y+h,x:x+w],z) and np.count_nonzero(v!=u)>1000
    grey=(z.astype(np.int32)@np.array([77,150,29],dtype=np.int32)+128)//256
    assert edges(grey)==annex["edges"]["vertical"]
    assert edges(grey.T)==annex["edges"]["horizontal"]
    assert result["kanten"]["klasse"]=="fenster"
    local=result["lokale_anfrage"]; request=json.loads(local["messages"][1]["content"])
    assert request=={"entwurf":result["messwerte"],"kontrastkanten":annex["edges"]}
    assert a not in str(local) and c not in str(local) and "base64" not in str(local)
    assert "2100 mm" in request["entwurf"] and "850 mm" in request["entwurf"]
    assert local["response_format"]["json_schema"]["strict"]
    if result["lokales_sprachmodell"]:
        assert "Local" in annex["method"]
        assert 8<=len(annex["answer"]["hinweis"])<=220
    else:
        assert result["korrektur"] and annex["method"]=="Example" and annex["answer"]["klasse"]=="verdeckt"
    link,=[m for m in receipt["items"] if [m["room"],m["wall"],m["cut"]]==[i,j,k]]
    item=result["teil"]; token,saved=objects[item["id"]]
    assert link["item"]==item==saved and link["key"]==token
    assert item["kind"]=="window" and item["host"]==131 and item["id"]==132
    assert abs(math.dist([item["a"][s]for s in "xy"],[item["b"][s]for s in "xy"])-2.1)<1e-8
    assert (item["height"],item["sill"])==(1.25,0.85)
    report=dict(stand=folder.name,fenster=item["id"],modell=annex["method"],kontrolle=annex["answer"],auswahl=annex["selected"],
        pixel=w*h,unterschied_umfeld=int(np.count_nonzero(u!=v)),ausschnitt=c,zeit_ms=result["zeit_ms"],korrektur=result["korrektur"])
    (folder/"Gegenprobe.json").write_text(json.dumps(report,indent=2,ensure_ascii=False),encoding="utf-8")
    print(json.dumps(report,ensure_ascii=False))
arg=sys.argv[1] if len(sys.argv)>1 else 'Bild'
if arg in ('Bild','Lokal'):arg=(here/f"Letzter-{arg}.txt").read_text(encoding="utf-8").strip()
assert re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*",arg)
run(here/arg)
