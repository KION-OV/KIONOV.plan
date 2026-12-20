"""Unabhängige Gegenprobe für KIONOV.plan-Werkstattmappen mit ezdxf."""
from collections import defaultdict
import csv
from pathlib import Path
import sys
import ezdxf


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as file:
        yield from csv.DictReader(file, delimiter=";")


def check(folder):
    holes = defaultdict(list)
    for h in rows(folder / "Bohrungen.csv"):
        key = "BOHR_" + h["Seite"] + "_T" + h["Tiefe"]
        holes[h["Teil"]].append((key, int(h["U"]), int(h["V"]), int(h["Durchmesser"])))
    count = 0
    files = set()
    for part in rows(folder / "Teile.csv"):
        tag = part["ID"]
        assert tag.startswith("T") and tag[1:].isdigit() and tag not in files
        files.add(tag)
        doc = ezdxf.readfile(folder / (tag + ".dxf"))
        audit = doc.audit()
        assert not audit.errors and not audit.fixes and doc.units == 4, tag
        space = doc.modelspace()
        w, d = (int(part["Fertig_" + k]) for k in "UV")
        for axis in "UV":
            edges = sum(float(part["Kante_" + axis + "_" + side]) for side in ("min", "max"))
            assert abs(float(part["Roh_" + axis]) + edges - int(part["Fertig_" + axis])) < 1e-6
        corners = [(0, 0), (w, 0), (w, d), (0, d)]
        lines = [(line.dxf.start.xy, line.dxf.end.xy) for line in space.query("LINE")]
        assert len(lines) == 4
        for (start, end), a, b in zip(lines, corners, corners[1:] + corners[:1]):
            assert (start.x, start.y) == a and (end.x, end.y) == b, tag
        circles = [(c.dxf.layer, c.dxf.center.x, c.dxf.center.y, 2 * c.dxf.radius)
                   for c in space.query("CIRCLE")]
        assert sorted(circles) == sorted(holes.pop(tag, [])), tag
        assert len(space) == 4 + len(circles)
        count += len(circles)
    assert not holes and files == {file.stem for file in folder.glob("*.dxf")}
    print(folder.name, len(files), "Platten,", count, "Bohrungen, mm, keine Reparaturen")


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) < 2:
        raise SystemExit("Mindestens eine Mappe angeben und ohne -O starten.")
    for arg in sys.argv[1:]:
        check(Path(arg))
