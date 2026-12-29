"""ENE-01 und KUE-01 · Handrechnung zu Flächen je Grenzart, Lasten und Luft.

Rechnet unabhängig vom Programm nur mit den Entwurfsmaßen und
Grundrechenarten. Entstanden vor dem ersten Vergleich mit KIONOV.plan. Aufruf:
python Handrechnung.py > Pruefblatt.csv

Maßregel wie in der Raumhülle der Analyse: Wände im Achsmaß mal lichter Höhe,
Öffnungen abgezogen und eigens gezählt. Decken und Böden mit der lichten
Raumfläche, die Treppenöffnung ist kein Bauteil.
"""
import sys

sys.stdout.reconfigure(encoding="utf-8", newline="\n")
print("Kennung;Größe;Rechenweg;Sollwert;Einheit")


def zeile(kennung, name, weg, wert, einheit="m²"):
    print(f"{kennung};{name};{weg};{wert:.5f};{einheit}".replace(".", ","))
    return wert


# ---- Referenzwohnhaus, Neubau ohne Gelände. Keller unbeheizt, der Rest beheizt.
# Achsen 10 x 9 m, Anbau 4 x 4 m an der Ostseite.
H_UG = H_EG = 2.73
H_OG = 2.50
UMFANG = 2 * (10 + 9)
ANBAU = 4 + 4 + 4

# Öffnungen in Außenwänden
F2, FDK, F3 = 1.51 * 1.385, 1.01 * 1.385, 2.51 * 1.385
HAUSTUER, HEBE, FTUER, DURCHGANG = 1.135 * 2.26, 2.51 * 2.26, 1.01 * 2.26, 1.76 * 2.135
oeff_eg = zeile("O1", "Öffnungen EG an Außenluft", "4 F2 + 3 FDK + Hebeschiebe + Haustür",
                4 * F2 + 3 * FDK + HEBE + HAUSTUER)
oeff_og = zeile("O2", "Öffnungen OG", "4 F2 + 4 FDK + F3", 4 * F2 + 4 * FDK + F3)
oeff_an = zeile("O3", "Öffnungen Anbau", "F3 + Fenstertür", F3 + FTUER)

# Außenwände. Hinter der Ostwand steht auf 4 m der beheizte Anbau.
zeile("W1", "Außenwand EG an Außenluft brutto", "(38 - 4) * 2,73", (UMFANG - 4) * H_EG)
zeile("W2", "Außenwand OG brutto", "38 * 2,50", UMFANG * H_OG)
zeile("W3", "Außenwand Anbau brutto", "12 * 2,73", ANBAU * H_EG)
wand_eg = zeile("W4", "Außenwand EG ohne Öffnungen", "W1 - O1", (UMFANG - 4) * H_EG - oeff_eg)
wand_og = zeile("W5", "Außenwand OG ohne Öffnungen", "W2 - O2", UMFANG * H_OG - oeff_og)
wand_an = zeile("W6", "Außenwand Anbau ohne Öffnungen", "W3 - O3", ANBAU * H_EG - oeff_an)

# Lichte Räume
ug = 9.64 * 3.20 + 9.64 * 2.22 + 9.64 * 2.86
eg = 5.76 * 3.20 + 3.76 * 3.20 + 9.64 * 2.22 + 3.76 * 2.86 + 5.76 * 2.86
og = eg
an = 3.67 * 3.70
treppe = (4.32 - 3 * 0.27) * (1.00 + 2 * 0.05)

aussen = zeile("B1", "Beheizte Zone an Außenluft", "W4 + W5 + W6 + O1 + O2 + O3",
               wand_eg + wand_og + wand_an + oeff_eg + oeff_og + oeff_an)
zeile("B2", "Beheizte Zone an Erdreich", "Boden Anbau 3,67 * 3,70", an)
zeile("B3", "Decke zum Keller", "79,092 - 3,861 Treppenöffnung", eg - treppe)
zeile("B4", "Decken zum Dachraum", "79,092 + 13,579", og + an)
kalt = zeile("B5", "Beheizte Zone an unbeheizte Räume", "B3 + B4", eg - treppe + og + an)
zeile("B6", "Offene Treppe zum Keller, kein Bauteil", "(4,32 - 3 * 0,27) * 1,10", treppe)

kellerwand = zeile("K1", "Kellerwände", "38 * 2,73", UMFANG * H_UG)
zeile("K2", "Kellerboden", "30,848 + 21,4008 + 27,5704", ug)
zeile("K3", "Keller an Erdreich ohne Geländeangabe, Annahme", "K1 + K2", kellerwand + ug)
zeile("K4", "Keller an Nachbarzone", "wie B3", eg - treppe)

zeile("G1", "Gebäude an Außenluft", "B1", aussen)
zeile("G2", "Gebäude an Erdreich", "B2 + K3", an + kellerwand + ug)
zeile("G3", "Gebäude an unbeheizte Räume", "B5, die Kellerdecke zählt einmal", kalt)

# Bodenfläche wie im Raumbuch: ohne die Treppenöffnung im Boden von EG und OG.
zeile("V1", "Bodenfläche beheizte Zone", "79,092 + 13,579 + 79,092 - 2 * 3,861", eg + an + og - 2 * treppe)
zeile("V2", "Bodenfläche Kellerzone", "30,848 + 21,4008 + 27,5704", ug)
zeile("V3", "Volumen beheizte Zone", "(79,092 + 13,579) * 2,73 + 79,092 * 2,50",
      (eg + an) * H_EG + og * H_OG, "m³")
zeile("V4", "Volumen Kellerzone", "79,8192 * 2,73", ug * H_UG, "m³")

# Grenzfall Gelände: Oberfläche 1,00 m unter Fertigfußboden EG, Kellerboden -3,06.
erde = zeile("T1", "Kellerwand an Erdreich", "38 * (3,06 - 1,00)", UMFANG * (3.06 - 1.00))
zeile("T2", "Kellerwand an Außenluft", "K1 - T1", kellerwand - erde)
zeile("T3", "Keller an Erdreich", "K2 + T1", ug + erde)

# ---- Zwei Räume: Achsen 8 x 5 m, Trennwand bei x = 4 (0,20), außen 0,30, Höhe 2,50.
tuer = 0.885 * 2.01
zeile("Z1", "Raum A, lichte Fläche", "(4 - 0,15 - 0,10) * (5 - 0,30)", 3.75 * 4.70)
zeile("Z2", "Außenwand je Raum", "(4 + 4 + 5) * 2,50", 13 * 2.5)
zeile("Z3", "Trennwand ohne Tür", "5 * 2,50 - 0,885 * 2,01", 12.5 - tuer)
zeile("Z4", "Tür in der Trennwand", "0,885 * 2,01", tuer)
zeile("Z5", "Raum an Außenluft mit Dach", "Z2 + Z1", 32.5 + 17.625)
zeile("Z6", "Übergang je Zone und im Gebäude", "Z3 + Z4", 12.5)
zeile("Z7", "Gebäude an Außenluft", "2 * Z5", 2 * (32.5 + 17.625))
zeile("L1", "Innere Last Raum A", "Vorgabe", 120, "W")
zeile("L2", "Innere Last Raum B", "Vorgabe", 80, "W")
zeile("L3", "Innere Last Gebäude", "L1 + L2, unabhängig von den Zonen", 200, "W")
zeile("L4", "Zuluft Raum A, Überströmung, Abluft Raum B", "Vorgabe", 60, "m³/h")
zeile("L5", "Außenluft Raum A bei 0,5 je Stunde", "0,5 * 17,625 * 2,50", 0.5 * 17.625 * 2.5, "m³/h")
