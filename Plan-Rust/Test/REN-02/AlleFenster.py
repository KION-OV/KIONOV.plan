"""Nachweis aller nativen Fenster eines Prüflaufs, ohne Bildbearbeitung."""
from pathlib import Path
from datetime import datetime
import hashlib,sys,struct,json,re
here=Path(__file__).resolve().parent
root=here.parents[1]
def main(tag, dest, since, scopes, first=0, source="src/fensterprobe.rs"):
    assert re.fullmatch(r"[a-z0-9._-]+",tag)
    code=(root/source).read_text(encoding="utf-8").split("let names = [",1)[1].split("];",1)[0]
    names=re.findall(r'"([^"]+)"',code)
    duplicates={k:[i for i,p in enumerate(names) if p==k] for k in names if names.count(k)>1}
    if duplicates:
        assert source=="target/quelle-099-Rendern/src/fensterprobe.rs" and duplicates=={"Bildpruefung":[31,152],"Bildkorrektur":[68,153]}
        print("Zwei ältere Namen kamen doppelt vor.",duplicates,"Nur die jeweils letzte Aufnahme ist vorhanden.")
    assert len(names)>=160
    out={}
    for size in scopes.split():
        d=root/"Test/Fenster"/tag/size
        n=int(size.split("-")[0])
        h={720:640,1024:620,1280:720,1440:900}[n]
        s=int(size.split("-")[-1])/100 if "-" in size else 1.25
        rows=[]
        for i,k in enumerate(names[first:],first):
            if k in duplicates and i!=duplicates[k][-1]: continue
            f=d/(k+".png")
            assert f.stat().st_mtime>=datetime.fromisoformat(since).timestamp(),(f,datetime.fromtimestamp(f.stat().st_mtime))
            with f.open("rb") as stream:
                raw=stream.read()
            assert raw[:8]==b"\x89PNG\r\n\x1a\n" and raw[-8:]==b"IEND\xaeB\x60\x82"
            x,y=struct.unpack(">II",raw[16:24])
            assert len(raw)>2500 and abs(n*s-x)<=1 and abs(h*s-y)<=1,(k,size,x,y)
            rows.append(dict(index=i,name=k,bytes=len(raw),pixels=[x,y],sha256=hashlib.sha256(raw).hexdigest(),
                    time=datetime.fromtimestamp(f.stat().st_mtime).isoformat()))
        print(size,len(rows),rows[0]["time"],rows[-1]["time"])
        out[size]=rows
    (dest/"AlleFenster.json").write_text(json.dumps(out,indent=2,ensure_ascii=False),encoding="utf-8")
if __name__=="__main__":
    assert __debug__ and sys.argv[1]
    d=(root/"Test"/sys.argv[1]).resolve()
    assert d.is_relative_to((root/"Test").resolve()) and d.is_dir()
    main("0.9.9",d,*sys.argv[2:4],int(sys.argv[4]),sys.argv[5])
