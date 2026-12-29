# PLN-07 · Bemaßung und Beschriftung

Stand 29. Dezember 2026

**Prüfstand:** Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Der Name eines Brandabschnitts steht einmal je Geschoss, in den übrigen Räumen steht nur seine Nummer. Die Zeitmessung am Referenzhotel läuft allein, weil sie neben allen anderen Tests keine brauchbaren Werte liefert. Unter Windows braucht das Geschoss mit 100 Texten im Median 2,5 bis 3,9 ms, die längste Messung lag bei 5,9 ms. Die Prüfbilder sind aufgenommen und angesehen. Sollwerte stehen in der [Handrechnung](Handrechnung.md).

## Umfang

Alle Plandarstellungen nutzen eine gemeinsame Anordnung der Texte. Ein Text bleibt an seinem Platz, solange dort nichts anderes steht. Sonst rückt er auf den nächsten freien Platz. Steht er danach zu weit weg, führt eine Hinweislinie zum Bezugspunkt.

| Teil | Datei | Aufgabe |
|---|---|---|
| Platzsuche | [`src/text/anordnung.rs`](../../src/text/anordnung.rs) | Rechnet nur mit Rechtecken, kennt keine Fachmodule |
| Erkennen und Benennen | [`src/text/schild.rs`](../../src/text/schild.rs) | Zeilen und Hintergrund zusammenfassen, Kennung, Handlage |
| Bildschirm | [`src/text/bildschirm.rs`](../../src/text/bildschirm.rs) | Geht nach dem Zeichnen über die Zeichenliste |
| Papier | [`src/text/papierbild.rs`](../../src/text/papierbild.rs) | Planblatt, Planbuch, PDF |
| Versetzen mit der Maus | [`src/text/versetzen.rs`](../../src/text/versetzen.rs) | Ziehen, Esc, Rechtsklick |
| KI-Agent | [`src/text/agent.rs`](../../src/text/agent.rs) | Fachauftrag „Beschriftungen“ |

### Reihenfolge

1. Von Hand versetzte Beschriftungen
2. Texte, die der Anwender selbst gesetzt hat, Achsnamen in ihrer Blase, Legenden und Tabellen
3. Maße und Koten, dann Raumstempel, dann übrige Texte

Texte aus den ersten beiden Gruppen bleiben stehen, die anderen weichen aus. Liegen zwei Handlagen aufeinander, weicht die zweite.

### Wo sie gilt

| Darstellung | Anordnen | Einzeln versetzen |
|---|---|---|
| Grundriss am Bildschirm und auf dem Blatt | ja | ja |
| Schnitt A–A am Bildschirm und auf dem Blatt | ja | ja |
| Maßketten am Rand des Planblatts | ja | nur über den KI-Agenten, weil sie am Bildschirm nicht erscheinen |
| Ansichten und weitere Quellen des Planbuchs | ja | nein |
| Lageplan der Leitungen, Grundstück, Abstandsschnitt, Regenwasser, Erdarbeiten, Hanghaus | ja | nein |
| Detailzeichnungen aus DET-05 | nein, sie ordnen ihre Texte selbst | nein |

### Maßstab

Schriftgrößen gelten in Papiermillimetern und bleiben in jedem Maßstab gleich. Die Anordnung wird je Maßstab neu gerechnet. Eine Handlage ist im Modell gespeichert und gilt für alle Maßstäbe. Auf dem Papier fehlt kein Text. Am Bildschirm steht weit herausgezoomt statt eines Texts ohne freien Platz ein Punkt.

### Bedienung

- Ziehen an einer Maßzahl, Kote oder Beschriftung versetzt sie. Esc bricht ab. Ein Zug ist ein Schritt für Strg+Z.
- Im Grundriss öffnet ein Rechtsklick auf eine versetzte Beschriftung das Menü mit „Automatisch anordnen“. Im Schnitt löst der Rechtsklick die Handlage direkt.
- Ein Klick auf eine Maßzahl ändert wie bisher das Maß.
- Im Grundriss gehen Bauteile vor. Liegt eine Beschriftung über einem Bauteil, lässt sich dort nur die Maßzahl greifen.
- Der KI-Agent nutzt dieselben Aufträge `schild_versetzen` und `schild_loesen`.

### Daten

Gespeichert werden Ansicht, Kennung, Bezugspunkt und Mitte des Texts, nie der Text selbst. Der Wert kommt immer aus dem Modell. Projekte ohne Handlage bekommen kein neues Feld, ältere Projekte öffnen unverändert. Frühere Programmversionen lesen ein Projekt mit Handlagen nicht.

