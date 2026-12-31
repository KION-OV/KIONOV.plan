# KI-10 · Fachaufträge für den Agenten

Stand 26. Dezember 2026 · Vorarbeit zu Paket KI-10 · nur synthetische Daten

**Prüfstand:** Übersetzt. Alle Tests dieses Pakets bestanden im gemeinsamen Release-Lauf des zweiten Parallellaufs am 24. Dezember 2026, kein Fehler. Die Aufträge zu Tragwerk, Warmwasser, Schmutzwasser und Regenwasser kamen später dazu und bestanden im Release-Lauf am 25. Dezember 2026. Der Auftrag zum Fenster- und Türanschluss kam am 26. Dezember 2026 dazu. Er bestand wie die Aufträge zu Stromlaufplan (ELT-09), Strangschema (SAN-06), Solaranlage (BIM-22) und Gründach (BIM-23) seine Tests im gemeinsamen Release-Lauf am 26. Dezember 2026. Mit einem echten Sprachmodell wurde nicht geprüft. Die Prüfberichte der angeschlossenen Fachmodule gelten nur für deren eigene Funktionen.

## Umfang

Alle Fachaufträge stehen in einem [gemeinsamen Verzeichnis](../../src/agent/fachauftraege.rs). Jeder trägt Namen, Beschreibung, Schema, Auszug, Vorschau und Ausführung in seiner Datei `fachauftrag.rs` ein. Gerechnet und geändert wird weiter im Modul, über dieselben Fachoperationen wie von Hand. An der Fachlogik ändert sich nichts.

| Fachauftrag | Was der Agent vorschlagen kann | Rücknahme |
| --- | --- | --- |
| [Bewegungsflächen](../../src/barrierefrei/fachauftrag.rs) | anlegen, ändern, verschieben, entfernen | Strg+Z |
| [Bestand prüfen](../../src/bestandspruefung/fachauftrag.rs) | Übersicht als Auskunft, Kontrollmessung als Beleg | Strg+Z |
| [Scan-Kandidaten](../../src/laserscan/kandidaten/fachauftrag.rs) | vorhandene Kandidaten bestätigen und übernehmen | Strg+Z |
| [Trinkwasser](../../src/trinkwasser/fachauftrag.rs) | Kennwerte mit Quelle, Objekte zuordnen und anschließen | Strg+Z |
| [Warmwasser](../../src/trinkwasser/warmwasser/fachauftrag.rs) | Temperaturen, Erwärmer, Zapfungen und Zirkulation mit Quelle | Strg+Z |
| [Schmutzwasser](../../src/abwasser/fachauftrag.rs) | Anschlusswerte, Vorgaben und Höhen mit Quelle | Strg+Z |
| [Dachentwässerung](../../src/regenwasser/fachauftrag.rs) | Regenspende, Beiwerte, Rinnen und Fallrohre | Strg+Z |
| [Regenwasseranlagen](../../src/regenwasser/speicher/fachauftrag.rs) | Angaben zu Rückhaltung und Versickerung | Strg+Z |
| [Tragwerksangaben](../../src/agent/tragwerk/fachauftrag.rs) | Eingaben für das Tragwerk, ohne Rechnung und Freigabe | Strg+Z |
| [Fenster- und Türanschluss](../../src/anschlussdetail/fachauftrag.rs) | Dämmung, Abdichtung, Befestigung und Sonnenschutz mit Quelle | Strg+Z |
| [Strangschema](../../src/strangschema/fachauftrag.rs) | Medium, Kennzeichen der Stränge, Nennweiten mit Quelle und Planstand ([SAN-06](../SAN-06/Strangschema.md)) | Strg+Z |
| [Wände und Attika am Dach](../../src/baukoerper/dach/fachauftrag.rs) | Außen- und Innenwände bis zum Dach führen, Fenster und Öffnungen im Giebel setzen, ändern oder entfernen, Attika abdecken, Fußpfette und Traufbrett setzen ([BIM-13](../BIM-13/Dach.md)) | Strg+Z |
| [Gründach](../../src/gruendach/fachauftrag.rs) | begrünte Flächen, Schichten, Streifen, Kies und Durchdringungen, Lasten und Beiwerte mit Quelle ([BIM-23](../BIM-23/Gruendach.md)) | Strg+Z |
| [Solaranlage](../../src/solar/fachauftrag.rs) | Module nach Datenblatt, Modulfelder belegen, ändern oder entfernen ([BIM-22](../BIM-22/Solaranlage.md)) | Strg+Z |
| [Balkone](../../src/balkon/fachauftrag.rs) | Balkone, Loggien und Terrassen anlegen, auch mehrere in einem Schritt, ändern oder entfernen, Lasten mit Quelle ([BIM-32](../BIM-32/Balkone.md)) | Strg+Z |
| [Stromlaufplan](../../src/elektro/fachauftrag.rs) | Verteilerwechsel, Schutzgeräte mit Quelle, Klemmen, Planstand | Strg+Z |
| [Einspeisung der Verteiler](../../src/elektro/fachauftrag.rs) | Netzform, Zähler, Überspannungsschutz und Zuleitung mit Quelle, Klemmen beider Enden | Strg+Z |
| [Gelände](../../src/gelaende/erdarbeit/hanghaus/formen/fachauftrag.rs) | Punkte, Bruchkanten, Höhenlinien, Aussparungen und Bearbeitungsgrenze, dazu Höhen und Profile als Auskunft ([LAND-02](../LAND-02/Gelaendemodell.md)) | Strg+Z |
| [Regelprofile](../../src/regelwerk/fachauftrag.rs) | Projektbezug, Katalog, Auswahl, Regelstand einfrieren | Strg+Z |
| [Blender-Rückgabe](../../src/blender/fachauftrag.rs) | geprüfte Teile übernehmen, Varianten verwalten | Strg+Z |
| [BCF-Aufgaben](../../src/bcf/fenster/fachauftrag.rs) | Status, Kommentar, neues Thema im geöffneten Paket | eigener Schritt im BCF-Bereich |

