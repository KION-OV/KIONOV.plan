# ENE-03 · Bauteilanschlüsse aus dem Gebäudemodell

Technischer Zwischenstand vom 13. Dezember 2026 für das Zusammenspiel mit [KIONOV.buildingphysics](https://github.com/KION-OV/KIONOV.buildingphysics/blob/main/Buildingphysics-Rust/Anschluesse.md). Keine fachliche Freigabe und kein Abschluss der Roadmap-Pakete ENE-01 bis ENE-03.

## Arbeitsablauf

In Analyse unter Anschlüsse eine Zeile auswählen und Lage, Länge, Geschoss, Räume und zugeordnete Aufbauten prüfen. Bei Bedarf unbeheizte Räume, erdberührte Außenwände und die thermische Dachfläche festlegen. Nach dem Übernehmen den Plan speichern. Die Projektion übernimmt Geometrie, Bauteilbindungen und Randbedingungen. Bestehende Pläne ohne solche Angaben behalten die horizontale Decke.

Die gemeinsame Bibliothek erzeugt aus Flächen und Öffnungen das Verzeichnis `junctions`. `model.shell` enthält Geschosse, Geländebezug, Treppenöffnungen, zusätzliche Volumenkörper und Randbedingungen. Die statische Plan-Übersicht bleibt eine reine Flächenbilanz. Die Fach-App rekonstruiert das Verzeichnis bei Modelländerungen und führt die Wärmebrückenbilanz getrennt.

## Rechenkontrolle

`kionov-plan --bp-components-test <neuer-Ordner>` erzeugt zwei Revisionen des synthetischen L-Hauses. Beide ergeben 120 Linien. Zehn Außen- und zwei Innenecken haben zusammen 34,50 m. Dach und Zwischendecke ergeben je 40 m. Der Sockel misst 38,90 m und die Schwelle 1,10 m. Die Türbreite erscheint einmal. Die Plan-Koordinaten haben Y nach unten. Die Fach-App spiegelt beim Import Y einschließlich der Dachnormalen.

Spezielle Anschlussdetails, Geländeprofile, Öffnungen im geneigten Dach, Gauben, gestaffelte lichte Höhen innerhalb eines Geschosses sowie weitere Wärmebrücken an Durchdringungen sind separat zu prüfen. Zusätzliche Platten und Kellerkörper ersetzen keine Raumbegrenzung. Ein erkennbarer geometrischer Anschluss belegt keinen ψ-Wert.
