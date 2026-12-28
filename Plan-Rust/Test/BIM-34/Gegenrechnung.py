"""BIM-34 · Unabhängige Gegenrechnung zum Abnahmefall.

Rechnet nur aus den Entwurfsmaßen im Prüfblatt. Liest weder Programmcode noch
Programmausgaben. Höhen unter dem Dach werden streifenweise über die Raumtiefe
summiert, das Programm schneidet stattdessen Dachebenen mit Raumflächen.
Aufruf: python Gegenrechnung.py > Sollwerte.csv
"""
from math import cos, radians, sqrt, tan

# Entwurfsmaße in Metern. Achsen: x nach Osten, y nach Süden.
LX, LY = 15.0, 10.0      # Außenwandachsen
TA = 0.40                # Außenwand
TT = 0.24                # Wohnungstrennwand
TF, TK = 0.20, 0.10      # Flurwand, Technikwand
FLUR, TECHNIK, BC = 2.0, 8.0, 10.0  # Achsen: Flurwand, Technikwand, Trennwand B|C
LICHT = [2.67, 2.50]     # lichte Höhe EG, DG
BODEN = 0.33             # Rohplatte 0,22 und Aufbau 0,11, beide Geschosse
DACH_UNTEN = 0.50        # Dachunterseite in der Außenflucht über Fußboden DG
DACHDICKE = 0.415        # Schichten des Dachtyps quer zur Dachfläche, 45 Grad
LOCH = 1.00 * 2.80       # Treppenöffnung im DG
LAUF = 0.90 * 4.20       # Treppenlauf im EG
BALKON = 1.50 * 4.00

innen_x = LX - TA
innen_y = LY - TA


def eg(ab):
    """Lichte Raumflächen im Erdgeschoss, `ab` ist die Achse der Trennwand A|B."""
    tiefe_flur = FLUR - TF / 2 - TA / 2
    tiefe = LY - TA / 2 - FLUR - TF / 2
    return {
        "Flur": (TECHNIK - TK / 2 - TA / 2) * tiefe_flur,
        "Technik": (BC - TT / 2 - TECHNIK - TK / 2) * tiefe_flur,
        "A": (ab - TT / 2 - TA / 2) * tiefe,
        "B": (BC - TT / 2 - ab - TT / 2) * tiefe,
        "C": (LX - TA / 2 - BC - TT / 2) * innen_y,
    }


def hoehe(y):
    """Dachunterseite über Fußboden DG, 45 Grad, First in Hausmitte."""
    return DACH_UNTEN + min(y, LY - y) + TA / 2


def zonen(breite, schritt=0.001):
    """Grundfläche im DG nach Höhe: unter 1 m, bis 2 m, ab 2 m, ab lichter Höhe."""
    out = [0.0, 0.0, 0.0, 0.0]
    n = round(innen_y / schritt)
    for i in range(n):
        h = hoehe(TA / 2 + (i + 0.5) * schritt)
        a = breite * schritt
        out[0 if h < 1 else 1 if h < 2 else 2] += a
        if h >= LICHT[1]:
            out[3] += a
    return out


def zeile(gruppe, groesse, wert, einheit="m²"):
    print(f"{gruppe};{groesse};{wert:.4f};{einheit}".replace(".", ","))


print("Gruppe;Größe;Sollwert;Einheit")
bgf = (LX + TA) * (LY + TA)
for fall, ab in (("vorher", 5.0), ("nachher", 5.5)):
    r = eg(ab)
    breite_c = LX - TA / 2 - BC - TT / 2
    dachboden = (BC - TT / 2 - TA / 2) * innen_y
    c_oben = breite_c * innen_y
    unter1, bis2, ab2, licht = zonen(breite_c)
    if fall == "vorher":
        for name, wert in r.items():
            zeile("Raum EG", name, wert)
        zeile("Raum DG", "Dachboden", dachboden)
        zeile("Raum DG", "C oben", c_oben)
        zeile("C oben", "unter 1 m", unter1)
        zeile("C oben", "1 m bis unter 2 m", bis2)
        zeile("C oben", "ab 2 m mit Treppenöffnung", ab2)
        zeile("C oben", "ab lichter Geschosshöhe mit Treppenöffnung", licht)
        nrf = [sum(r.values()), dachboden + c_oben]
        for name, n in zip(("EG", "DG"), nrf):
            zeile(name, "BGF", bgf)
            zeile(name, "NRF", n)
            zeile(name, "KGF", bgf - n)
        zeile("EG", "VF", r["Flur"])
        zeile("EG", "TF", r["Technik"])
        zeile("EG", "NUF", r["A"] + r["B"] + r["C"])
        zeile("DG", "NUF", nrf[1])
        zeile("DG", "Balkon", BALKON)
        bri_eg = bgf * (BODEN + LICHT[0])
        traufe = DACH_UNTEN + DACHDICKE * sqrt(2)
        first = traufe + (LY + TA) / 2
        bri_dg = bgf * (BODEN + (traufe + first) / 2)
        zeile("EG", "BRI", bri_eg, "m³")
        zeile("DG", "BRI", bri_dg, "m³")
        zeile("Gebäude", "BGF", 2 * bgf)
        zeile("Gebäude", "NRF", sum(nrf))
        zeile("Gebäude", "BRI", bri_eg + bri_dg, "m³")
        wohn_c = r["C"] - LAUF + ab2 - LOCH + 0.5 * bis2 + 0.25 * BALKON
        zeile("WoFlV", "C", wohn_c)
        sicher = 1.25 * (r["C"] - LAUF + licht - LOCH) + 0.25 * BALKON
        zeile("Südtirol", "A", 1.25 * r["A"])
        zeile("Südtirol", "C belegter Teil", sicher)
        zeile("Südtirol", "C ohne Regel", c_oben - licht)
    zeile(f"WoFlV {fall}", "A", r["A"])
    zeile(f"WoFlV {fall}", "B", r["B"])