Prüfen, Freigeben und Widerrufen von Regelprofilen bleibt Personen vorbehalten. Das gilt auch für die Freigabe eines Fensteranschlusses.

## Grenze zu den spezialisierten Modulen

PLAN führt das Modell und übernimmt geprüfte Rückgaben. Fragt jemand nach einer Leistung eines anderen KIONOV-Moduls, nennt der Agent dieses Modul und den Weg über „Baustelle → Fachmodule“ ([grenze.rs](../../src/agent/fachauftraege/grenze.rs)).

| Frage nach | Fachmodul |
| --- | --- |
| Statik, Tragfähigkeit, Bewehrung | Bereich „Tragwerk“ in PLAN, seit [STR-17](../STR-17/Agent.md) |
| Energiebedarf, thermische Zonen | KIONOV.energy |
| Wärmebrücken, Feuchte, Wärmeverluste | KIONOV.buildingphysics, unter „Fachmodule“ noch nicht aufgeführt |
| Bauteile in Scans oder Fotos erkennen | KIONOV.survey |
| Kollisionen | KIONOV.coordinate |

- Eindeutige Fragen erkennt das Programm vor dem Senden, auch ohne KI. Es wird nichts übertragen, gerechnet oder geändert.
- Zeichenaufträge, die zum Beispiel die Statik nur erwähnen, laufen weiter wie bisher.
- In den Fachaufträgen kann auch das Sprachmodell auf ein Fachmodul verweisen. Den Text dazu schreibt das Programm.
- Bei den Scan-Kandidaten bestätigt der Agent nur, was schon im Projekt steht. Verwerfen und Wiederöffnen bleibt im Scanbereich.
- Für die raumweise Heizlast ist noch kein Modul festgelegt. Der Agent nennt dafür keines.

## Ablauf im Agentenpanel

1. Über der Eingabe einen Fachauftrag wählen und beschreiben, was sich ändern soll.
2. Der Agent antwortet mit einem Vorschlag oder einer Rückfrage. Das Programm prüft Form, Kennungen und Werte.
3. Die Karte zeigt Anlass, betroffene Bauteile, Änderungen und Unsicherheiten. Bis hier ist nichts geändert.
4. „Annehmen“ führt die Fachoperation aus. „Zurücknehmen“ stellt den vorigen Stand her, solange danach nichts anderes geschehen ist.

Unsicherheiten kommen aus zwei Quellen: was der Agent nennt und was das Modul selbst erkennt, zum Beispiel eine fehlende Quelle oder einen verdeckten Abschnitt im Scan.

## Modellstand

Jeder Vorschlag gehört zu Projekt, Revision und aktivem Geschoss. Bei Blender kommt die geladene Prüfung dazu, bei BCF der Inhalt des Pakets.

- Ändert sich der Stand während der Anfrage, wird die Antwort verworfen. Es entsteht keine Karte.
- Ändert er sich danach, steht auf der Karte „veraltet“. „Annehmen“ entfällt. „Erneut prüfen“ rechnet die Vorschau auf ausdrücklichen Wunsch neu.
- Vor der Übernahme rechnet das Programm die Vorschau noch einmal. Weicht sie von der Karte ab, wird nichts übernommen.
- Ein Projektwechsel beendet laufende Anfragen und offene Vorschläge.

## Übertragung

