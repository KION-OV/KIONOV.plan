"""ENE-02 · Handrechnung zu Hüllflächen mit Orientierung und Neigung.

Rechnet unabhängig vom Programm nur mit den Entwurfsmaßen und
Grundrechenarten. Entstanden vor dem ersten Vergleich mit KIONOV.plan. Aufruf:
python Handrechnung.py > Pruefblatt.csv

Maßregel wie in der Raumhülle: Wände im Achsmaß mal lichter Höhe, Öffnungen
abgezogen und eigens gezählt. Decken und Böden mit der lichten Raumfläche.
Neigung: 0° Decke oder Dach, 90° Wand, 180° Boden. Im Plan liegt Nord oben.
"""
import sys
from math import cos, radians, tan

sys.stdout.reconfigure(encoding="utf-8", newline="\n")
print("Kennung;Größe;Rechenweg;Sollwert;Einheit")


def zeile(kennung, name, weg, wert, einheit="m²"):
    print(f"{kennung};{name};{weg};{wert:.5f};{einheit}".replace(".", ","))
    return wert


# ---- Referenzwohnhaus mit unbeheiztem Keller. Achsen 10 x 9 m, Anbau 4 x 4 m
# an der Ostseite. EG und Anbau 2,73 m, OG 2,50 m hoch.
F2, FDK, F3 = 1.51 * 1.385, 1.01 * 1.385, 2.51 * 1.385
HAUSTUER, HEBE, FTUER = 1.135 * 2.26, 2.51 * 2.26, 1.01 * 2.26
nord = zeile("N1", "Nord brutto", "10 * 2,73 + 10 * 2,50 + 4 * 2,73", 27.3 + 25 + 10.92)
ost = zeile("O1", "Ost brutto", "(9 - 4) * 2,73 + 9 * 2,50 + 4 * 2,73", 13.65 + 22.5 + 10.92)
sued = zeile("S1", "Süd brutto", "wie Nord", 27.3 + 25 + 10.92)
west = zeile("W1", "West brutto", "9 * 2,73 + 9 * 2,50", 24.57 + 22.5)
no = zeile("N2", "Öffnungen Nord", "6 F2", 6 * F2)
oo = zeile("O2", "Öffnungen Ost", "2 FDK + F3", 2 * FDK + F3)
so = zeile("S2", "Öffnungen Süd", "2 F2 + F3 + Hebeschiebe + Fenstertür", 2 * F2 + F3 + HEBE + FTUER)
wo = zeile("W2", "Öffnungen West", "5 FDK + Haustür", 5 * FDK + HAUSTUER)
zeile("N3", "Wand Nord ohne Öffnungen", "N1 - N2", nord - no)
zeile("O3", "Wand Ost ohne Öffnungen", "O1 - O2", ost - oo)
zeile("S3", "Wand Süd ohne Öffnungen", "S1 - S2", sued - so)
zeile("W3", "Wand West ohne Öffnungen", "W1 - W2", west - wo)
eg = 5.76 * 3.20 + 3.76 * 3.20 + 9.64 * 2.22 + 3.76 * 2.86 + 5.76 * 2.86
anbau, treppe = 3.67 * 3.70, (4.32 - 3 * 0.27) * 1.10
ug = 9.64 * (3.20 + 2.22 + 2.86)
aussen = zeile("H1", "Beheizte Hülle an Außenluft", "N1 + O1 + S1 + W1", nord + ost + sued + west)
erde = zeile("H2", "Beheizte Hülle an Erdreich", "Boden Anbau 3,67 * 3,70", anbau)
keller = zeile("H3", "Decke zum unbeheizten Keller, einmal", "79,092 - 3,861 Treppenöffnung", eg - treppe)
dach = zeile("H4", "Decken zum Dachraum", "79,092 + 13,579", eg + anbau)
huelle = zeile("H5", "Beheizte Hülle", "H1 + H2 + H3 + H4", aussen + erde + keller + dach)
zeile("H6", "davon Neigung 0°", "H4", dach)
zeile("H7", "davon Neigung 90°", "H1", aussen)
zeile("H8", "davon Neigung 180°", "H2 + H3", erde + keller)
kalt = zeile("H9", "Kellerwände und Kellerboden", "38 * 2,73 + 79,8192", 38 * 2.73 + ug)
zeile("H10", "Alle Hüllflächen", "H5 + H9, die Kellerdecke zählt einmal", huelle + kalt)

# ---- Zwei Räume: Achsen 8 x 5 m, Trennwand bei x = 4, Höhe 2,50 m, je 17,625 m²
# licht. In Z1 bis Z5 ist das Bad unbeheizt.
zeile("Z1", "Wohnen Nord", "4 * 2,50", 10)
zeile("Z2", "Wohnen West", "5 * 2,50", 12.5)
zeile("Z3", "Wohnen an unbeheizt mit Tür", "5 * 2,50", 12.5)
zeile("Z4", "Tür in der Trennwand", "0,885 * 2,01", 0.885 * 2.01)
zeile("Z5", "Hülle Wohnen", "10 + 12,5 + 10 + 12,5 + 2 * 17,625", 80.25)
zeile("Z6", "Hülle, beide Räume beheizt", "26 * 2,50 + 4 * 17,625", 135.5)
zeile("Z7", "Leitwert Außenwände mit 0,20 W/(m²K)", "65 * 0,20", 13, "W/K")
zeile("Z8", "Azimut der Nordwand bei Nordwinkel 30°", "360 - 30", 330, "°")

# ---- Dieselben zwei Räume unter einem gedämmten Satteldach mit 28°, First bei
# y = 2,50 m. Umriss -0,5 bis 8,5 und -0,5 bis 5,5 m, Traufe oben auf 3,52 m,
# 0,24 m dick.
T, C = tan(radians(28)), cos(radians(28))
unten = 3.52 - 0.24 / C
wand = zeile("D1", "Dachunterseite über der Längswand", "3,52 - 0,24 / cos 28° + 0,5 * tan 28°", unten + 0.5 * T, "m")
first = zeile("D2", "Dachunterseite am First", "3,52 - 0,24 / cos 28° + 3 * tan 28°", unten + 3 * T, "m")
zeile("D3", "Längswand Nord oder Süd", "8 * D1", 8 * wand)
zeile("D4", "Giebelwand Ost oder West", "5 * (D1 + D2) / 2", 5 * (wand + first) / 2)
haelfte = zeile("D5", "Dachhälfte nach Nord oder Süd", "17,625 / cos 28°", 17.625 / C)
zeile("D6", "Hülle", "2 * (D3 + D4 + D5) + 35,25", 2 * (8 * wand + 5 * (wand + first) / 2 + haelfte) + 35.25)