def gaube(schritt=0.0005):
    """Schleppgaube über C: 2,00 breit, Front 1,00 hinter der Außenflucht und
    1,20 über der Dachfläche, 15 Grad. Zusätzlicher Rauminhalt und Fläche, die
    dadurch von der Zone 1 bis 2 m in die Zone ab 2 m wechselt."""
    inhalt = flaeche = 0.0
    neigung = tan(radians(15))
    dick, dick_gaube = DACHDICKE * sqrt(2), DACHDICKE / cos(radians(15))
    for i in range(round(4.0 / schritt)):
        t = 1.0 + (i + 0.5) * schritt
        dach = DACH_UNTEN + dick + t
        oben = DACH_UNTEN + dick + 1.0 + 1.2 + neigung * (t - 1.0)
        if oben <= dach:
            break
        inhalt += 2.0 * schritt * (oben - dach)
        if dach - dick < 2 <= oben - dick_gaube:
            flaeche += 2.0 * schritt
    return inhalt, flaeche


mehr, wechsel = gaube()
zeile("Gaube", "BRI DG", bri_dg + mehr, "m³")
zeile("Gaube", "C oben ab 2 m ohne Treppenöffnung", ab2 - LOCH + wechsel)
zeile("Gaube", "WoFlV C", wohn_c + 0.5 * wechsel)
zeile("Teilgeschoss", "WoFlV A", eg(5.0)["A"] - 0.5 * 2.0 * 2.0)

def satteldachgaube(schritt=0.002):
    """Satteldachgaube über C: 2,40 breit, Front 0,50 hinter der Außenflucht und
    0,50 über der Dachfläche, 45 Grad. Summiert über ein Raster im Grundriss."""
    inhalt = flaeche = 0.0
    dick = DACHDICKE * sqrt(2)  # beide Dächer haben 45 Grad
    first = 0.5 + 0.5 + 1.2
    for i in range(round(1.2 / schritt)):
        a = (i + 0.5) * schritt
        for k in range(round(2.0 / schritt)):
            t = 0.5 + (k + 0.5) * schritt
            haupt, neu = t, max(t, first - a)
            inhalt += 2 * schritt**2 * (neu - haupt)
            if DACH_UNTEN + haupt < 2 <= DACH_UNTEN + neu:
                flaeche += 2 * schritt**2
    return inhalt, flaeche


def rechteck(x0, y0, x1, y1):
    return max(0.0, x1 - x0) * max(0.0, y1 - y0)


mehr, wechsel = satteldachgaube()
zeile("Satteldachgaube", "BRI DG", bri_dg + mehr, "m³")
zeile("Satteldachgaube", "C oben ab 2 m ohne Treppenöffnung", ab2 - LOCH + wechsel)
zeile("Satteldachgaube", "WoFlV C", wohn_c + 0.5 * wechsel)

# Flaches Haus: Achsen 10 x 8, Wände 0,30, Dachplatte 0,20.
eg_b, eg_n = rechteck(-0.15, -0.15, 10.15, 8.15), rechteck(0.15, 0.15, 9.85, 7.85)
dachplatte = 0.20
weg_b, weg_n = rechteck(-0.15, 6, 3, 8.15), rechteck(0.15, 6, 3, 7.85)
og_hoehe = BODEN + LICHT[1] + dachplatte
zeile("Flaches Haus EG", "BGF", eg_b)
zeile("Flaches Haus EG", "NRF", eg_n)
zeile("Rücksprung OG", "BGF", eg_b - weg_b)
zeile("Rücksprung OG", "NRF", eg_n - weg_n)
zeile("Rücksprung OG", "Terrasse", weg_b)
zeile("Rücksprung OG", "WoFlV mit Terrasse", eg_n - weg_n + 0.25 * weg_b)
zeile("Rücksprung EG", "BRI", eg_b * (BODEN + LICHT[0]) + weg_b * BODEN, "m³")
zeile("Rücksprung OG", "BRI", (eg_b - weg_b) * og_hoehe, "m³")
og_b, og_n = rechteck(-0.15, -0.15, 10.15, 5.15), rechteck(0.15, 0.15, 9.85, 4.85)
zeile("Zurückgesetzt OG", "BGF", og_b)
zeile("Zurückgesetzt OG", "NRF", og_n)
zeile("Zurückgesetzt EG", "BRI", eg_b * (BODEN + LICHT[0]) + (eg_b - og_b) * BODEN, "m³")
zeile("Zurückgesetzt OG", "BRI", og_b * og_hoehe, "m³")
print("Landesbeispiel;80 Wohnfläche, 20 Garage, 30 Keller, 12 Balkon;124,0000;m²")
