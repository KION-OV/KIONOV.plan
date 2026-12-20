# Gemeinsame Wandtypen am Wohnhaus

**KER-05 · Fünf Systeme · sechs gebundene Wände · drei Geschosse**

[Wandtypen bearbeiten](Wandtypen.md) · KPLAN-Beispiel (`0.9.7/Wandtypen.kplan`, lokal) · IFC4 mit Brettsperrholz (`0.9.7/CLT.ifc`, lokal) · Gegenprobe (`0.9.7/Gegenprobe.json`, lokal)

## Was sich am Modell ändert

Der Ausgangsstand enthält 116 Zeichenobjekte, davon 39 Wände und 38 zugehörige Öffnungen. Die Varianten (`0.9.7/Vergleich.json`, lokal) beginnen mit sechs Außenwänden von 360 mm Stärke. Drei liegen auf der Nordseite des Hauptgebäudes und drei im Anbau. Eine 360 mm starke Stahlbetonwand und eine individuelle Fenstereinbaulage bleiben geschützt. Die anderen fünf Wände wachsen auf 410 mm. Die Dicken der Öffnungen folgen ihrer Wand.

| Prüfgröße | Ergebnis |
|---|---|
| Wandachsen und Höhen | Unverändert, einschließlich beider lokalen Höhenabweichungen |
| Fläche der Wandachsen abzüglich der Öffnungen | Änderung 0,000 m² |
| Netto-Wandvolumen | Änderung +4,2998 m³ laut extern berechneter Geometrie |
| Eigene Wand W-121 | Stahlbeton, 360 mm, Einrückung für F-124 weiterhin 115 mm |
| Eigenes Fenster F-125 in W-122 | Einrückung 94 mm, Fuge 19 mm, Überdämmung 26 mm |
| Gemeinsame Fenstervorgabe | Einrückung 150 mm, Fuge 14 mm, Überdämmung 38 mm |
| KPLAN | Vier gespeicherte Stände, Rücknahme und Wiederholung der letzten Typänderung entsprechen dem jeweils vorigen Modell |
| Schichtliste | Übereinstimmende Kernmengen in Deutsch, Italienisch, Englisch und Französisch |

Die unabhängige [Prüfung mit IfcOpenShell](Pruefen.py) liest Ausgangszustand, Zustand mit lokalen Ausnahmen und fünf alternative IFC4-Ausgaben. Sie prüft Schema und EXPRESS-Regeln, Elementkennungen, Typbezüge, Achsenrichtung, Schichtstärken, Laibung, Montageposition, effektive Volumenkörper und Mengen. Alle sieben Prüfdateien bleiben ohne Schemameldung. Die 77 GlobalIds der Wände, Türen und Fenster bleiben erhalten. Die Geometrie der sechs Wandkörper wird extern neu gerechnet und mit der analytischen Nettomenge verglichen.

## Vom lokalen Sprachmodell zum gemeinsamen Aufbau

Der zusätzliche Versuch `--wandtyp-ki-test` verwendet Qwen3.5-9B-Q4_K_M über die vorhandene lokale Laufzeit. Der erste Modellaufruf veränderte die Dämmstärke und die Tragschicht, ließ jedoch die ausdrücklich gewünschte Holzfaser aus. Der Sollvergleich wies den Versuch zurück. Der Auftragsweg trennt inzwischen die beiden Materialfelder und ihre beiden Dicken. Die lokale Prüfung meldet bei eindeutig benannten Zielmaterialien eine fehlende Zuordnung. Mehrdeutige Alltagssprache bleibt Aufgabe der manuellen Durchsicht.

Der zweite Modelllauf (`Lokaler-Auftrag-01.json`, lokal) dauerte einschließlich Modellstart 132,87 s. Der eingegebene Auftrag führt zur gleichen Bauteilgeometrie, Schichtbelegung, Zuordnung und Fensterlage wie die manuelle Referenz. Die Änderungsprotokolle unterscheiden den Ursprung. Ein Abbruch lässt den Einzelentwurf und das Projekt unverändert. Eine ausdrückliche Korrektur verteilt die Dicke neu.

| Stand | Außenputz | Holzfaser | Brettsperrholz | Innenputz | Gesamt |
|---|---:|---:|---:|---:|---:|
| Vorschlag und manuelle Referenz | 10 | 195 | 185 | 15 | 405 mm |
| In der Vorschau korrigiert | 10 | 205 | 175 | 15 | 405 mm |

