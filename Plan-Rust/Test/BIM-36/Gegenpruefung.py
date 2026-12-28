"""BIM-36 · Unabhängige Gegenrechnung der Dachformen über 10 x 8 m.

Rechnet ohne PLAN. Jede Form ist nur eine Höhenfunktion über dem Grundriss,
beim Tonnendach der echte Kreisbogen. Fläche und Inhalt kommen aus einem
Raster und stehen neben den Formeln der Handrechnung.
Aufruf: python Gegenpruefung.py
"""
from math import acos, asin, atan, cos, degrees, hypot, pi, sin, sqrt, tan

L, B = 10.0, 8.0
N = 400  # Rasterfelder je Richtung


def raster(h):
    dx, dy = L / N, B / N
    flaeche = inhalt = hoch = 0.0
    e = 1e-5
    for i in range(N):
        x = (i + 0.5) * dx
        for j in range(N):
            y = (j + 0.5) * dy
            z = h(x, y)
            gx = (h(x + e, y) - h(x - e, y)) / (2 * e)
            gy = (h(x, y + e) - h(x, y - e)) / (2 * e)
            flaeche += sqrt(1 + gx * gx + gy * gy) * dx * dy
            inhalt += z * dx * dy
            hoch = max(hoch, z)
    return flaeche, inhalt, hoch


def quer(y):
    return min(y, B - y)


def laengs(x):
    return min(x, L - x)


def zelt(x, y):
    return min(0.75 * quer(y), 0.6 * laengs(x))


def krueppelwalm(x, y):
    return min(quer(y), 2 + laengs(x))


def knick(d):
    return min(2 * d, 2 + 2 / 3 * (d - 1))


def mansard(x, y):
    return knick(quer(y))


def mansardwalm(x, y):
    return knick(min(quer(y), laengs(x)))


def shed(x, y):
    return 0.4 * (2.5 - x % 2.5)


R = 5.0


def tonne(x, y):
    return sqrt(R * R - (y - 4) ** 2) - 3


bogen = 2 * asin(4 / R)
soll = {
    "Zeltdach": (zelt, 50 + 20 * sqrt(1.36) * 2, 80.0, 3.0),
    "Krüppelwalmdach": (krueppelwalm, 80 * sqrt(2), 160 - 2 * 8 / 3, 4.0),
    "Mansarddach mit Giebeln": (mansard, 20 * sqrt(5) + 60 * sqrt(13) / 3, 200.0, 4.0),
    "Mansarddach abgewalmt": (mansardwalm, 32 * sqrt(5) + 48 * sqrt(13) / 3, 126 + 2 / 3 + 36, 4.0),
    "Sheddach, 4 Sheds": (shed, 80 * sqrt(1.16), 40.0, 1.0),
    "Tonnendach": (tonne, R * bogen * L, R * R / 2 * (bogen - sin(bogen)) * L, 2.0),
}
print(f"{'Form':26}{'Fläche m²':>22}{'Inhalt m³':>22}{'First m':>16}")
for name, (h, f, v, z) in soll.items():
    a, b, c = raster(h)
    print(f"{name:26}{f:11.4f}{a:11.4f}{v:11.4f}{b:11.4f}{z:8.3f}{c:8.3f}")
    assert abs(a - f) < 0.004 * f and abs(b - v) < 0.004 * v and abs(c - z) < 0.03

print("\nGrate")
print("Zelt             ", 4 * sqrt(5**2 + 4**2 + 3**2))
print("Krüppelwalm      ", 4 * sqrt(2**2 + 2**2 + 2**2))
print("Mansard abgewalmt", 4 * sqrt(1 + 1 + 4) + 4 * sqrt(3**2 + 3**2 + 2**2))

