"""BIM-24 · Gegenprüfung der Dacheinbauten im IFC mit IfcOpenShell.

Aufruf: python Gegenpruefung.py <Ordner mit den Prüfdateien>
Die Dateien schreibt der ausgelassene Test ifc_pruefdateien_schreiben. Die
Sollwerte stammen aus der Handrechnung in Dacheinbau.md.
"""
import math
import pathlib
import sys

import ifcopenshell
import ifcopenshell.geom

N = 24  # Eine runde Öffnung ist ein 24-Eck mit der Fläche des Kreises.
# Dach: Fläche des betroffenen Dachkörpers und Summe aller Öffnungen, beide in
# der Dachebene. Am Satteldach sitzen alle drei Einbauten in derselben Hälfte.
DACH = {
    "Satteldach": (11 * 5.625, 1.092 + math.pi * 0.01 / 0.8 + 0.16 / 0.8),
    # Innen 11,28 × 7,28 m, 2 % Gefälle
    "Flachdach": (11.28 * 7.28 * math.hypot(1, 0.02), 2 * 1.44),
    "Plattendach": (
        11.28 * 7.28 * math.hypot(1, 0.02),
        1.44 + 0.84 + math.pi * 0.01 * math.hypot(1, 0.02),
    ),
}
# Dachplatte darunter: Fläche ohne Abzug, Öffnungen im Grundriss und Dicke
PLATTE = {"Plattendach": (88.0, 2.28 / math.hypot(1, 0.02) + math.pi * 0.01, 0.2)}
# Klasse, PredefinedType, Oberkante, füllt eine Öffnung
TEILE = {
    "Satteldach": [
        ("IfcWindow", "SKYLIGHT", 5.0, True),
        ("IfcBuildingElementProxy", None, 5.0, False),
        ("IfcChimney", None, 5.7, False),
    ],
    "Flachdach": [("IfcWindow", "LIGHTDOME", None, True), ("IfcDoor", "TRAPDOOR", None, True)],
    "Plattendach": [
        ("IfcWindow", "LIGHTDOME", None, True),
        ("IfcDoor", "TRAPDOOR", None, True),
        ("IfcBuildingElementProxy", None, None, False),
    ],
}


def form(teil, brutto=False):
    s = ifcopenshell.geom.settings()
    s.set("use-world-coords", True)
    s.set("disable-opening-subtractions", brutto)
    halten = ifcopenshell.geom.create_shape(s, teil)
    g = halten.geometry
    p = [tuple(g.verts[i : i + 3]) for i in range(0, len(g.verts), 3)]
    v = 0.0
    for i in range(0, len(g.faces), 3):
        a, b, c = (p[j] for j in g.faces[i : i + 3])
        v += (
            a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
        ) / 6
    return p, abs(v)


def pruefen(datei):
    f = ifcopenshell.open(str(datei))
    name = datei.stem.split("-")[0]
    fehler = []

    def soll(was, ist, wert, tol=0.002):
        print(f"  {was}: {ist:.4f}, Soll {wert:.4f}")
        if abs(ist - wert) > tol:
            fehler.append(was)

    # Öffnungen in Wänden gehören zu gewöhnlichen Fenstern und Türen.
    loecher = [
        r for r in f.by_type("IfcRelVoidsElement") if r.RelatingBuildingElement.is_a("IfcRoof")
    ]
    if len(loecher) != len(TEILE[name]):
        fehler.append(f"{len(loecher)} Öffnungen im Dach")
    brutto = netto = 0.0
    wirte = {r.RelatingBuildingElement.id(): r.RelatingBuildingElement for r in loecher}
    # Dicke aus dem Körper ohne Abzug, damit die Öffnungsfläche aus dem Abzug.
    for w in wirte.values():
        brutto += form(w, True)[1]
        netto += form(w)[1]
    flaeche, offen = DACH[name]
    dicke = brutto / flaeche
    soll("Öffnungsfläche", (brutto - netto) / dicke, offen)
    print(f"  Dicke des Dachs {dicke:.4f} m")
    if name in PLATTE:
        flaeche, offen, hoehe = PLATTE[name]
        platten = {
            r.RelatingBuildingElement.id(): r.RelatingBuildingElement
            for r in f.by_type("IfcRelVoidsElement")
            if (r.RelatedOpeningElement.Tag or "").startswith("P-")
        }
        if len(platten) != 1:
            fehler.append(f"{len(platten)} Dachplatten mit Öffnung")
        for p in platten.values():
            soll("Dachplatte ohne Abzug", form(p, True)[1], flaeche * hoehe)
            soll("Dachplatte mit Öffnungen", form(p)[1], (flaeche - offen) * hoehe)
    for klasse, art, oben, fuellt in TEILE[name]:
        treffer = [t for t in f.by_type(klasse) if art is None or t.PredefinedType == art]
        if len(treffer) != 1:
            fehler.append(f"{klasse} {len(treffer)}-mal")
            continue
        t = treffer[0]
        if bool(t.FillsVoids) != fuellt:
            fehler.append(f"{klasse} füllt eine Öffnung: {bool(t.FillsVoids)}")
        if not t.ContainedInStructure:
            fehler.append(f"{klasse} ohne Geschoss")
        p, _ = form(t)
        z = max(q[2] for q in p)
        if oben:
            soll(f"{klasse} Oberkante", z, oben)
        else:
            print(f"  {klasse} Oberkante: {z:.4f}")
    print(f"{datei.name}: " + ("ohne Abweichung" if not fehler else "ABWEICHUNG " + ", ".join(fehler)))
    return not fehler


if __name__ == "__main__":
    dateien = sorted(pathlib.Path(sys.argv[1]).glob("*dach-*.ifc"))
    if len(dateien) != 6:
        sys.exit(f"6 Dateien erwartet, {len(dateien)} gefunden")
    sys.exit(0 if all([pruefen(d) for d in dateien]) else 1)
