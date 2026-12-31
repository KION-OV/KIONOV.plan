# UX-03 · Modell und Auswertung in PLAN

31. Dezember 2026 · Windows x64 · 0.9.9 · lokale Entwicklung ab `f2905c4b`

## Bedienung

**Bereiche → Anordnung und Tastatur** steuert die Seiten der angedockten Flächen und die Reihenfolge der geteilten Ansichten. Trennleisten ändern die Größe. **Anordnung merken** sichert den eigenen Ausgangspunkt. **Standardanordnung** lässt diesen erhalten. Beim regulären Beenden speichert PLAN die letzte Anordnung getrennt im lokalen Profil. Modellort, Objekt und Vergleich gelten für das zugehörige Projekt, Haus und die Revision. Beim Stabvergleich muss auch der Prüfwert der Rechnung passen.

| Tasten | Wirkung |
| --- | --- |
| Strg+Alt+1 bis 4 | Tragwerk, Werkplanung, Bauphysik oder Energie |
| Strg+Alt+T / Strg+Alt+D | Tabelle / Detail umschalten |
| Strg+Alt+Enter | Tabelle, Raumliste oder Diagramme auslagern oder andocken |
| Strg+Alt+Umschalt+Enter | Detail auslagern oder andocken |
| Strg+Enter / Strg+Alt+Pos1 | Aktives Zweitfenster andocken / alle zurückholen |
| ↑ und ↓ im Tabellenfenster / Alt+Links im Plan | Objekt wählen / zur vorigen Auswahl zurück |

## Bauteile gemeinsam bearbeiten

Wähle im Grundriss mit Umschalt oder im Projektbaum und in der Tabelle mit Strg oder Umschalt und Klick weitere Bauteile desselben Geschosses. **Folgt Wand** bedeutet, dass eine Öffnung mit ihrer Wand bewegt wird. Für eine Maßänderung musst du die Öffnung selbst auswählen.

1. Wähle im Inspektor **Fenster**, **Türen** oder **Wände** und dann die gewünschte Eigenschaft. Unterschiedliche Ausgangswerte stehen neben den Kennungen.
2. Nimm einzelne Bauteile mit dem Haken aus. Örtliche Abweichungen vom Typ sind für das jeweilige Maß zunächst geschützt. Ein Typwechsel kann mehrere Maße ändern.
3. Gib z. B. `81,5 cm` ein. Ohne Einheit gilt Meter. **Enter** oder **Vorschau** zeigt den geprüften Entwurf. Für die Dauer der Vorschau stehen Änderungen in der Tabelle oben. Die Kennung im Inspektor zentriert den Grundriss. Bei einem Konflikt bleibt die ganze Gruppe unverändert.
4. **Gruppe übernehmen** legt einen gemeinsamen Schritt an. Strg+Z nimmt ihn zurück, Strg+Y wiederholt ihn. Der Vergleich merkt sich den ersten geänderten Zielgegenstand. Über **Folgen**, **Preisbasis** und **Varianten** erreichst du am einzelnen Bauteil die bestehenden Auswertungen.

Der Betragsvergleich verwendet nur beidseitig bewertete, bestätigte Positionen mit passender Phase und gleicher Preisbasis. Prüfe bei abweichender Abdeckung die Quellen und Zuordnungen einzeln. Die gemerkte Preisbasis gilt für diese Sitzung. Nach dem Neustart kannst du die gespeicherten Maße weiter vergleichen.

## Vom Netz zur Wand

1. Im eingebetteten Tragwerk öffnet **N** den Bereich **Netz und Lauf**. Die Netzprüfung zeigt die offenen Eingaben. Suche nach `W42` oder filtere nach dem Grund. Der Text eines Befunds öffnet wie bisher die Fachseite. **W42 im Plan** führt zur Wand im 2. OG des Referenzumbaus. Die Gruppierung verwendet die Objektkennungen dieses Modellstands. Die Textsuche grenzt nur die angezeigten Meldungen ein.
2. **Gleicher Befund** zeigt Wände mit derselben offenen Angabe. Bei mehreren Gründen kannst du die Ursache vor dem Sprung wählen. Ohne Einschränkung hat die offene Tragfunktion Vorrang. **Wie W42** grenzt weiter auf das Geschoss, den gebundenen Typ oder die gespeicherte Rolle ein. Eine ausgefilterte Wand kannst du über **einblenden** wieder erreichen.
3. **Zeigen** setzt den Fokus. Die Haken bilden die Gruppe. Im Grundriss tragen angehakte Wände auf dem aktuellen Geschoss eine zusätzliche Markierung. Prüfe die Anzahl der Treffer, die Auswahl und die Ausnahmen. Ein Filterwechsel hebt die Gruppenauswahl und eine erteilte Ersetzungsfreigabe auf. Die Schnellauswahl lässt belegte Rollen aus. Zum Ersetzen musst du sie einzeln anhaken und die Änderung bestätigen.
4. Bearbeite die einzelne Wand rechts oder die Gruppe in der Tabelle. Für eine belegte Rolle brauchst du Quelle und Stand. **Enter** im Textfeld übernimmt eine gültige Eingabe. **Esc** verwirft den Feldentwurf. **Strg+Z** und **Strg+Y** wirken außerhalb des Textfelds auf den gesamten Projektschritt.
5. **Wandaufbau** öffnet die Schichten im Plan. **Material im Tragwerk** führt zur Materialeingabe am selben Objekt. Bei geändertem Modellstand zunächst **Neu einlesen** wählen. Prüfe die Angaben im lokalen Tragsystem und die Herkunft der Baustoffe getrennt. Eine Rolle liefert weder fehlende Kennwerte noch eine Bestätigung des Netzes. **Im Plan zeigen** führt zurück zur Wand. **Alt+Links** stellt im Grundriss den früheren Modellort wieder her.

