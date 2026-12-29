"""ENE-03 · Handrechnung zu Anschlusslängen und Wärmebrücken.

Rechnet unabhängig vom Programm nur mit den Entwurfsmaßen und
Grundrechenarten. Entstanden vor dem ersten Vergleich mit KIONOV.plan. Aufruf:
python Handrechnung.py > Pruefblatt.csv

Längen im Achsmaß, Laibungen und Stürze im Öffnungsmaß. Unter einer
bodentiefen Öffnung zählt nur die Schwelle, nicht zusätzlich der Rand darunter.
Die Kennwerte ψ sind frei gewählt und kein Beleg für eine Ausführung.
"""
import sys
from math import cos, radians, tan

sys.stdout.reconfigure(encoding="utf-8", newline="\n")
print("Kennung;Größe;Rechenweg;Sollwert;Einheit")


def zeile(kennung, name, weg, wert, einheit="m"):
    print(f"{kennung};{name};{weg};{wert:.5f};{einheit}".replace(".", ","))
    return wert


# ---- Referenzwohnhaus mit unbeheiztem Keller. Achsen 10 x 9 m, Anbau 4 x 4 m
# an der Ostseite, OG nur über dem Haupthaus. EG und Anbau 2,73 m, OG 2,50 m.
zeile("S1", "Sockel Anbau", "3 * 4 - 1,01 Fenstertür", 12 - 1.01)
zeile("S2", "Deckenrand zum Keller", "38 - 4 - 2,51 Hebeschiebe - 1,135 Haustür", 34 - 2.51 - 1.135)
zeile("S3", "Kellerwand unter dem Anbau", "4", 4)
zeile("S4", "Deckenrand zwischen EG und OG", "38 - 4", 34)
zeile("S5", "Anbaudach an der Ostwand", "4", 4)
zeile("S6", "Traufe", "2 * 10 + 4 am Anbau", 24)
zeile("S7", "Ortgang", "2 * 9 + 2 * 4 am Anbau", 26)
zeile("S8", "First in der gedämmten Hülle", "0, das Dach ist ungedämmt", 0)
zeile("E1", "Außenecken", "(4 + 2) * 2,73 + 4 * 2,50", 26.38)
zeile("E2", "Innenecken", "2 * 2,73", 5.46)
zeile("E3", "Einbindende Innenwände", "7 * 2,73 + 6 * 2,50", 34.11)
FENSTER = 8 * 1.51 + 7 * 1.01 + 2 * 2.51
zeile("F1", "Fenstersturz", "8 * 1,51 + 7 * 1,01 + 2 * 2,51 + 2,51 + 1,01", FENSTER + 3.52)
zeile("F2", "Fensterbank", "8 * 1,51 + 7 * 1,01 + 2 * 2,51", FENSTER)
zeile("F3", "Schwelle an bodentiefen Fenstern", "2,51 + 1,01", 3.52)
zeile("F4", "Fensterlaibung", "17 * 2 * 1,385 + 2 * 2 * 2,26", 17 * 2 * 1.385 + 4 * 2.26)
zeile("F5", "Türsturz", "1,135", 1.135)
zeile("F6", "Türschwelle", "1,135", 1.135)
zeile("F7", "Türlaibung", "2 * 2,26", 4.52)

# ---- Zwei Räume: Achsen 8 x 5 m, Trennwand bei x = 4, Höhe 2,50 m.
zeile("Z1", "Sockel", "2 * (8 + 5)", 26)
zeile("Z2", "Dachrand", "2 * (8 + 5)", 26)
zeile("Z3", "Außenecken", "4 * 2,50", 10)
zeile("Z4", "Einbindende Innenwand", "2 * 2,50", 5)
huelle = 26 * 2.5 + 4 * 17.625
zeile("P1", "Pauschale mit 0,10 W/(m²K)", "(26 * 2,50 + 4 * 17,625) * 0,10", huelle * 0.10, "W/K")
zeile("P2", "Pauschale mit 0,05 W/(m²K)", "135,5 * 0,05", huelle * 0.05, "W/K")
zeile("P3", "Belegt nur der Sockel mit 0,10 W/(mK)", "26 * 0,10", 2.6, "W/K")
zeile("P4", "Alle Anschlüsse belegt", "26 * 0,10 + 26 * 0,08 - 10 * 0,05 + 5 * 0,02",
      26 * 0.10 + 26 * 0.08 - 10 * 0.05 + 5 * 0.02, "W/K")

# ---- Dieselben Räume unter einem gedämmten Satteldach mit 28°, First bei
# y = 2,50 m. Traufe oben auf 3,52 m, 0,24 m dick, 0,50 m Überstand.
T, C = tan(radians(28)), cos(radians(28))
ecke = 3.52 - 0.24 / C + 0.5 * T
zeile("D1", "First", "4 + 4", 8)
zeile("D2", "Traufe", "2 * 8", 16)
zeile("D3", "Ortgang", "4 * 2,50 / cos 28°", 10 / C)
zeile("D4", "Außenecken bis zur Dachunterseite", "4 * (3,52 - 0,24 / cos 28° + 0,5 * tan 28°)", 4 * ecke)

# ---- Prüfhaus der Balkone: 22 x 12 m, vier Geschosse. Balkon 4 m breit auf der
# Decke über dem untersten Geschoss, davor eine 1,00 m breite Tür.
zeile("B1", "Balkonplatte", "4,00 - 1,00", 3)
zeile("B2", "Schwelle über der Balkonplatte", "1,00", 1)
zeile("B3", "Deckenrand", "3 * 68 - 4", 200)

# ---- Laufende Energieanzeige, Fall aus LIVE-03: Achsen 10,48 x 4,36 m, zwei
# Räume, Höhe 2,50 m, ein Fenster 1,50 x 1,20 m, 20 °C innen, -12 °C außen.
umfang = 2 * (10.48 + 4.36)
flaeche = umfang * 2.5 + 80
ohne = 1125.0163  # Test/LIVE-03/Pruefblatt.csv, Wärmeverlust Gebäude
rat = 82.2897  # ebenda, Rat Außenwände im Ausgangsfall
pausch = zeile("L1", "Pauschale", "(2 * 14,84 * 2,50 + 80) * 0,10", flaeche * 0.10, "W/K")
zeile("L2", "Pauschale bei 32 K", "L1 * 32", pausch * 32, "W")
zeile("L3", "Wärmeverlust mit Pauschale", "1125,0163 + L2", ohne + pausch * 32, "W")
zeile("L4", "Nach dem Rat Außenwände", "L3 - 82,2897", ohne + pausch * 32 - rat, "W")
belegt = umfang * 0.10 * 2 - 10 * 0.05 + 5 * 0 + 1.5 * 0.05 * 2 + 2.4 * 0.04
zeile("L5", "Alle Anschlüsse belegt",
      "29,68 * 0,10 + 29,68 * 0,10 - 10 * 0,05 + 5 * 0 + 1,5 * 0,05 + 1,5 * 0,05 + 2,4 * 0,04", belegt, "W/K")
zeile("L6", "Wärmeverlust mit belegten Anschlüssen", "1125,0163 + L5 * 32", ohne + belegt * 32, "W")
