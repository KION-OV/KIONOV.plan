"""IFC-09 · Gegenprüfung der vier Prüfdateien mit IfcOpenShell.

Aufruf: python Gegenpruefung.py <Ordner mit den Prüfdateien>
Die Sollwerte stehen in Schemata.md und stammen aus der Handrechnung.
"""
import math
import pathlib
import sys

import ifcopenshell
import ifcopenshell.geom
import ifcopenshell.util.element as element

# Klasse, Tag, untere Ecke, obere Ecke, Volumen (None: nur Grenzen)
SOLL = [
    ("IfcWall", "1", (0, -0.18, 0), (6, 0.18, 2.5), 4.8816),
    ("IfcWall", "2", (5.82, -4, 0), (6.18, 0, 2.5), 3.6),
    ("IfcWindow", "5", (2.012, -0.057, 0.912), (3.188, 0.025, 2.088), None),
    ("IfcSlab", "SLAB-0", (0, -4, -0.33), (6, 0, -0.11), 5.28),
    ("IfcCovering", "FLOOR-0", (0, -4, -0.11), (6, 0, 0), 2.64),
    ("IfcSlab", "ROOF-SLAB", (0, -4, 2.5), (6, 0, 2.7), 4.8),
    ("IfcFooting", "SF-1", (0, -0.325, -0.83), (6, 0.325, -0.33), 1.95),
    ("IfcFooting", "EF-1", (2.4, -2.5, -0.83), (3.6, -1.5, -0.33), 0.6),
    ("IfcDuctSegment", "S-3", (1, -1.1, 2.15), (4, -0.9, 2.25), 0.06),
    ("IfcAirTerminal", "N-2", (3.85, -1.15, 2.175), (4.15, -0.85, 2.225), 0.0045),
]
TOLERANZ = 0.0005


def einstellung():
    s = ifcopenshell.geom.settings()
    try:
        s.set("use-world-coords", True)
    except Exception:  # ältere Fassungen vor 0.8
        s.set(s.USE_WORLD_COORDS, True)
    return s


def messen(bauteil, s):
    # Die Form muss erhalten bleiben, sonst ist ihre Geometrie leer.
    form = ifcopenshell.geom.create_shape(s, bauteil)
    g = form.geometry
    p = [g.verts[i : i + 3] for i in range(0, len(g.verts), 3)]
    if not p:
        raise ValueError("keine Geometrie")
    lo = tuple(min(q[k] for q in p) for k in range(3))
    hi = tuple(max(q[k] for q in p) for k in range(3))
    v = 0.0
    for i in range(0, len(g.faces), 3):
        a, b, c = ([p[j][k] - lo[k] for k in range(3)] for j in g.faces[i : i + 3])
        v += (
            a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
        ) / 6
    return lo, hi, abs(v)


def pruefen(datei):
    f = ifcopenshell.open(str(datei))
    s = einstellung()
    fehler = []
    for klasse, tag, lo, hi, vol in SOLL:
        treffer = [e for e in f.by_type(klasse) if e.Tag == tag]
        if len(treffer) != 1:
            fehler.append(f"{klasse} {tag}: {len(treffer)} statt 1")
            continue
        try:
            a, b, v = messen(treffer[0], s)
        except (RuntimeError, ValueError) as grund:
            fehler.append(f"{klasse} {tag}: {grund}")
            continue
        if any(abs(x - y) > TOLERANZ for x, y in zip(a + b, lo + hi)):
            fehler.append(f"{klasse} {tag}: Grenzen {a} {b}")
        if vol is not None and abs(v - vol) > TOLERANZ:
            fehler.append(f"{klasse} {tag}: Volumen {v:.4f} statt {vol}")
        ort = element.get_container(treffer[0])
        if ort is None or not ort.is_a("IfcBuildingStorey"):
            fehler.append(f"{klasse} {tag}: kein Geschoss")
    for wand in f.by_type("IfcWall"):
        typ = element.get_type(wand)
        if typ is None or typ.Name != "Außenwand 36":
            fehler.append(f"IfcWall {wand.Tag}: Typ fehlt")
    bezug = f.by_type("IfcMapConversion")
    faktor = 0.9996 if "0,9996" in datei.name else 1.0
    if f.schema == "IFC4" and faktor != 1.0:
        if bezug:
            fehler.append("IFC4 mit Kartenfaktor enthält eine IfcMapConversion")
    elif len(bezug) != 1:
        fehler.append(f"{len(bezug)} Kartenbezüge statt 1")
    else:
        m = bezug[0]
        k = (m.Scale or 1) * (getattr(m, "FactorX", None) or 1)
        c, d = m.XAxisAbscissa, m.XAxisOrdinate
        # Planpunkt (1 | 2) liegt in IFC bei (1 | −2).
        ost = m.Eastings + k * (c * 1 - d * -2)
        nord = m.Northings + k * (d * 1 + c * -2)
        if max(abs(ost - 600000), abs(nord - 5200000), abs(m.OrthogonalHeight - 250)) > TOLERANZ:
            fehler.append(f"Kartenbezug {ost} {nord} {m.OrthogonalHeight}")
        if abs(k - faktor) > 1e-9 or abs(math.degrees(math.atan2(d, c)) - 30) > 1e-6:
            fehler.append("Faktor oder Drehung weicht ab")
    return fehler, {e.GlobalId: e.is_a() for e in f.by_type("IfcRoot")}


def main():
    dateien = sorted(pathlib.Path(sys.argv[1]).glob("Pruefhaus-*.ifc"))
    if len(dateien) != 4:
        sys.exit(f"{len(dateien)} statt 4 Prüfdateien gefunden")
    print("IfcOpenShell", ifcopenshell.version)
    ids, gut = [], True
    for d in dateien:
        fehler, kennungen = pruefen(d)
        ids.append(kennungen)
        gut &= not fehler
        print(d.name, "ohne Abweichung" if not fehler else "")
        for z in fehler:
            print("  ", z)
    gleich = all(i == ids[0] for i in ids)
    print("GlobalIds und Klassen gleich:", "ja" if gleich else "nein")
    sys.exit(0 if gut and gleich else 1)


if __name__ == "__main__":
    main()