## Thermische Zonen

Bei ausreichend Platz steht die Zonenansicht neben dem Grundriss. Ziehe am Rand, um die Breite zu ändern. Mit **Lösen** und **Andocken** wechselst du zwischen Seitenfläche und verschiebbarem Fenster.

Unter **Lasten und Luft** findest du Räume nach Nummer, Geschoss, Nutzung, Zone oder Quelle. Ein Klick auf die Raumzeile zeigt Fläche, Volumen, Sollwert, Last und verfügbare Luftmengen. Der Stern markiert eine Annahme. **Im Plan zeigen** und **Zurück zum Ausgangsort** erhalten den Filter. Bei den Grenzflächen zuerst eine Zone wählen. Bei mehr als 200 Treffern erreichst du bei Grenzflächen und Befunden mit **Zum Ende** und **Zum Anfang** beide Listenenden. Unter **Offene Punkte** kannst du Befunde und Hinweise getrennt durchsuchen.

Über die Haken oder **Treffer wählen** bildest du eine Gruppe. Weitere Treffer ergänzen die Auswahl. **Nur Auswahl** hilft, einzelne Räume wieder auszunehmen. Prüfe die Zahl außerhalb des Filters. Wähle innere Last in W oder Heizsollwert in °C, trage Quelle und Stand ein und drücke Enter. Belegte Werte bleiben geschützt, bis du das Ersetzen ausdrücklich einschaltest. Unbeheizte Räume erhalten keinen Heizsollwert. **Raumprofil übernehmen** schreibt alle zulässigen Einträge als einen Schritt. Die innere Last wird je Raum einmal geführt.

## Prüfung der Gruppenbearbeitung

Zwölf gezielte Prüfungen bestanden im gemeinsamen Lauf. Nach der Korrektur der automatischen Einpassung wurden die vier betroffenen Bedienprüfungen erfolgreich wiederholt. Die Protokolle stehen lokal unter `target/profil2-test.log`, `target/profil3-test.log` und `target/profil3.log`.

- Im Wohnhaus blieben Eingabefehler ohne Übernahme. F9 und F12 erhielten in der Vorschau dieselbe Brüstung bei unterschiedlichen Breiten. F10 blieb ausgenommen, F13 und F14 folgten nur W3. Die Preisabdeckung änderte sich. Die Ansicht zeigt die offene Grundlage und keine Gesamtdifferenz.
- Im Hotel führte der Weg vom Restaurant E.19 zum Modellort und zurück. 13 ausgewählte Räume erhielten in einem Schritt einen belegten Lastwert. Das Restaurant blieb ausgenommen. Strg+Z und Strg+Y stellten beide Zustände wieder her. Beim Wechsel von 1280 × 800 auf 2560 × 1440 wuchs der eingepasste Plan mit. Ein manuell gewählter Ausschnitt blieb bei der nächsten Größenänderung erhalten.
- 210 gezeichnete Räume prüften das Ende der scrollenden Liste. Die Zeilen 201 und 210 erhielten je 125,5 W. Zeile 206 blieb ausgenommen. Die Gebäudesumme war 251 W.
- Für die native Sichtkontrolle jeweils mit `--cae-probe --fensterprobe=2560-100` und `--cae-nur=Wohnhaus-Gruppe` oder `--cae-nur=Hotel-Profil` starten. Die zwei Aufnahmen liegen in `target/CAE/0.9.9/2560-100`.

## Bedienprobe am Referenzumbau

Am 31. Dezember bestanden zwölf gezielte Tests. Nach der letzten Korrektur an Markierung und Formular bestanden alle vier betroffenen Prüfungen erneut. Die Protokolle stehen lokal in `target/w42c-test.log`, `target/w42d-test.log` und `target/w42.log`.