Hier bleibt der ursprüngliche Außenputz mit 10 mm erhalten. Die davon getrennte IFC-Variantenprobe verwendet 15 mm. Die fünf betroffenen Wände verteilen sich auf drei Geschosse, W-121 und der Einbau von F-125 bleiben geschützt. Rücknahme, Wiederholung und erneutes Lesen wurden geprüft. Der automatisierte Bedientest steuert darüber hinaus die Schaltflächen mit Zeigerereignissen und wechselt von Brettsperrholz auf Holz-Beton-Verbund. Ein geänderter Quellauftrag sperrt die schon vorbereitete Übernahme. Bei der Kontoverbindung wurde kein Auftrag ausgelöst.

## Lesbare Ausgaben

- Schnitt durch den Anbau (`0.9.7/Schnitt.svg`, lokal) mit 360 mm und 410 mm Wandstärke
- W-121 in Stahlbeton (`0.9.7/Detail-121.svg`, lokal) und W-122 in Brettsperrholz (`0.9.7/Detail-122.svg`, lokal)
- F-124 am lokalen Aufbau (`0.9.7/Detail-124.svg`, lokal) und F-125 mit individueller Lage (`0.9.7/Detail-125.svg`, lokal)
- Deutsche Schichtliste (`0.9.7/Schichten-DE.csv`, lokal) und italienische Schichtliste (`0.9.7/Schichten-IT.csv`, lokal)

[Die lokale Blattprobe](Blaetter.cjs) öffnet alle fünf SVG-Ausgaben ohne Netzwerk. Jede Textbegrenzung liegt innerhalb des jeweiligen Blatts. Die Detailzeichnungen sind konstruktive Studien. Eine maßstäbliche Druckfreigabe oder ein geprüfter Anschluss ist damit nicht verbunden.

## Austauschgrenzen

Als Orientierung für den Schichtbezug dienen die Angaben von buildingSMART zu [IfcMaterialLayerSetUsage](https://ifc43-docs.standards.buildingsmart.org/IFC/RELEASE/IFC4x3/HTML/lexical/IfcMaterialLayerSetUsage.htm) und [IfcMaterialLayerSet](https://ifc43-docs.standards.buildingsmart.org/IFC/RELEASE/IFC4x3/HTML/lexical/IfcMaterialLayerSet.htm). Die App schreibt in diesem Versuch IFC4. Die Referenzseiten zeigen die aktuelle 4.3-Dokumentation.

Der gemeinsame Typ ist über ein IfcWallType mit einer gemeinsamen Schichtfolge verknüpft. Eine Wand mit abweichender Schichtfolge erhält ihre eigene tatsächliche Materialzuordnung. Der Bezug zur Typbezeichnung und die lokale Abweichung bleiben als KIONOV-Eigenschaften lesbar. Die Schichten folgen der lokalen Y-Achse von der positiven Seite zur negativen Seite. Bei Stahlständer und Verbund beschreibt der Kern den umgrenzenden Systemraum. Die Einzelprofile und ihre Materialanteile sind offen. Die externe Prüfung umfasst die hier erzeugten Daten. Bearbeitbare Rückübernahme von Typen, Tests in Revit und Allplan sowie reale Bestandsaufbauten stehen noch aus.

## Optimierter Windows-Stand

Die Wiederholung (`0.9.7-01/Gegenprobe.json`, lokal) mit KIONOV-plan-0.9.7-Wandtypen.exe bestätigt die sieben IFC-Prüfungen und alle 77 Kennungen. Die fünf Schnitt- und Detailblätter liegen innerhalb ihrer Zeichenflächen. Im Rust-Lauf bestanden 33 Tests des Aufmaßkerns und 545 Tests der Anwendung. Die SHA-256-Prüfsumme der Anwendung lautet `E32E5075656F3344EF8B5F1D8D8562970B2E7630473DDA5BEE44D7A6A782A2A0`.

## Wiederholung

1. Im Projekt die CAD-Anwendung mit `--wandtyp-test` starten. Ein neuer Prüfstand entsteht unter `Test/KER-05`.
2. Im lokalen Prüfumfeld mit IfcOpenShell 0.8.5, NumPy und den EXPRESS-Abhängigkeiten `python Test/KER-05/Pruefen.py <Ordnername>` ausführen.
3. Für die Blattprobe `node Test/KER-05/Blaetter.cjs <Ordnername>` mit lokalem Playwright und Chromium ausführen.
