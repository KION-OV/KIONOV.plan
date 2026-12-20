# AUF-14 · Aus der Punktwolke zum veränderbaren Grundriss

Das eigene synthetische PLY bildet eine leere Wohnung mit einer Nische nach. Am 13. Dezember 2026 lief **--bestandsraum-test** unter Windows in der optimierten Version 0.9.8 mit SHA-256 `E67975282733CBC950185AFC125C1DBF8CD4B0B37F68C788F0FB51B391C3055A`. Die [Gegenrechnung](Pruefen.py) verwendet Python, NumPy und SQLite ohne Aufruf des CAD-Kerns.

## Geometrie und Einbau

72.007 Messpunkte (`0.9.8-03/Wohnung.ply`, lokal) in 16 getrennten Messflächen enthalten zwei schiefe, voneinander getrennte Raumkonturen. Die erste Kontur hat acht Seiten und eine Nische, die zweite vier Seiten. Das Testprogramm kennt die Sollkontur unabhängig von den ermittelten Daten. Es liest jede Quellnummer aus der PLY erneut und passt die Ebenen mit einer eigenen Singulärwertzerlegung an.

| Prüfgröße | Befund |
|---|---|
| Geschlossene Konturen | 2 mit ca. 26,47 und 11,64 m² |
| Lichte Höhen | 2,85 und 2,55 m, Abweichung jeweils unter 1 mm |
| Größte horizontale Abweichung einer abgeleiteten Ecke vom Soll | 0,127 mm am synthetischen Testkörper |
| Lage und Achsen | 13° Drehung, 200 und 310 mm Wanddicke im Wechsel, beide Enden jeder Achse auf halber Wandstärke |
| Geometrie der Rohöffnung im Atelier | Höhe ca. 1.203 statt 1.250 mm, Brüstung ca. 872 statt 850 mm |
| Nach manueller Klassifikation und Maßkorrektur | 12 Wände, 2 Fenster, 1 Tür und 4 Platten. Eine absichtlich vorhandene Lücke bleibt als verdeckt markiert |
| Herkunft | Alle verwendeten Quellnummern waren disjunkt. Flanken, obere und untere Kanten verweisen auf passende Originalpunkte oder bei bodengleicher Lücke auf die Bezugsebene |

Die sehr kleine Abweichung der Eckpunkte beruht auf vielen dicht beieinanderliegenden Punkten mit künstlichem, geringem Rauschen. Sie ist kein Genauigkeitsnachweis für Öffnungen oder reale Baustellen. Die geometrische Auswertung kann die Ursache einer leeren Fläche nicht sicher bestimmen. Die Rollen Fenster, Tür und verdeckt sowie die Maßkorrektur sind in der Arbeitsprobe vorgegeben. Ein Sprachmodell hat sie nicht entschieden.

## Vergleich nach manuellen Änderungen

| Zustand | Punkte in Fenster #132 | Abstand rechte Kante zum Vorschlag | Wand #131, P95 zur gemessenen Seite |
|---|---:|---:|---:|
| Eingepasst (`0.9.8-03/Eingepasst/Scanvergleich.csv`, lokal) | 0 | −13,46 mm | 1,17 mm |
| Breite +160 mm (`0.9.8-03/Breiter/Scanvergleich.csv`, lokal) | 75 | +146,54 mm | 1,17 mm |
| Dicke zusätzlich +60 mm (`0.9.8-03/Dicker/Scanvergleich.csv`, lokal) | 75 | +146,54 mm | 31,16 mm |
| Nach Rücknahme (`0.9.8-03/Ruecknahme/Scanvergleich.csv`, lokal) | 0 | −13,46 mm | 1,17 mm |

Die unabhängige Auswertung (`0.9.8-03/Gegenrechnung.json`, lokal) prüft in allen vier Kontrollständen alle Einzelwerte der 15 Zeichnungsobjekte, die Lagebezüge und die Höhen der vier Platten. Der Wandabstand bezieht sich auf die endliche, lotrechte Wandfläche vor dem Öffnungsausschnitt. Für Öffnungen wird separat gezählt, wie viele zugeordnete Messpunkte im projizierten Ausschnitt liegen. Die Rohmaße der Lücke ergeben sich aus der Rasterung samt Kantenbelegen. Der Vergleich zur Öffnung ist eine Überprüfung dieses Vorschlags und keine unabhängige Gegenmessung.

## Prüfung der Innenecken

Der erste Durchlauf (`0.9.8-01/Eingepasst/Scanvergleich.csv`, lokal) schnitt Messflächen an den Enden der Mittelachsen ab. In der einspringenden Ecke entstand dadurch ein scheinbarer Abstand von rund 70 mm. Der zweite Durchlauf mit korrigierten Ecken (`0.9.8-02/Gegenrechnung.json`, lokal) und der optimierte Stand verwenden die verschnittenen Enden der gemessenen Wandseite. Die Gegenrechnung schneidet dafür selbst die zwölf versetzten Geraden. Das höchste 95. Perzentil der zwölf Wandabstände liegt bei **1,25 mm**. Ändert sich die Stärke von Wand #131, bleiben die Achsen von #133 und #139 gleich. Ihre wirksamen Wandlängen ändern sich. Beide Nachbarn erscheinen im Vergleich.

Die Bedienprobe hat in drei Größen mit Mausereignissen ein Fenster gewählt, den Entwurf korrigiert, den Bestand übernommen, die zugehörigen Messungen erneut geöffnet und die Änderung zurückgenommen.

Der Ausgangsstand des Wohnhauses enthält 116 Zeichnungsobjekte. Die Projektdatei (`0.9.8-03/Bestand.kplan`, lokal) schreibt in fünf Revisionen 116, 15, 1, 2 und 2 Objekte. Die Geschossplatten der Übung und Messbelege liegen in den ergänzenden Projektdaten. Der Test nimmt auch die komplette Übernahme zurück und wiederholt sie. Er lehnt eine veränderte Kopie der Aufnahme, eine veränderte Messkachel, die erneute unveränderte Übernahme und einen nicht mehr aktuellen Entwurf ab. Der abschließende Vergleich stimmt mit dem ersten überein.

Die weitergehende Prüfung an realen Innen- und Außenscans, gemeinsam beobachteten Trennwänden, verdeckten Bereichen und unabhängigen Kontrollmaßen bleibt offen. Der [Bedienweg](Bestand.md) beschreibt die Grenzen und das Vorgehen.