- Das eingebaute Sprachmodell läuft auf diesem Rechner.
- Bei ChatGPT gilt die vorhandene Einzelfreigabe unverändert. Sie zeigt den vollständigen Text, bevor etwas gesendet wird. Ändert sich das Projekt, verfällt sie.
- „Ohne KI“ sendet nichts und weicht auf keinen anderen Dienst aus. Ein fertiger Auftrag lässt sich als JSON einfügen und durchläuft dieselbe Prüfung.
- Der Auszug enthält nur Angaben zum gewählten Fachauftrag und ist auf 5000 Byte begrenzt. Gekürzte Listen nennen die Zahl der fehlenden Einträge.
- Nicht enthalten sind Punktwolken, Netze, Dateinamen, Kommentare und Verfasser aus BCF, Verantwortliche aus Regelprofilen, eingetragene Quellen und die Projektkennung.
- Titel und Beschreibungen aus BCF-Paketen und eigene Bezeichnungen im Projekt sind freier Text. Vor einer externen Freigabe bitte auf vertrauliche Angaben prüfen.

## Form der Antwort

```json
{"fachauftrag": "scan_kandidaten",
 "anlass": "Die Stütze ist im Scan vollständig gemessen.",
 "unsicherheiten": ["Der Baustoff ist angenommen."],
 "auftrag": {"vorgang": "bestaetigen", "kandidat": 1, "typ": "S-STB30"}}
```

Für eine Rückfrage genügt `{"fachauftrag": "…", "frage": "…"}`. Unbekannte Felder, ein fremder Name und fehlende Angaben zu Anlass oder Unsicherheiten werden abgewiesen.

## Prüffälle

Alle Tests bis auf die zum Fenster- und Türanschluss sind ausgeführt und bestanden. Sie verwenden kein Sprachmodell und keinen externen Dienst.

**Je Fachauftrag** ein Test mit dem [gemeinsamen Ablauf](../../src/agent/fachauftraege/probe.rs):

- ungültiges JSON, fremder Fachteil und unbekanntes Bauteil ergeben eine Meldung ohne Karte
- die Anfrage passt in die Grenzen der Einzelfreigabe
- eine Antwort auf altem Stand wird verworfen
- die Karte entspricht der Vorschau, Modell und Revision bleiben gleich
- nach einer Änderung am Modell ist der Vorschlag weder aktuell noch übernehmbar
- die Übernahme ändert den Stand in einem Schritt mit dem Vermerk „Agent“
- die Rücknahme stellt den vorigen Stand her

**Zusätzlich in den Modulen:** begrenzter Auszug, Übersicht ohne Übernahme, keine Freigabe durch den Agenten, verdeckte Abschnitte als Unsicherheit, neu geladene Blender-Datei und geändertes BCF-Paket als neuer Stand.

**Gemeinsam** ([tests.rs](../../src/agent/fachauftraege/tests.rs)): vollständiges Verzeichnis, Wege ohne KI und ohne Konto, Form der Antwort, Rückfrage, erneute Prüfung, Projektwechsel, Speichern der Karte, gekürzte Listen.

**Modulgrenze** ([grenze.rs](../../src/agent/fachauftraege/grenze.rs)): Fragen an Fachmodule, eigene Aufträge ohne falschen Verweis, Verweis ohne Übertragung und Änderung, Verweis in der Antwort des Agenten, keine anderen Vorgänge bei Scan-Kandidaten.

**Bedienung** ([fach.rs](../../src/interaktion/agent/fach.rs)): prüfen, annehmen und zurücknehmen bei 1440, 1280, 1024 und 720 Pixeln Breite. Eine veraltete Karte bietet kein Annehmen an.

## Grenzen

- Ein Auftrag enthält genau einen Vorgang. Mehrere Änderungen brauchen mehrere Aufträge.
- Es wartet höchstens ein Fachvorschlag.
- Die Vorschau steht als Text in der Karte. Im Plan ist sie noch nicht gezeichnet.
- BCF-Schritte liegen außerhalb des Änderungsverlaufs. Strg+Z nimmt sie nicht zurück.
- Der Agent ersetzt keine fachliche Prüfung und erteilt keine Freigabe.

## Offene Punkte

- KIONOV.buildingphysics unter „Baustelle → Fachmodule“ aufnehmen oder den Weg dorthin festlegen.
- Die Erkennung einer Frage an ein Fachmodul folgt festen Wörtern. Ungewöhnlich formulierte Fragen gehen weiter an das Sprachmodell.
- Die Oberfläche der Fachaufträge am tatsächlichen Einstieg prüfen.
- Antwortqualität mit dem eingebauten Sprachmodell und mit ChatGPT messen.
- Eigene Modellserver anschließen. Bis dahin erscheint eine Meldung und es wird nichts gesendet.
- Neue Vorgänge der parallel erweiterten Module im Schema ergänzen. Ohne Eintrag schlägt der Agent sie nicht vor.
- Der Konstruktionsagent mit Schichten und Detailvarianten gehört nicht zu diesem Teil.
