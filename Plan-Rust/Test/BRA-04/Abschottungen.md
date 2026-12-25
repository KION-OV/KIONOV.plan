# BRA-04 · Abschottungen

Stand 24. Dezember 2026 · Paket BRA-04 · nur synthetische Daten

**Prüfstand:** Übersetzt. 6 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben. Alle Zahlen unten sind Sollwerte aus der Handrechnung.

## Umfang

- PLAN listet jede Leitung, die durch eine Wand oder Decke einer Brandabschnittsgrenze läuft, mit Geschoss, Punkt und Höhe.
- Zu jeder Stelle gehören ein Durchbruch, die Anforderung des Bauteils, eine Abschottung, deren Nachweis und eine Fachprüfung. Was fehlt, wird einzeln genannt.
- Eine Abschottung fasst eine oder mehrere Stellen zusammen. Jede Stelle gehört zu höchstens einer Abschottung.
- Die Daten stehen im optionalen Feld `book.brandschutz.schotts`. Verfahren in [abschottung.rs](../../src/brandschutz/abschottung.rs), Eingabe in [abschottungsdialog.rs](../../src/brandschutz/abschottungsdialog.rs).

## Verfahren

| Frage | Herkunft |
| --- | --- |
| Wo kreuzt eine Leitung die Grenze? | Durchdringungen aus BRA-01 |
| Gibt es in der Wand einen Durchbruch? | Aktuelle Durchbruchsanfrage der Leitungskoordination für dieselbe Leitung, Wand und Stelle |
| Gibt es in der Decke einen Durchbruch? | Öffnung aus dem Deckenmodell, die alle Schichten durchdringt |
| Passt die Leitung in die Deckenöffnung? | Querschnitt entlang jeder Öffnungskante in beiden Lagen, bei gleichen Maßen als Kreis |
| Welche Dauer ist gefordert? | Anforderung an der Leitung, sonst am durchdrungenen Bauteil, beide mit Quelle |
| Reicht der Nachweis? | Nachweis mindestens so viele Minuten wie die Anforderung |

Eine neue Kollisionsprüfung gibt es nicht. PLAN bringt keine Tabellenwerte und keine Rangfolge von Klassen mit. Das Verfahren ist ein Zahlenvergleich.

Die Fachprüfung hält Person, Datum, Vermerk und eine Prüfsumme über Stelle, Leitungsmaß, Durchbruch, Anforderung, Bezeichnung und Nachweis fest. Ändert sich eine dieser Angaben, steht dort „Fachprüfung veraltet“. Der Eingang für den Agenten lehnt das Eintragen einer Fachprüfung ab.

Sobald es eine Abschottung gibt, entsteht der Rechenschritt `abschottungen` mit Stellen, Stellen ohne Abschottung, zu kleinen Nachweisen und offenen Stellen. Ohne Abschottungen bleibt das Rechenmodell aus BRA-01 unverändert.

## Handrechnung

Prüfhaus aus BRA-01, Abschnitte West und Ost. Eine Leitung 60 × 40 mm läuft bei y 5,00 und z 1,50 durch Wand 5.

| Schritt | Soll |
| --- | --- |
| Nur Leitung | Durchbruch, Anforderung und Abschottung fehlen, Ort x 4,00 |
| Durchbruchsanfrage | 0,06 + 2 × 0,10 = 0,26 m und 0,04 + 2 × 0,10 = 0,24 m |
| Anforderung 90, Nachweis 90 | nur die Fachprüfung fehlt |
| Fachprüfung eingetragen | belegt und fachlich geprüft, 0 offene Stellen |

**Grenzfall:** 90 Minuten decken 90 Minuten, 89 nicht. In die Deckenöffnung 0,40 × 0,30 m passt ein Kanal 0,40 × 0,30 m in beiden Lagen, 0,41 × 0,30 m nicht.

**Gegenprobe:** Acht Lagen und Maße in der Deckenöffnung sind von Hand über den Abstand zum Rand bestimmt und stehen als feste Sollwerte im Test. Eine Gegenprobe durch eine Fachperson steht aus.

## Bedienung

Im Fenster „Brandabschnitte“ gibt es den Bereich „Abschottungen“. Durchdringungen anhaken, Bezeichnung eingeben und „Abschottung anlegen“. Danach Nachweis und Fachprüfung eintragen. Der Grundriss beschriftet jede offene Stelle mit ihrem ersten Grund und kreist die gewählten ein. Jede Eingabe ist ein Schritt und lässt sich mit Strg+Z zurücknehmen.

## Tests

Alle bestanden. [abschottung.rs](../../src/brandschutz/tests/abschottung.rs) enthält 6 Tests: Abnahme, Grenzfall, Veralten nach Modelländerung, Deckenöffnung, Aufträge mit JSON, Speichern und altem Projekt sowie die Bedienung mit echten Klicks.

## Änderungen an gemeinsamen Dateien

Keine.

## Grenzen und offene Punkte

- Die Koordination kennt Durchbruchsanfragen nur für waagrechte Leitungen, die rechtwinklig durch eine Wand laufen. Andere Wandstellen bleiben beim Durchbruch offen.
- Die Drehung einer Steigleitung steht nicht im Modell. Passt sie in einer der beiden Lagen, gilt die Öffnung als groß genug. Ringspalt und Mindestabstände prüft PLAN nicht.
- Leitungen durch Treppenöffnungen, Lufträume, Türen und Fenster sind keine Abschottungsstellen. BRA-01 nennt diese Öffnungen selbst.
- Eine modellierte Deckenöffnung bleibt in BRA-01 zusätzlich als offene Stelle gelistet, auch wenn ihre Leitung abgeschottet ist.
- PLAN prüft nicht, ob das gewählte Schottsystem für Leitungsart, Bauteil und Belegung zugelassen ist. Das bleibt Teil der Fachprüfung.
- Alle Ergebnisse sind Vorbemessung, bis eine Fachperson sie freigibt.
