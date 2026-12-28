# LAND-10 · Leitungen und Hausanschlüsse

28. Dezember 2026 · nur synthetische Daten · [Handrechnung](Handrechnung.md) · [Prüfgrundstück](Grundstueck.csv)

## Stand der Prüfung

Die Sollwerte sind von Hand gerechnet und standen vor dem ersten Vergleich fest. Die Tests in `aussenleitungen/tests` enthalten sie. Im ersten gemeinsamen Testlauf vom 28. Dezember 2026 schlugen fünf Tests fehl. Die Sollwerte der Handrechnung blieben unverändert. Die Korrekturen sind eingearbeitet, der nächste Testlauf steht noch aus. Am Bildschirm ist die Bedienung noch nicht abgenommen.

| Befund im Testlauf | Korrektur |
| --- | --- |
| Der Auszug für den KI-Agenten enthielt Quellen von Vorgaben. | Quellen bleiben auf dem Rechner. |
| Das Antwortschema war mit rund 8.200 Bytes größer als die erlaubten 6.000. | Leitung und Schacht teilen sich die Angaben, Vorgaben stehen als Liste. Rund 5.800 Bytes. |
| Ein Klick auf eine Feldbeschriftung setzte den Cursor nicht in das Feld. | Beschriftung und Feld gehören jetzt zusammen. |
| Im Schnitt durch den Schacht erschien das angeschlossene Rohr bis zur Schachtmitte. | Das Rohr endet an der Schachtwand. |

## Was die Aufgabe leistet

**Leitungen & Hausanschlüsse** zeigt Bestandsleitungen, geplante Anschlüsse und Schächte im Lageplan und im Längsschnitt. Eine Leitung beginnt frei im Gelände, an einem Schacht oder an einem Übergabepunkt des Leitungsnetzes im Haus. Verschiebt sich dieser Punkt, geht die Leitung draußen mit.

| Aufgabe | Bedienung | Angaben |
| --- | --- | --- |
| Vorhandene oder neue Leitung | Verlauf im Lageplan anklicken | Sparte, Betreiber, Baustoff, Durchmesser, Höhen, Vorgaben |
| Verlauf aus einem Leitungsplan | DXF oder GeoJSON unter „Grundstück“ einlesen, dann „Linie wählen …“ | Höhe, Sparte und Stand nachtragen |
| Schacht | Mitte anklicken | Deckel, Sohle, Durchmesser |
| Ortung anfordern | Vorgeschlagene Stelle wählen | Ort, Grund, Datum |
| Messung eintragen | Überdeckung, Scheitel oder Sohle | Quelle, Stand, mögliche Abweichung |

Jede Änderung ist ein Schritt, Strg+Z nimmt ihn zurück. Der KI-Agent hat den Fachauftrag „Leitungen & Hausanschlüsse“ und führt dieselben Vorgänge aus.

## Lagegenauigkeit

Lage und Höhe nennen getrennt ihre Herkunft: gemessen, aus einem Plan übernommen oder vermutet. Dazu gehören Quelle, Stand und die mögliche Abweichung.

- Eine unbekannte Tiefe bleibt leer. Zwischen zwei bekannten Höhen verläuft die Leitung gerade. Über einen Punkt ohne Höhe hinweg rechnet das Programm nichts.
- Eine Ortung verlangt es dort, wo die Tiefe etwas entscheidet: an Stützmauer, Baugrube, Verbau, Hauskante und an Querungen mit anderen Leitungen.
- Aus einer vermuteten Lage folgt kein sicheres Urteil. Der Punkt bleibt offen.
- Eine bestätigte Messung wird zum Punkt der Leitung. Schnitt, Überdeckung, Abstände, 3D-Modell und Mengen folgen daraus.

## Abnahmefall

Gasleitung ohne bekannte Tiefe quert Stützmauer und Baugrube. Ein gemessener Regenwasserkanal liegt quer dazu. Alle Zahlen stammen aus der Handrechnung.

| Stand | Ergebnis |
| --- | --- |
| Tiefe unbekannt | Vier Ortungen, an Station 8,00, 12,10, 18,00 und 24,21 m. Keine Zahl für die Leitung. |
| Erste Messung, 1,10 m Überdeckung | Scheitel 99,80 m, 1,10 m unter dem Mauerfuß. An der Baugrube bleibt die Tiefe offen. |
| Drei Messungen | Scheitel an der Querung 100,177 m, lichter Abstand 0,180 m bei verlangten 0,20 m |
| Regenwasserkanal | Baugrube legt ihn von Station 10,61 bis 23,26 frei, auf 12,46 m fehlt das Auflager |
| Baugrube 0,50 m tiefer | Der freigelegte Abschnitt wird neu gerechnet, der Hinweis erscheint ohne Klick |

Beim geplanten Hausanschluss sind Gefälle (2,00 und 1,39 %), Überdeckung (1,545 bis 1,745 m), Rohrlänge (13,608 m) und Grabenaushub (20,014 m³) nachgerechnet. Der Teil des Grabens, der schon in der Baugrube liegt, zählt nicht noch einmal.

## Ausgabe

Leitungen stehen im Grundriss, in Schnitt und 3D-Modell mit denselben Höhen. Die Mengentabelle nennt je Zeile Kennung, Einheit und Baustoff. Im IFC werden Leitungen mit Durchmesser und Höhe zu `IfcPipeSegment` oder `IfcCableSegment`, Schächte zu `IfcDistributionChamberElement`.

## Was fest bleibt

- Mindestüberdeckung, Mindestgefälle, Abstände und Schutzräume gelten nur mit eingetragener Quelle. Das Programm nennt keine Normwerte.
- Kennungen wie AL-02 oder AS-01 werden nach dem Entfernen nicht neu vergeben.
- Projekte ohne Außenleitungen bleiben in der Datei unverändert.

## Offen

- Die Gründungstiefe der Stützmauer und die Einbindetiefe des Verbaus sind im Projekt nicht gespeichert. Der Abstand zur Stützmauer gilt deshalb bis zum Mauerfuß, das Urteil bleibt offen.
- Der DXF-Leser übernimmt Polylinien im Grundriss, keine einzelnen `LINE`-Elemente und keine Höhen. Leitungspläne als PDF oder in den Formaten der Netzbetreiber liest das Programm nicht.
- Hydraulische Bemessung, Druckverlust, Rückstau und die Sicherung freigelegter Leitungen gehören nicht zu dieser Aufgabe.
- Die Prüfung ersetzt keine Leitungsauskunft und keine Freigabe von Erdarbeiten.
