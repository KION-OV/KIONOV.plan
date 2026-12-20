"""H1-Arbeitsreferenz gegen das unveränderte Ausgangshaus prüfen."""
import json
import math
import sqlite3
import sys
from pathlib import Path


def load(path):
    with sqlite3.connect(Path(path).resolve().as_uri() + "?mode=ro", uri=True) as db:
        if db.execute("pragma integrity_check").fetchall() != [("ok",)]:
            raise ValueError("SQLite-Integrität prüfen")
        book = json.loads(db.execute("select body from project").fetchone()[0])["book"]
        rows = db.execute("select local_id, token, body from objects")
        return book, {i: (token, json.loads(body)["item"]) for i, token, body in rows}


def verify(source, variant):
    old, before = load(source)
    new, after = load(variant)
    if old.get("phases") or len(new["phases"]) != 3:
        raise ValueError("Drei eingefrorene Geschosse und Original ohne Referenz erwartet")
    ref = {i["id"]: i for f in new["phases"] for i in f["doc"]["items"]}
    if len(ref) != 53 or ref != {n: v for n, (_, v) in before.items()}:
        raise ValueError("Referenz weicht vom Ausgangsmodell ab")
    if len(after) != 53 or any(old[k] != new[k] for k in ("site", "volumes")):
        raise ValueError("Umfang, Grundstück oder Dach geändert")
    for n, (token, item) in before.items():
        dest, changed = after[n]
        if n in (7, 12):
            dx = {7: 0.65, 12: -1.20}[n]
            for key in ("a", "b"):
                if not math.isclose(item[key]["x"] + dx, changed[key]["x"], abs_tol=1e-8):
                    raise ValueError(f"Verschiebung an {n} prüfen")
                item[key]["x"] = changed[key]["x"]
        if item != changed or token != dest:
            raise ValueError(f"Unerwartete Änderung an {n}")
    print("53 Bestandsobjekte, nur 7 und 12 versetzt, IDs und Standort erhalten")


if __name__ == "__main__":
    verify(*sys.argv[1:])
