"""Freie Bildaufträge, anhand der tatsächlichen lokalen Modellantworten geprüft."""
import json
from pathlib import Path
import math
import hashlib

dest = Path(__file__).resolve().parent
root = dest.parent.parent
source = root / "target/Bildvergleich-23"
log = (source/"Ergebnis.log").read_text(encoding="utf-8-sig")
records = []
expected = [
    dict(plaster="wood", trim="dark", roof="zinc", site="grass", sky="blue", lit=True),
    dict(plaster="sage", trim="white", roof="tile", site="park", sky="soft", lit=False),
    dict(plaster="sand", trim="bronze", roof="copper", site="gravel", sky="sunset", lit=False)
]
for i, line in enumerate(log.splitlines()):
    ms, raw = line.split(" ms ",1)
    item = json.loads(raw)
    assert item["by"] == "kionov-local" and item["fixed"] and int(ms)>1
    wanted = expected[i]
    left,right = item["before"],item["after"]
    assert item["task"].strip() and left["sky"]=="day"
    assert all(left[k]==right[k] for k in ("camera","ratio","grade"))
    assert left["paint"]["plaster"]=="chalk" and left["paint"]["trim"]=="oak"
    assert right["sky"]==wanted["sky"]
    assert all(right["paint"][k]==wanted[k] for k in ("plaster","trim","roof","site"))
    assert right["paint"]["window_warmth"]>=.35 if wanted["lit"] else right["paint"]["window_warmth"]==0
    assert all(math.isfinite(right[k]) for k in ("sun","elevation","ev"))
    records.append(dict(number=i+1, ms=int(ms), expected=wanted, result=item))
assert len(records)==len(expected)
bad = []
for k in (1,2):
    item=json.loads((dest.parent/("REN-02/0.9.9-KI-%02d"%k)/"Vorschlag.json").read_text(encoding="utf-8"))
    item=item["offer"]
    assert item["task"]==records[0]["result"]["task"]
    missed=[attr for attr in ("plaster","trim") if item["after"]["paint"][attr]!=expected[0][attr]]
    assert missed
    bad.append(dict(attempt=k,missed=missed))
out=dest/"Sprachprobe-01"
out.mkdir(exist_ok=True)
data=dict(failed_before=bad, results=records, sha256_exe=hashlib.sha256((source/"Bildtest.exe").read_bytes()).hexdigest(),
          sha256_source=hashlib.sha256((source/"main.rs").read_bytes()).hexdigest())
for name,content in [("Ergebnis.log",log),("Pruefung.json",json.dumps(data,ensure_ascii=False,indent=2))]:
    file=out/name
    if file.exists():
        assert file.read_text(encoding="utf-8")==content
    else:
        file.write_text(content,encoding="utf-8")
print("OK",len(records),"Laufzeiten in ms",[r["ms"] for r in records],bad)
