"""BIM-38 · Handrechnung zum Abnahmefall. Unabhaengig vom Programm.
Aufruf: python Handrechnung.py"""
from math import sqrt, tan, radians, cos

def feld(b, l, felder, reihen, sprosse, rand):
    """Dachflaeche, Glas, Rahmen und Laenge der Sprossen in der Dachebene."""
    lb = b - 2 * rand - (felder - 1) * sprosse
    ll = l - 2 * rand - (reihen - 1) * sprosse
    dach, glas = b * l, lb * ll
    sprossen = (felder - 1) * (l - 2 * rand) + (reihen - 1) * lb
    return dach, glas, dach - glas, sprossen, (b - 2 * rand) * (l - 2 * rand)

def zeile(name, *w):
    print(f"{name:44s}" + "  ".join(f"{x:.6f}" for x in w))

print("Vordach 2,40 x 1,20 m, 5 Grad")
l = 1.20 / cos(radians(5))
zeile("Laenge in der Dachflaeche", l)
zeile("Dach, Glas, Rahmen, Sprossen, Behang", *feld(2.40, l, 3, 1, 0.05, 0.05))
zeile("Unterkante vorn bei Anschluss 2,40", 2.40 - 1.20 * tan(radians(5)))
zeile("Einzugsflaeche im Grundriss", 2.40 * 1.20)

def wintergarten(b, t=3.00, an=2.65, tr=2.20, wand=0.10):
    print(f"Wintergarten {b:.2f} x {t:.2f} m")
    l = sqrt(t * t + (an - tr) ** 2)
    zeile("Laenge des Glasdachs", l)
    zeile("Dach, Glas, Rahmen, Sprossen, Behang", *feld(b, l, 4, 2, 0.06, 0.08))
    a = t * (an - tr) / 2
    r = 2 * a / (t + (an - tr) + l)          # Inkreisradius
    g = a * ((r - 0.05) / r) ** 2            # Rahmen 5 cm ringsum
    zeile("Giebel je Seite: Flaeche, Glas, Rahmen", a, g, a - g)
    netto = (b - 2 * wand) * (t - wand)
    m = an - (an - tr) / t * (t - wand) / 2  # Hoehe in Raummitte
    zeile("Raum: Flaeche, mittlere Hoehe, Volumen", netto, m, netto * m)
    zeile("Bodenplatte: Flaeche, Volumen bei 0,20", b * t, b * t * 0.20)
    # Oeffnungen: seitlich 0,15 ab Aussenecke, Sockel 0, Riegel oben 0,10
    ho = tr - 0.10
    vorn, seite = (b - 0.30) * ho, (t - 0.15 - 0.05) * ho
    zeile("Verglasung vorn, je Seite (Rohbau)", vorn, seite)
    print()
wintergarten(4.00)
wintergarten(5.00)

print("Lichtband 1,20 x 4,80 m")
zeile("Dach, Glas, Rahmen, Sprossen, Behang", *feld(1.20, 4.80, 1, 4, 0.06, 0.06))
zeile("Flachdach 10 x 8 m netto", 10 * 8 - 1.20 * 4.80)
zeile("Dasselbe in der Dachebene bei 2 % Gefaelle", 10 * 8 * sqrt(1 + 0.02**2) - 1.20 * 4.80)

print("\nVerglasung der Waende: Stock 7 cm, Fuge 1 cm seitlich und oben, Pfosten 7 cm")
def wand(b, t=3.00, tr=2.20):
    lh = tr - 0.10 - 0.01 - 2 * 0.07
    vorn = (b - 0.30 - 0.02 - 0.14) * lh               # schiebend, ohne Pfosten
    seite = (t - 0.20 - 0.02 - 0.14 - 0.07) * lh       # fest und Kipp
    ansicht = (b + 2 * t) * tr
    zeile(f"Breite {b:.2f}: vorn, je Seite, Glas, Rahmen", vorn, seite, vorn + 2 * seite, ansicht - vorn - 2 * seite)
wand(4.00); wand(5.00)

print("\nHuelle: Bestandswand 0,40 m, lichte Hoehe 2,80 m, Anschluss 2,65 m")
zeile("Glasdach ueber dem Raum", 3.80 * 2.90 * sqrt(9 + 0.45**2) / 3)
zeile("Wand zum Haus unter dem Anschluss", 3.90 * 2.65)
zeile("Wandstreifen darueber an Aussenluft", 3.90 * 0.15)
