# Baugrund und Grundwasser

28. Dezember 2026 · [Roadmap](../../Roadmap.md) · [Prüfblatt mit Handrechnung](Pruefblatt.md) · [Prüfgrundstück](Grundstueck.csv) · [Baugrube und Erdmassen](../LAND-07/Baugrube.md)

Alle Bohrungen, Messungen und Gutachten in diesem Fall sind synthetisch. Eine fachliche Abnahme und ein Vergleich mit einem echten Baugrundgutachten stehen aus.

## So geht es am eigenen Projekt

1. Unter **Gelände in 3D bearbeiten** das Werkzeug **Baugrund** wählen. Bohrung setzen, dann Lage, Quelle, Datum und Schichten eintragen. Tiefen gelten unter dem gemessenen Bestand, auch wenn das Gelände schon umgeplant ist.
2. Unter **Unsicherheit** Lage und Schichtgrenzen als ± Meter angeben. Ohne Haken bleibt die Angabe offen.
3. Unter **Weitere Wasserstände** jede Messung mit Messtag, Tiefe und Art eintragen: Ruhewasser, beim Bohren angetroffen oder offen. Frühere Messungen bleiben erhalten.
4. Unter **Bodenklassen** jede Schicht Oberboden, Boden oder Fels zuordnen. Kies, Sand, Schluff, Ton, Lehm, Oberboden, Mutterboden und Fels sind vorbelegt. Alle anderen Namen bleiben offen, bis jemand sie einstuft.
5. **Belastete Fläche zeichnen** übernimmt einen Bereich aus einem Gutachten mit Tiefe, Messdatum, Abgrenzung und Einstufung. Ist die Tiefe unbekannt, bleibt sie offen.
6. **Schichten → Bohrschnitt** zeigt zwei Bohrungen nebeneinander. Volle Säulen sind gemessen, blasse Flächen abgeleitet. **Abfrage** nennt den Baugrund an jedem angeklickten Ort.

## Was als gesichert gilt

| Ort | Anzeige |
|---|---|
| An der Bohrung | gemessen, mit Quelle, Datum und Unsicherheit |
| Zwischen drei Bohrungen gleicher Schichtfolge, im Schnitt zwischen zwei | abgeleitet, Tiefen linear zwischen den Bohrungen |
| Zwischen Bohrungen mit abweichender Schichtfolge | offen, mit Nennung der Bohrungen |
| Außerhalb und unter der letzten Schichtgrenze | nicht untersucht, keine Bodenwerte |

Die Unsicherheit eines abgeleiteten Werts ist der größte Wert der beteiligten Bohrungen. Fehlt er bei einer, bleibt er offen. Er beschreibt die Messung und nicht den Fehler der Interpolation. Wasserstände verbindet der Schnitt nur bei gleichem Messtag und gleicher Art. Eine Grundwasserfläche entsteht daraus nicht.

„Belastungsflächen“ aus der Roadmap sind hier als Flächen mit belastetem Boden umgesetzt. Auflasten auf den Baugrund gehören zum Tragwerk.

## Abnahmefall

Zwei Bohrungen mit abweichenden Schichten stehen im Schnitt. Fels beginnt bei B1 auf 98,20 m und bei B2 auf 99,20 m. Dazwischen erscheint keine Schicht, weil Kies auf Schluff trifft. Ein Aushub zwischen beiden Bohrungen wird vollständig als unbekannt geführt. Bei X 5, Y 5 nennt die Abfrage nur die nächste Bohrung in 7,07 m und keine Bodenwerte. Zwei weitere Bohrungen prüfen den abgeleiteten Bereich.

Die Sollwerte wurden vor dem ersten Vergleich im [Prüfblatt](Pruefblatt.md) gerechnet. Die Tests stehen in [erdtest.rs](../../src/gelaende/erdarbeit/hanghaus/formen/erdtest.rs):

- `baugrund_zwei_bohrungen_mit_abweichenden_schichten`
- `baugrund_abgeleitet_nur_bei_gleicher_folge`
- `erdbau_speichern_und_ruecknahme`, `erdbau_alte_dateien_bleiben_gleich`
- `erdbau_agent_und_hand_mit_gleicher_wirkung`

## KI-Agent

Der Fachauftrag **Baugrund eintragen** nutzt dieselbe Operation wie die Hand. Er trägt Bohrungen, Wasserstände, Einstufungen und belastete Flächen ein und beantwortet Fragen zu einem Ort oder einem Schnitt. Quelle, Datum und Tiefen müssen im Auftrag stehen. Jede Übernahme ist ein Schritt im Verlauf.

## Stand der Prüfung

Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Die Bilder `Baugrund-Abweichend`, `Baugrund-Abgeleitet` und `Baugrund-Abfrage` sind aufgenommen und angesehen.

## Offen

- fachliche Abnahme und Vergleich mit einem echten Gutachten
- Einlesen von Bohrdaten aus einem Austauschformat
- Grundwasserfläche, Bemessungswasserstand und Wasserhaltung
- Bodenkennwerte für Gründung und Verbau, sie gehören ins Tragwerk
