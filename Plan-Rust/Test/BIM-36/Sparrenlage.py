"""BIM-36 · Unabhängige Gegenrechnung der Sparrenlage mit Auswechslungen.

Rechnet ohne PLAN. Jede Achse wird in Schritten von 0,1 mm abgetastet,
gezählt wird, was nicht in einer Öffnung liegt.
Aufruf: python Sparrenlage.py
"""
from math import ceil, hypot, sqrt

H = 1e-4


def achsen(laenge, abstand):
    n = ceil(laenge / abstand - 1e-9)
    return [laenge * i / n for i in range(n + 1)]


def lauf(s, stufen, loecher):
    """Zahl und wahre Länge der Stücke einer Achse. Stufe: (t0, t1, Steigung)."""
    anzahl = summe = 0
    for t0, t1, k in stufen:
        vorher = False
        for i in range(round((t1 - t0) / H)):
            t = t0 + (i + 0.5) * H
            frei = not any(a < s < b and u < t < o for a, b, u, o in loecher)
            anzahl += frei and not vorher
            summe += H * sqrt(1 + k * k) if frei else 0
            vorher = frei
    return anzahl, summe


def dach(name, ax, stufen, loecher):
    """Zwei gleiche Seiten, die Öffnungen liegen auf einer davon."""
    teile = [lauf(s, stufen, loecher) for s in ax] + [lauf(s, stufen, []) for s in ax]
    wechsel = 0
    for a, b, *_ in loecher:
        if any(a < s < b for s in ax):
            wechsel += 2 * (min(s for s in ax if s >= b) - max(s for s in ax if s <= a))
    n, l = sum(x[0] for x in teile), sum(x[1] for x in teile)
    print(f"{name:34} {n:4d} Sparren {l:9.3f} m   Wechsel {wechsel:6.3f} m")


m = achsen(10, 0.7)
mansard = [(0, 1, 2), (1, 4, 2 / 3)]
hinten = 0.2 + 1 / (2 - 0.25)
dach("Mansarddach", m, mansard, [])
dach("Mansarddach, Gaube bei 5,00", m, mansard, [(4.2, 5.8, 0.2, hinten)])
dach("Mansarddach, Gaube bei 4,00", m, mansard, [(3.2, 4.8, 0.2, hinten)])


def fenster(s):
    return s - 0.39, s + 0.39, 1.44, 2.56


a = achsen(10, 1)
sattel = [(0, 4, 0.75)]
dach("Satteldach", a, sattel, [])
dach("Satteldach, Fenster bei 5,00", a, sattel, [fenster(5)])
dach("Satteldach, Fenster bei 5,50", a, sattel, [fenster(5.5)])
dach("Satteldach, Fenster 3,00 und 5,00", a, sattel, [fenster(3), fenster(5)])
# Zwei Fenster ohne durchlaufenden Sparren dazwischen teilen sich die Wechsel.
dach("Satteldach, Fenster 4,00 und 5,00", a, sattel, [(3.61, 5.39, 1.44, 2.56)])

grat = 3 * 4 / 5
print("Zeltdach, Stücke der Achse 3,00:", round(0.84 / 0.8, 3), round((grat - 1.96) / 0.8, 3))
print("Zeltdach, oberer Wechsel:", round(4 - 1.96 * 5 / 4, 3))
print("Zeltdach, Einzugsbreite am Grat:", round(80 / 8 / hypot(5, 4), 3))