- Der egui-Test wechselt vom EG über N und die Suche nach W42 in das 2. OG, markiert die Gruppe, ändert den Filter und prüft das Aufheben der Auswahl. Eine Quelle ohne Stand bleibt ohne Wirkung. Rolle, Quelle und Stand ergeben einen Projektschritt. Nach Rücknahme und Wiederholung führt der Weg über die ausgefilterte Wand zum Materialfeld, zurück zum Ausschnitt und zur früheren Auswahl im EG. Geprüft wurde der Zugang zum Materialfeld. Der Test ändert keinen Materialkennwert und startet keinen FEM-Lauf.
- Die native Aufnahme `target/CAE/0.9.9/2560-100/Umbau-W42.png` zeigt den Stand vor der Eingabe. Unter 28 Wänden mit offener Tragfunktion sind im 2. OG zehn Wände aus zwei Typen ausgewählt. Die Haken liegen außerhalb der Öffnungen. W42 bleibt im Baum und im Inspektor gewählt. Die Stoffquelle und das Material im Tragwerk sind offen. Aufruf mit `--cae-probe --cae-nur=Umbau-W42 --fensterprobe=2560-100`.
- Die Typwechselprüfung nutzt je drei Wände und Türen. Eine lokale Höhenabweichung bleibt jeweils geschützt. Vorschau, Übernahme, Rücknahme und Wiederholung prüfen Modell und Typbindung. Die Listenprobe klickt am Ende der Grenzflächen und bei über 200 echten Befunden ohne Zonenzuordnung auf **Zeigen** und prüft die Zielzuordnung.

## Abgleich mit den acht Arbeitsgängen

| Arbeitsgang | Bedienung und Grenzen |
| --- | --- |
| 01 · F13 | Gemeinsame Auswahl in Baum, Grundriss, 3D und Vergleich. Die Maßprobe umfasst Abbruch, Fehler, Rücknahme und Wiederholung. |
| 02 · W42 | Sprung vom Netz ins 2. OG, Gruppenfilter, Einzelrolle mit Beleg, Materialeingabe und Rückweg. Der Netzstand und die Angaben zum Wandaufbau bleiben getrennt. |
| 03 · Anschluss | Der Detailschnitt verwendet die verfügbaren Maße und Schichten. Bei fehlendem Aufbau bleibt die Darstellung ausdrücklich schematisch. Der Anschluss im Wohnhaus und die separate Hüllprobe gehören zu verschiedenen Modellen. |
| 04 · Büro | Der Transmissionsvergleich gilt für alle Geschosse. PLAN bildet die Differenz vor der Rundung. Eine Auswahl im Grundriss ändert den Umfang nicht. |
| 05 · E.19 | Modellort und gefilterte Raumliste bleiben erreichbar. Für Lasten und Heizsollwerte gibt es die Gruppenprüfung mit Ausnahmen. |
| 06 · Änderung | Maße, Preisbasis, betroffene Positionen und Folgen sind getrennt zugänglich. Der gemerkte Kostenstand bleibt sitzungsgebunden. |
| 07 · Wärmebrücke | Einzelstrecke, Typ und Länge folgen dem Hüllstand. Fehlende Einzelwerte bleiben offen. Die Eingabe eines Zuschlags ist keine Ermittlung eines ψ-Werts. |
| 08 · T-01 | Systembild und Diagramme zeigen dieselbe Station und bei Lastsprüngen beide Seiten. Die Freigabe des Tragwerks bleibt eine eigene fachliche Aufgabe. |

Die Bedienproben verwenden die jeweiligen Referenzmodelle. Sie bestätigen weder die Zahlen aus dem Gestaltungsvorschlag noch die Modellierung von Randbedingungen im separaten Bauphysikzweig. Eine gemeinsame Abnahme über die Zweige hinweg steht aus.

## Frühere Prüfungen

Vier gezielte Tests bestanden am Stand `466d6ccb`. Die unveränderte Prüfung `analysis_tabs_fit_two_desktops` kontrolliert Analyse und Fußleiste bei 1024 × 620 und 1440 × 900. Der Bedienablauf prüft Auswahl, Vergleich, Esc, fehlerhafte Breite, Übernahme von 0,80 m, Rücknahme, Wiederholung, Fachwechsel und Rückkehr. Ein neuer egui-Kontext und ein neu geladenes Arbeitsplatzprofil prüfen die gespeicherten Ansichten. Layoutfälle decken einen fehlenden linken Bildschirm und 125 sowie 200 Prozent Skalierung ab.

Der native WQHD-Lauf mit `--cae-probe --cae-fenster --fensterprobe=2560-100` prüft die Auswahl im ausgelagerten Fenster, Andocken, Rückholen und Kamerarückkehr nach Maximierung. Die Aufnahmen liegen unter `target/CAE/0.9.9/2560-100`. F13 grenzt im Referenzwohnhaus an R 04, W3 an R 04 und R 05. Die Hüllprobe verwendet ein eigenes Modell. Die Spalte Stand bleibt neben dem Vergleich sichtbar. Alle drei F13-Messungen ergaben getrennte Maßtexte.

Nach der Achsen- und Bildlaufkorrektur wurde gezielt `--cae-probe --cae-nur=Buero-Traeger --fensterprobe=2560-100` ausgeführt. T-01 zeigt beide Seiten des Lastsprungs bei 3,00 m, einschließlich erneuter Zuordnung aus JSON. Der Überschlag ersetzt keinen Nachweis.

Ein physischer Monitorwechsel und das Abziehen im Betrieb bleiben ungeprüft. Die neun früheren Größenläufe gehören zu `319e0692`. Eine vollständige Regression und die unabhängige Fachabnahme stehen aus.
