"""LIVE-03 · Handrechnung zum Abnahmefall.

Rechnet unabhängig vom Programm nur mit Maßen, Schichten und Grundrechenarten.
Entstanden vor dem ersten Vergleich mit KIONOV.plan. Aufruf:
python Handrechnung.py > Pruefblatt.csv
"""
import sys

sys.stdout.reconfigure(encoding="utf-8", newline="\n")
print("Größe;Rechenweg;Sollwert;Einheit")


def zeile(name, weg, wert, einheit):
    print(f"{name};{weg};{wert:.4f};{einheit}".replace(".", ","))
    return wert


# Zwei Räume 5,00 x 4,00 m licht, 2,50 m hoch. Außenwände 360 mm, Innenwand 120 mm.
L = 0.18 + 5.00 + 0.06          # Achsmaß eines Raums in Längsrichtung
B = 0.18 + 4.00 + 0.18          # Achsmaß in Querrichtung
H = 2.50
RAUM = 5.00 * 4.00
nord = zeile("Wand Nord je Raum", "5,24 x 2,50", L * H, "m²")
seite = zeile("Wand Seite je Raum", "4,36 x 2,50", B * H, "m²")


def u_wand(daemmung):
    return 1 / (0.13 + 0.04 + 0.010 / 0.8 + daemmung / 0.036 + 0.175 / 0.42 + 0.015 / 0.7)


def fenster(b, h):
    """Flächenanteile von Glas und Rahmen mit Randverbund. Fläche und U-Wert."""
    r, a = 0.095, b * h
    gb, gh = b - 2 * r, h - 2 * r
    glas = gb * gh
    return a, (0.61 * glas + 1.05 * (a - glas) + 0.038 * 2 * (gb + gh)) / a


def u_dach(daemmung):
    return 1 / (0.10 + 0.04 + 0.045 / 1.6 + 0.005 / 0.2 + daemmung / 0.035 + 0.001 / 0.25 + 0.200 / 2.2 + 0.015 / 0.7)


u_boden = 1 / (0.17 + 0.140 / 0.035 + 0.004 / 0.2 + 0.250 / 2.2 + 0.025 / 0.04 + 0.065 / 1.4 + 0.012 / 1.1)
u_innen = 1 / (0.13 + 0.13 + 2 * 0.010 / 0.71 + 0.100 / 0.98)
uw = zeile("U Außenwand", "1/(0,17 + 0,010/0,8 + 0,160/0,036 + 0,175/0,42 + 0,015/0,7)", u_wand(0.160), "W/(m²K)")
uw4 = zeile("U Außenwand mit 4 cm mehr Dämmung", "Dämmung 0,200 statt 0,160", u_wand(0.200), "W/(m²K)")
af, uf = fenster(1.50, 1.20)
af2, uf2 = fenster(2.50, 1.20)
zeile("U Fenster 1,50 x 1,20", "Glas 0,61, Rahmen 1,05 mit 95 mm, Rand 0,038", uf, "W/(m²K)")
zeile("U Fenster 2,50 x 1,20", "wie oben", uf2, "W/(m²K)")
ud = zeile("U Dach", "Warmdach mit 220 mm Dämmung", u_dach(0.220), "W/(m²K)")
ud4 = zeile("U Dach mit 4 cm mehr Dämmung", "260 mm Dämmung", u_dach(0.260), "W/(m²K)")
zeile("U Boden", "Bodenplatte mit 140 mm Dämmung", u_boden, "W/(m²K)")
zeile("U Innenwand", "100 mm Mauerwerk, zweimal 10 mm Putz", u_innen, "W/(m²K)")

DT = 20 - (-12)
FB = 0.6                        # Boden zum Erdreich


def huelle(a_f, u_f, u_w):
    """Leitwert beider Räume in W/K. Das Fenster verdrängt Wandfläche."""
    wand = 4 * nord + 2 * seite - a_f
    return wand * u_w, a_f * u_f, 2 * RAUM * ud, 2 * RAUM * u_boden * FB


