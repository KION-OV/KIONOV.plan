"""Leseprüfung der zwei lokal erzeugten H1-Dateien, unabhängig vom Rust-Kern."""
import json
import math
from pathlib import Path
import sqlite3
import sys


def load(path):
    with sqlite3.connect(Path(path).resolve().as_uri() + "?mode=ro", uri=True) as db:
        if db.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
            raise ValueError("SQLite-Integrität prüfen")
        book = json.loads(db.execute("SELECT body FROM project").fetchone()[0])["book"]
        rows = db.execute(
            "SELECT storey, token, local_id, kind, host, body FROM objects ORDER BY local_id"
        ).fetchall()
    return book, rows


def check(ok, issue):
    if not ok:
        raise ValueError(issue)


def verify(source, house):
    before, initial = load(source)
    book, items = load(house)
    check(book["site"] == before["site"], "Gelände oder Höhenbezug geändert")
    check(len(book["site"]["land"]["points"]) == 25, "H1-Messung fehlt")
    check([row[1:] for row in items if row[0] == 1] == [row[1:] for row in initial],
          "EG-Objekte, Kennungen oder Wandbezüge geändert")
    check(len({row[1] for row in items}) == len(items) == 53, "Kennungen prüfen")
    walls = {(level, token) for level, token, _, kind, _, _ in items if kind == "WALL"}
    openings = [(level, host) for level, _, _, kind, host, _ in items if kind in ("DOOR", "WINDOW")]
    check(len(openings) == 26 and all(key in walls for key in openings), "Öffnungsbezug prüfen")
    h = book["house"]
    ug, eg, og = h["levels"]
    check(h["datum"]["ground"] == 1 and h["datum"]["offset"] == 0, "Falscher Höhenbezug")
    def depth(level):
        return level["plate"]["finish"] + level["plate"]["slab"]
    cellar = -ug["clear"] - depth(eg)
    upper = eg["clear"] + depth(og)
    cap = upper + og["clear"] + h["roof"]["slab"]
    roof, = book["volumes"]["bodies"]
    check(roof["angle"] == 0 and roof["ridge"] == 0.5 and roof["gable"] == 0.3,
          "H1-Giebel und Firstlage prüfen")
    y = [p["y"] for p in roof["ring"]]
    pitch = math.radians(roof["pitch"])
    ridge = upper + roof["z"] + 0.5 * (max(y) - min(y)) * math.tan(pitch)
    clearance = upper + roof["z"] - roof["depth"] / math.cos(pitch) - cap
    values = (cellar, upper, cap, ridge, clearance)
    check(all(abs(a - b) < 0.0005 for a, b in zip(values, (-2.88, 3.13, 6.03, 9.272, 0.02))),
          "H1-Höhen oder Traufbezug prüfen")
    print("EG und Gelände unverändert, 53 Objekte, 26 gültige Öffnungsbezüge")
    print("UG, OG, Dachplatte, First, Traufabstand in m", *(round(z, 3) for z in values))


if __name__ == "__main__":
    verify(*sys.argv[1:])