Beschriftungen ohne eigene Kennung erkennt das Programm am Text. Dezimalzahlen zählen dabei nicht, damit ein neuer Wert die Zuordnung nicht löst. Gleiche Kennungen unterscheidet der Bezugspunkt bis 3 m Abstand. Diese 3 m sind eine Festlegung für die Bedienung und keine Fachregel.

## Auffälligkeiten aus den Prüfbildern

| Befund | Änderung |
|---|---|
| Kennungen der Brandabschnitte im Hotel übereinander | Gemeinsame Anordnung im Grundriss |
| Höhenkoten im Schnitt übereinander | Koten haben eigene Kennungen und weichen aus. Es entfallen nur doppelte Höhen. |
| Texte in Leitungs- und Grundstücksplänen übereinander | Gemeinsame Anordnung, Legenden bleiben frei |
| „Hochpunkt“ und „Tiefpunkt“ im Kellerplan abgeschnitten | Der Ausschnitt zeigt auch Drainage und Lichtschächte. Er passt sich an, wenn die Kennzahlenleiste erscheint. |
| „1 Räume“ | Einzahl und Mehrzahl in Brandschutz, Einheiten und Möblierung |

## Tests

| Test | Prüft |
|---|---|
| `text::anordnung::tests` | Platzsuche mit Handrechnung |
| `text::papierbild::tests` | Platz für ein Verweiszeichen mit Handrechnung |
| `text::schild::tests` | Erkennen, Kennung, Zuordnung, Einzahl |
| `text::plantests::*_ohne_ueberlagerung` | Fünf Referenzgebäude, alle Geschosse, zwei Schnitte, 1:50 und 1:100 |
| `text::plantests::wand_verschieben_mass_folgt_text_bleibt` | Abnahme am Referenzwohnhaus mit Rücknahme |
| `text::plantests::handlage_gilt_in_jedem_massstab_und_laesst_sich_loesen` | 1:20 bis 1:200 |
| `text::plantests::speichern_und_altes_projekt` | Datei schreiben und lesen, Projekt ohne Handlagen |
| `text::plantests::agent_versetzt_ueber_denselben_auftrag` | Gleiches Ergebnis wie von Hand |
| `text::plantests::kellertexte_stehen_vollstaendig_im_bild` | Hoch- und Tiefpunkt |
| `text::plantests::referenzhotel_bleibt_fluessig` | Zeit der Anordnung je Bild |
| `text::plantests::hinweislinien_bleiben_im_hotel_kurz` | Höchstens jeder zwanzigste Text über 6 cm vom Bezug |
| `text::tests::bedientest_masszahl_versetzen` | Ziehen, Esc, Strg+Z, Rechtsklick |

Fünf Prüfbilder sind aufgenommen: „Beschriftung-Hotel-OG1“, „Beschriftung-Hotel-Schnitt“, „Beschriftung-Keller“, „Beschriftung-Versetzt“ und „Beschriftung-Versetzt-Wand-verschoben“. Für Leitungen und Grundstück genügen die vorhandenen Bilder.

## Grenzen

- Ein frei gezeichnetes Maß ohne Bindung folgt keiner Wand. Das war vorher so. Mitlaufende Maße entstehen über „Maßbindungen“, Maßketten auf dem Blatt folgen immer.
- Handlagen im Grundriss hängen wie die freien Texte an der Nummer des Geschosses.
- Eine Handlage im Schnitt gilt für die aktuelle Schnittlinie. Wird die Linie verlegt, bleibt der Abstand zu ihrem Anfang gleich.
- Zwei feste Texte, etwa zwei selbst gesetzte, dürfen sich weiter überdecken.
- Auswahlmaße und Griffe entstehen nach der Anordnung und können einen Text kurz verdecken.
- Liegt kein Text mehr im erlaubten Umkreis frei, meldet die Zeichnung das im Test. Auf dem Blatt steht der Text dann an seiner Ausgangslage.

## Stand von DET-05

DET-05 ist „In Prüfung“. Die Detailstufen sind übersetzt und getestet, Schriftgrößen in Papiermillimetern und Blattmaßstäbe sind vorhanden. Mehr brauchte PLN-07 nicht. Für Detailserien bleibt offen:

- Maße und Texte in den Detailzeichnungen lassen sich nicht einzeln versetzen. `src/detailstufe/anordnung.rs` ordnet sie weiter selbst.
- Prüfung am Ausdruck und Praxistest aus DET-05
- Gegenlesen der Fachbegriffe in Italienisch, Englisch und Französisch

## Offen

- Prüfung am Ausdruck