# Tonnendach als Kreisbogen, siehe Tonnendach.md.
phi = asin(4 / R)
print("\nTonnendach aus dem Kreis")
print("  Fläche", R * 2 * phi * L, "Inhalt", R * R / 2 * (2 * phi - sin(2 * phi)) * L, "Ortgang", 2 * R * 2 * phi)
r45 = 4 / sin(pi / 4)
print("  45° an der Traufe: Radius", r45, "Fläche", r45 * pi / 2 * L, "Inhalt", r45**2 / 2 * (pi / 2 - 1) * L, "First", r45 - 4)
print("  Überstand 0,50 m: Fläche", (R * 2 * phi + 2 * 0.5 / cos(phi)) * (L + 1), "Ortgang", 2 * (R * 2 * phi + 2 * 0.5 / cos(phi)))
print("  Pfeil über einer von 64 Sehnen", R * (1 - cos(phi / 64)), "m")
x = 4 - 2.030041
w = asin(x / R)
u, o = asin((x - 0.7 * cos(w)) / R), asin((x + 0.7 * cos(w)) / R)
print("  Dachfenster: Neigung", degrees(w), "Öffnung", 0.78 * R * (o - u), "bis First", R * u, "bis Traufe", R * (phi - o))
print("  Anteile", [0.78 * R * t for t in (o - phi / 2, phi / 8, phi * 3 / 8 - u)])
# Dieselbe Öffnung ohne Formel: Summe kleiner Sehnen.
n = 100000
sehnen = 0.0
for i in range(n):
    a, b = (R * sin(u) + (R * sin(o) - R * sin(u)) * k / n for k in (i, i + 1))
    sehnen += hypot(b - a, sqrt(R * R - b * b) - sqrt(R * R - a * a))
assert abs(0.78 * sehnen - 0.78 * R * (o - u)) < 1e-8

# Dachkörper aus der IFC-Datei, wenn der Leser jeden Bogen mit 5 Sehnen
# zeichnet. Die Unterseite steht dort schon in 64 Sehnen.
dicke = 0.389


def oben(x):
    return sqrt(R * R - x * x)


def unten(x):
    return oben(x) - dicke * R / oben(x)


def querschnitt(f, zahl):
    x = [R * sin(phi * (2 * i / zahl - 1)) for i in range(zahl + 1)]
    return sum((b - a) * (f(a) + f(b)) / 2 for a, b in zip(x, x[1:]))


print("  Volumen genau", R * 2 * phi * L * dicke, "mit 10 Sehnen oben", L * (querschnitt(oben, 10) - querschnitt(unten, 64)))

# Bis zum Kreisbogen galten 2 x 8 Sehnen als Sollwert. Sie teilen das Dach
# weiter in Dachkörper.
p = [(4 - R * sin(phi * (1 - i / 8)), R * (cos(phi * (1 - i / 8)) - cos(phi))) for i in range(9)]
sehnen = [(b[0] - a[0], b[1] - a[1]) for a, b in zip(p, p[1:])]
flaeche = 2 * L * sum(hypot(*s) for s in sehnen)
inhalt = 2 * L * sum((b[0] - a[0]) * (a[1] + b[1]) / 2 for a, b in zip(p, p[1:]))
print("\nTonnendach aus 16 Streifen: Fläche", flaeche, "Inhalt", inhalt)

# Dachfenster 780 x 1400 mm im Vieleck, Mitte im fünften Streifen von der Traufe.
m = (p[4][0] + p[5][0]) / 2
neigung = atan(sehnen[4][1] / sehnen[4][0])
halb = 0.7 * cos(neigung)
u, o = m - halb, m + halb
print("Dachfenster: Mitte", m, "Neigung", neigung * 57.29577951, "im Grundriss von", u, "bis", o)
summe = 0.0
for i, (a, b) in enumerate(zip(p, p[1:])):
    stueck = min(o, b[0]) - max(u, a[0])
    if stueck > 0:
        wahr = 0.78 * stueck * hypot(*sehnen[i]) / sehnen[i][0]
        summe += wahr
        print(f"  Streifen {i + 1}: {stueck:.6f} m im Grundriss, {wahr:.6f} m²")
print("  Öffnung", summe, "m²")

# Schleppgaube in der unteren Mansardfläche.
t0, h, ta, tb, br = 0.2, 1.0, 2.0, 0.25, 1.6
tief = h / (ta - tb)
print("\nSchleppgaube: Tiefe", tief, "Abzug", br * tief * sqrt(1 + ta * ta))
print("  Dach", br * tief * sqrt(1 + tb * tb), "Front", br * h, "Wangen", h * tief)
for name, tan_unten, hoehe in (("Knick 2,00 m", 2.0, 2.0), ("Knick 1,50 m", 2.0, 1.5), ("45°, Knick 2,00 m", 1.0, 2.0)):
    print(f"  {name}: Knick {hoehe / tan_unten:.6f} m, Gaube bis {t0 + h / (tan_unten - tb):.6f} m hinter der Traufe")
ab = br * h / (1 - tb) * sqrt(2)
print("  45°: Abzug", ab, "Dachfläche", 40 * sqrt(2) + 40 * sqrt(13) / 3 - ab)
