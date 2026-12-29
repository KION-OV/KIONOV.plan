# EUR-08 · Gemeinde und Grundstück

29. Dezember 2026. Grundlage der Abnahme ist die vorab festgelegte [Handrechnung](Handrechnung.md). Alle Vorschriften, Stellen, Bescheide und Zahlen in Beispiel und Tests sind frei erfunden.

## Was sich ändert

Bauordnung, Bebauungsplan, Grundstücksgrenzen, Auflagen und Bescheid stehen einmal im Projekt, mit Herausgeber, Fundstelle, Ausgabe, Gültigkeit und Gebiet. Baufenster ([LAND-04](../LAND-04/)) und Abstandsflächen ([LAND-14](../LAND-14/)) verweisen darauf. PLAN enthält weiterhin keine Bauvorschriften und keine Rechtswerte.

Eine Grundlage ist ein Regelprofil aus EUR-03 mit einer Art. Auswahl, Regelstand, fachliche Prüfung und Freigabe gelten dafür unverändert. Es gibt keine zweite Ablage.

## Bedienung

Im Arbeitsbereich „Grundstück“ gibt es den Reiter **Was gilt hier**.

1. Ort und Stichtag eintragen.
2. Je Grundlage steht dort, was sie bedeutet, woher sie kommt, welche Vorgaben daraus eingetragen sind und was noch fehlt. Der Zustand steht als Wort da: Belegt, Unvollständig, Veraltet, Fehlt oder Gilt hier nicht.
3. „Eintragen …“ legt eine Grundlage an, „Neue Ausgabe …“ ersetzt die gewählte Ausgabe. „Mit Kataster verbinden“ ordnet die Grundlage der Grenzen der eingelesenen Datei zu.
4. Im Reiter „Baufenster“ wählt man zur Auflage die Grundlage. Die Ausgabe kommt von dort und wird nicht mehr abgetippt.
5. Hat sich die Ausgabe geändert, steht an der Auflage „Veraltet“. „Verglichen, Angaben gelten weiter“ bestätigt die Werte für die neue Ausgabe. Andere Werte trägt man neu ein.
6. Eine Ausnahme nennt Flurstücke, Begründung, Beleg und die Entscheidung mit Stelle und Datum. Ein eingetragener Bescheid lässt sich zuordnen.

Grundlagen und Projektbezug sind je Eingabe ein eigener Rücknahmeschritt. Änderungen an Auflagen und Ausnahmen übernimmt wie bisher „Übernehmen“ in einem Schritt.

## Regeln

| Fall | Verhalten |
| --- | --- |
| Quelle unvollständig, anderes Gebiet, am Stichtag nicht gültig, Ort oder Stichtag offen | Prüfung offen, der Grund wird genannt |
| Grundlage nicht gewählt | Prüfung offen |
| Andere Ausgabe gewählt oder Angaben geändert | Prüfung veraltet und offen |
| Verlauf ohne Grundlage | Prüfung offen |
| Kataster neu eingelesen | Grenzabstand, Abstandsfläche, Grund- und Geschossflächenzahl veraltet, bis die Grenzen neu verbunden sind |
| Ausnahme umfasst nicht jedes Flurstück des Baugrundstücks | wirkt nicht, die Anzeige nennt ihre Flurstücke |
| Ausnahme abgelehnt, ohne Entscheidung oder mit ungültigem Bescheid | wirkt nicht |
| Grenzen ohne Grundlage | Hinweis bei der Prüfung, Sperre bei der Freigabe |
| Freigabe nach einer Änderung | gilt nicht mehr und erscheint als veraltet |

Bei offener Grundlage wird das Maß weiter gezeigt, aber nicht beurteilt.

## KI-Agent

Der Fachauftrag „Was auf dem Grundstück gilt“ trägt Grundlagen ein, verbindet die Grenzen und gibt Auskunft. Er nutzt dieselben Operationen wie die Oberfläche. Ausnahmen kann der Agent nur vormerken. Entscheiden, Werte für eine neue Ausgabe bestätigen und freigeben kann er nicht.

## Ältere Projekte

Neue Felder fehlen in alten Dateien und werden ohne Angabe nicht geschrieben. Prüfsummen eingefrorener Regelstände bleiben gleich. Alte Ausnahmen ohne Flurstück und Entscheidung und alte Verläufe ohne Grundlage zählen als unvollständig. Eine frühere Freigabe kann deshalb verfallen, bis die Angaben ergänzt sind.

## Prüfungen

`src/grundstueck/auflagen/gemeindetests.rs` prüft die Handrechnung: zwei Flurstücke, Ausnahme nur auf 201/1, abgelehnte und fehlende Entscheidung, fehlende Grundlagen, neue Ausgabe samt Rücknahme, neues Kataster, Freigabe und ihren Verfall, Übersicht, Eingabefehler, ältere Projekte und den KI-Agenten. In den Tests zu LAND-04 und LAND-14 sind nur die neuen Pflichtangaben ergänzt, die Sollwerte sind unverändert.

## Grenzen

- Eine Auflage, deren Grundlage für ein anderes Flurstück gilt, bleibt offen. Sie entfällt nicht von selbst.
- PLAN prüft nicht, ob eine eingetragene Fundstelle stimmt oder ob eine Vorschrift fehlt.
- Namen bei Entscheidung und Freigabe sind keine Unterschrift.
- Es sind keine echten örtlichen Vorschriften hinterlegt.
- Die Oberfläche gibt es nur auf Deutsch.

## Offener Prüfstand

- Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein.
- Die Prüfbilder „Grundlagen-Uebersicht“ und „Grundlagen-Ausnahme“ sind aufgenommen und angesehen.
- Bedienung im laufenden Programm und fachliche Abnahme an einem echten Bescheid stehen aus.
