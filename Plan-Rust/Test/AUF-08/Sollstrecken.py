"""Synthetische Messstrecken aus der Sollszene. Auswahl ohne Schätzwerte,
Tiefenfehler oder Ergebnisse des Bündelausgleichs. Die Punktnummern stammen
aus dem getrennten, eingefrorenen AUF-07-Lauf, die Soll-Längen aus den
Kameradaten und Tiefenkarten der Szenenerzeugung."""
from pathlib import Path
import sys,random,json,zlib
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parents[1]/'target'/'scan-qa'))
import numpy as np
raw=here.parent/"AUF-06"/"Eingang"
read=lambda p:json.loads(p.read_text(encoding="utf-8"))
truth=read(raw/"Sollwerte.json")["truth"]
maps=[np.frombuffer(zlib.decompress((raw/(a["file"]+".z")).read_bytes()),"<u2").reshape(540,800).astype(float)/1000 for a in truth]
def coordinates(k,px):
    u,v=px
    z=maps[k][int(v),int(u)]
    return np.array(truth[k]["pos"])+np.array(truth[k]["r"]).T@np.array([(u-400.)/700.*z,(v-270.)/700.*z,z])
def create(label):
    src=read(here.parent/"AUF-07"/"0.9.7"/label/"Raumtiefe.json")
    series=src["geometrie"]
    known={}
    for i,(p,f)in enumerate(zip(series["points"],src["sicht"])):
        if len(p["views"])<3 or f["narrow"] or f["edge"] or f["conflict"]:continue
        obs=p["views"][0]
        xy=obs["image"]["pixel"]
        k=obs["camera"]
        # Auswertung bezieht sich auf stabile Oberflächen in der ersten
        # Sicht. Bildsprünge in der unabhängigen Sollkarte ausschließen.
        x,y=map(int,xy)
        if np.ptp(maps[k][y-1:y+2,x-1:x+2])>.06:continue
        known[i+1]=coordinates(k,xy)
    available=list(known)
    random.Random(9714).shuffle(available)
    data=[]
    while available and len(data)<64:
        a=available.pop()
        b=next((x for x in available if np.linalg.norm(known[a]-known[x])>(1.5 if len(data)<4 else .45)),None)
        if b is None:continue
        available.remove(b)
        mm=round(float(np.linalg.norm(known[a]-known[b])*1000.),1)
        seq=len(data)+1
        data.append(dict(ends=[a,b],purpose="scale" if seq<=4 else "building",laser=False,
            mm=mm,sigma=2.,evidence=f"Testfeld {label} · Sollstrecke {seq:02}"))
    assert len(data)==64
    return dict(quelle=src["quelle"],daten=data)
if __name__=="__main__":
    files=here/"Strecken"
    files.mkdir(exist_ok=True)
    for label in ["fotos","mp4","mov"]:
        result=create(label)
        print(label,result["daten"][0],result["daten"][4])
        target=files/(label+".json")
        content=json.dumps(result,ensure_ascii=False,indent=2)+"\n"
        if target.exists():
            assert read(target)==result,"Referenz geändert"
        else:
            target.write_bytes(content.encode("utf-8"))
