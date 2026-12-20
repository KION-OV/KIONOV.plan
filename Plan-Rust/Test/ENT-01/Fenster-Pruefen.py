"""Unabhängige Kontrolle der synthetischen Fensterbeispiele aus ENT-01."""
import json
import math
from pathlib import Path
import sqlite3
import sys
from contextlib import closing


def check(path):
    uri = path.resolve().as_uri() + "?mode=ro"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        if db.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
            raise ValueError("Projektdatei beschädigt")
        rows = db.execute("SELECT token, host, body FROM objects WHERE storey=0 ORDER BY local_id")
        objects = {token: (host, json.loads(body)) for token, host, body in rows}
    totals = {}
    for host, obj in objects.values():
        item = obj["item"]
        if item["kind"] != "window":
            continue
        wall = objects[host][1]["item"]
        opening = obj["parameters"]["opening"]
        if wall["kind"] != "wall" or item["host"] != wall["id"] or opening["host"]["token"] != host:
            raise ValueError("Wandzuordnung weicht ab")
        def xy(element, key):
            return complex(element[key]["x"], element[key]["y"])
        axis = xy(wall, "b") - xy(wall, "a")
        ends = [(xy(item, key) - xy(wall, "a")) / axis for key in ("a", "b")]
        if not all(abs(v.imag) < 1e-8 and 0 <= v.real <= 1 for v in ends):
            raise ValueError("Öffnung liegt außerhalb der Wandachse")
        width = abs(xy(item, "a") - xy(item, "b"))
        center = abs(sum(ends) * axis / 2)
        for key, value in (("center", center), ("width", width), ("sill", item["sill"]), ("height", item["height"])):
            if not math.isclose(value, opening[key], abs_tol=1e-8):
                raise ValueError(f"Falscher Parameter {key}")
        if not math.isclose(item["sill"] + item["height"], 2.4, abs_tol=1e-8):
            raise ValueError("Oberkante weicht von 2,40 m ab")
        totals[item["id"]] = width * item["height"]
    if len(totals) != 5:
        raise ValueError("Fünf Fenster erwartet")
    print(f"{path.name} · {len(totals)} Fenster · {sum(totals.values()):.3f} m² · alle Oberkanten 2,400 m")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("Mindestens eine synthetische Projektdatei angeben.")
    for name in sys.argv[1:]:
        check(Path(name))