h0 = huelle(af, uf, uw)
zeile("Leitwert Außenwände", "(4 x 13,10 + 2 x 10,90 - 1,80) x U", h0[0], "W/K")
zeile("Leitwert Fenster", "1,80 x U", h0[1], "W/K")
zeile("Leitwert Dach", "40,00 x U", h0[2], "W/K")
zeile("Leitwert Boden", "40,00 x U x 0,6", h0[3], "W/K")
hs = zeile("Leitwert Hülle", "Summe", sum(h0), "W/K")
zeile("Hüllverlust bei -12 °C", "Leitwert x 32 K", hs * DT, "W")
luft_raum = zeile("Lüftung je Raum", "0,5/h x 50 m³ x 0,34 Wh/(m³K)", 0.5 * RAUM * H * 0.34, "W/K")
luft = zeile("Lüftung Gebäude", "0,25/h x 100 m³ x 0,34 Wh/(m³K)", 0.25 * 2 * RAUM * H * 0.34, "W/K")
zeile("Wärmeverlust Gebäude je Grad", "Hülle + Lüftung", hs + luft, "W/K")
zeile("Wärmeverlust Gebäude bei -12 °C", "x 32 K", (hs + luft) * DT, "W")

rest = RAUM * ud + RAUM * u_boden * FB + luft_raum
wand1 = 2 * nord + seite
links = zeile("Heizlast Raum mit Fenster", "Wand, Fenster, Dach, Boden, Luft x 32 K", ((wand1 - af) * uw + af * uf + rest) * DT, "W")
rechts = zeile("Heizlast Raum ohne Fenster", "Wand, Dach, Boden, Luft x 32 K", (wand1 * uw + rest) * DT, "W")

# Eine Wand mitten im linken Raum. Seine Fläche reicht dann bis zu den Wandachsen.
achse = L * B
zeile("Raum mit Fenster bis zu den Wandachsen", "5,24 x 4,36", achse, "m²")
zeile("Heizlast Raum mit Fenster und freier Wand", "Dach, Boden und Luft mit 22,85 m² statt 20,00 m²", ((wand1 - af) * uw + af * uf + achse * (ud + u_boden * FB + 0.5 * H * 0.34)) * DT, "W")

# Zwei Wirkungen, getrennt und zusammen.
h1 = huelle(af2, uf2, uw)
h2 = huelle(af2, uf2, uw4)
d1 = zeile("Fenster 1,00 m breiter", "neuer minus alter Leitwert x 32 K", (sum(h1) - hs) * DT, "W")
d2 = zeile("Danach 4 cm mehr Wanddämmung", "Wandfläche x (U neu - U alt) x 32 K", (h2[0] - h1[0]) * DT, "W")
# Die Wandachsen bleiben stehen. Jeder Raum verliert 2 cm je Außenwand und misst
# danach 4,98 x 3,96 m. Damit schrumpfen auch Dach und Boden.
kleiner = 4.98 * 3.96 - RAUM
d3 = zeile("Kleinere Räume durch dickere Wände", "2 x (4,98 x 3,96 - 20,00) x (U Dach + 0,6 x U Boden) x 32 K", 2 * kleiner * (ud + u_boden * FB) * DT, "W")
zeile("Beide Schritte zusammen", "Summe der drei Wirkungen", d1 + d2 + d3, "W")
zeile("Rat Außenwände im Ausgangsfall", "Wandfläche x (U alt - U neu) x 32 K", (4 * nord + 2 * seite - af) * (uw - uw4) * DT, "W")
zeile("Rat Dach im Ausgangsfall", "40,00 x (U alt - U neu) x 32 K", 2 * RAUM * (ud - ud4) * DT, "W")

# Raum ohne Fenster als Bad mit 24 °C, Erdreich bei 20 - 0,6 x 32 = 0,8 °C.
aussen = (wand1 * uw + RAUM * ud + luft_raum) * 36 + RAUM * u_boden * 23.2
trenn = zeile("Trennwand zum Bad", "4,36 x 2,50 x U x 4 K", seite * u_innen * 4, "W")
zeile("Heizlast als Bad mit 24 °C", "36 K außen, 23,2 K zum Boden, dazu Trennwand", aussen + trenn, "W")
zeile("Nachbarraum neben dem Bad", "bisherige Heizlast minus Trennwand", links - trenn, "W")
