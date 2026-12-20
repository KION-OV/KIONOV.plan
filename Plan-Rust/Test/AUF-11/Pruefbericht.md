# AUF-11 · Schiefe Wände und gemeinsame Kanten

Die Windows-Ansicht (`../Fenster/0.9.7/720/Messflaechen.png`, lokal) trennt die Größe des Messfelds von der Raumhöhe. Der Befund (`0.9.7-01/Automatik/Flaechen.json`, lokal) enthält ausschließlich lokal erzeugte Testdaten. Die gezeichnete Öffnung entspricht einer unbesetzten Zone im Raster. Ihre tatsächliche Nutzung ist ungeklärt.

## Versuch am 13. Dezember 2026

28.173 Messpunkte mit drei ausgedehnten Flächen, einer absichtlich fehlenden Zone und 1.800 Störpunkten. Die [Testszene](../../Aufmasskern/src/flaechen/beispiel.rs) hat einen 103°-Anschluss, 24 mm Neigung je Höhenmeter und eine nominelle Höhe von 2,8 m. Die Messreihen liegen 40 mm auseinander. Die automatische Variante startet mit der vollständigen PLY-Datei, die manuelle mit drei ausgewählten Quellnummern. Beide verwenden 8 mm Suchabstand.

| Merkmal | Automatisch | Manuell |
|---|---:|---:|
| Stützpunkte an der geneigten Wand | 9.327 | 9.600 |
| Neigung zur Horizontalen | 88,62509° | 88,62508° |
| Ausdehnung entlang der Ebenenachsen | 6,018 × 2,764 m | 6,018 × 2,804 m |
| Quadratischer Mittelwert der Punktabstände | 0,9892 mm | 0,9889 mm |
| Punktabstand am 95. Perzentil | 1,3813 mm | 1,3813 mm |

Die automatische Suche ermittelt **102,99627°** und eine auf den gemeinsamen Messbereich begrenzte Schnittkante von 2,76359 m. Die zuerst erkannte Bodenfläche enthält die unterste Messreihe. Eine Fläche kann in diesem Durchgang nur Messpunkte enthalten, die keiner vorherigen Fläche zugeordnet sind. Deshalb endet das beobachtete Feld vor dem Boden. Aus den drei Ebenen folgt ein gemeinsamer Eckpunkt (`0.9.7-01/Automatik/Eckpunkte.csv`, lokal). Er liegt 38,63 mm unter der lokalen Stützung der geneigten Wand. Die nächsten Quellpunkte sind 152, 404 und 405. Das Verwerfen des Bodens entfernt die abgeleitete Ecke und die beiden Schnittkanten zum Boden aus der gefilterten Ausgabe (`0.9.7-01/Auswahl/Flaechen.json`, lokal). Die ursprünglichen Messungen bleiben unverändert.

## Unabhängige Prüfung und Grenzen

Die [Gegenrechnung](Pruefen.py) liest die binäre PLY-Datei und die Zuordnungen unabhängig ein. Sie prüft die Prüfsumme, alle Einzelkoordinaten, die Ebenen per Singulärwertzerlegung, den Innenwinkel, die leere Öffnung, drei separate Ebenengleichungen und den jeweils nächsten Ursprungspunkt. Die zwei automatischen (`0.9.7-01/Automatik/Messwerte.csv`, lokal) und manuellen (`0.9.7-01/Manuell/Flaechen.json`, lokal) Messreihen sind im Ergebnis (`0.9.7-01/Gegenprobe.json`, lokal) vergleichbar.

Fünf direkte Flächentests im Rust-Kern prüfen unter anderem doppelte und kollineare Punkte, große Ostwerte, getrennte Teile und fehlende Bodenstützung. Die Desktopprüfung wählt per Maus die Punktwolke, sucht Flächen, verwirft eine, bezieht sie wieder ein, wechselt die Markierart und kehrt zur Messung zurück. Der automatisierte Dreipunktversuch verwendet die gleichen Rechenoperationen mit Quellnummern. Drei händische Mausklicks an einem realen Gebäude sind offen.

Mit `--flaechen-test` erzeugt der Windows-Stand einen neuen Prüfpfad unter `Test/AUF-11`. Für die Gegenrechnung im Projektverzeichnis `python Test/AUF-11/Pruefen.py 0.9.7-01` mit dem jeweiligen Ordnernamen ausführen. Die Ergebnisse sind geometrische Versuche. Eine reale Gebäudeaufnahme und unabhängige Kontrollmaße stehen aus.

[Bedienung](Flaechen.md) · [Kern](../../Aufmasskern/src/flaechen.rs) · [Schnitt dreier Ebenen](../../Aufmasskern/src/flaechen/eckpunkt.rs)
