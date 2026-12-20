# BIM-10 · Wandaufbauten im möblierten Hanghaus

[Beispiel starten](../../KIONOV-Moebel.cmd) · [Einrichtung](../ENT-01/Moebel.md) · [Typen und lokale Ausnahmen](../KER-05/Wandtypen.md)

## Vom Raum zum Wandtyp

1. Im Hanghaus **Bauteile → Ziegel 25** wählen. Das Beispiel enthält eine Typvorlage, die zunächst keiner Wand zugeordnet ist. Die Suche findet auch die Kerndicke und das Material.
2. **Innenwand · beidseitig verputzt** verwendet einen Mauerwerkskern mit gleicher Putzdicke auf beiden Seiten. Im Beispiel ergeben 250 mm Kern und zweimal 15 mm Putz eine Wanddicke von **280 mm**. Die Bezeichnung Ziegel 25 beschreibt die Entwurfsabsicht. Ein Herstellerprodukt ist damit noch nicht festgelegt.
3. Im Bereich **Bauteile zuordnen** die gewünschten Wände wählen. Vor der Übernahme die Höhe des Projekttyps und lokale Ausnahmen prüfen. Eine Änderung am Typ wirkt auf alle zugeordneten Wände, soweit die jeweilige Eigenschaft dem Typ folgt. Die Typvorschau zeigt Geschosse, Mengenänderungen und betroffene Stellplätze. Mit dem Mauszeiger über dem Hinweis erscheinen Verschiebungen und offene Stellen.
4. **Mit Möbeln übernehmen** verschiebt betroffene bewegliche Möbel innerhalb ihres Raums. Wenn einzelne Stellplätze offen bleiben, übernimmt **Trotzdem übernehmen** nur die gefundenen Verschiebungen zusammen mit der Bauteiländerung. Fixierte und blockierte Möbel bleiben stehen. Bei ausgeschaltetem **Möbel mitführen** bewegt sich kein Möbel. Mit **Möbel und Materialien → Stellplätze prüfen** die verbliebenen Konflikte bearbeiten. Strg+Z nimmt die Typänderung samt Verschiebungen zurück.

Zum Anlegen eines eigenen Typs ohne Vorauswahl einer Gruppe im Einrichtungsfenster **Bauteile → Wandtypen** wählen. Im normalen Grundriss führt eine ausgewählte Wand über **Strg+K → Bauteiltypen** zur vorhandenen Typzuordnung. Beim erstmaligen Anlegen im normalen Grundriss sind auch freie Wände gleicher Abmessungen vorausgewählt.

## Vom Büro in ein zweites Projekt

**Als Bürotyp sichern …** legt eine neue Datei mit der Endung `.kwand` im gewählten Ordner an. Die Datei enthält Name, Schichten, Materialzuordnung, Fensterlage, Fuge und Überdämmung. Sie enthält weder Wandpositionen noch Projekthöhen, statische Tragabsicht, Türstürze oder Fußbodenaufbauten. Das Sichern der Datei ist unabhängig von der späteren Projektübernahme.

Im zweiten Projekt im Wandtyp **Bürotyp öffnen …** für eine einzelne Datei wählen. Über **Büroordner …** lassen sich die Versionen eines Ordners nach Name, Baustoff oder Dicke filtern. Die neueste Version steht innerhalb ihrer Reihe oben. Ein Ordner darf bis zu 512 Wanddateien und 8 MiB umfassen. **Typ übernehmen** bettet den vollständigen Stand lokal ein. Der Büroordner kann anschließend fehlen. Die Datei wird beim Öffnen des Projekts nicht erneut eingelesen.

Für einen geänderten Aufbau im ursprünglichen Ordner **Neue Version …** wählen. Die bisherige Datei bleibt bestehen. Eine konkurrierende Veröffentlichung derselben Nummer wird abgewiesen. Die Datei benötigt einen Ordner mit Unterstützung für harte Dateiverknüpfungen. Der Dateiname verwendet eine stabile Reihenkennung und die Versionsnummer. **Version laden …** akzeptiert nur einen neueren Nachfolger derselben Reihe. SHA-256 dient der Integritätsprüfung und bestätigt keine Urheberschaft.

Bei einer lokalen Abweichung erscheint **Projektvariante**. **Eigene Reihe …** sichert sie separat. **Bürostand wiederherstellen** setzt den Entwurf auf die im Projekt enthaltene Version zurück. Eine Projektänderung lässt sich mit **Strg+Z** rückgängig machen. Eine bereits geschriebene Bürodatei bleibt davon unberührt.

## Eigenen Baustoff eintragen

Für **Ziegel 25** unter **Baustoffe der Innenwand** den Kern und den Putz beider Seiten wählen. Die Vorlage im Hanghaus enthält synthetische Daten. Bei älteren Projekten bleibt eine fehlende Materialzuordnung offen. Die Auswahl zeigt auch passende Baustoffe aus dem zuvor unter **Baustoffe** eingelesenen Büroordner.

Für einen gedämmten Katalogaufbau den gemeinsamen Wandaufbau einschalten und im Feld **Aufbau wählen** eine Vorlage wählen. Unter **Baustoffe und Kennwerte** eine Schicht öffnen. Name, Quelle mit Stand, Wärmeleitfähigkeit λ, Rohdichte ρ, spezifische Wärmekapazität c und Wasserdampfdiffusionswiderstandszahl μ bearbeiten. **Baustoff übernehmen** erzeugt eine eigene Kopie. Die bisherige Wand-Schalldämmung und die Absorptionswerte der geänderten Schicht entfallen. Unveränderte Materialien bleiben erhalten. Die Eingabeprüfung ersetzt keine fachliche Prüfung der Daten.

Die Kennwerte sind im gemeinsamen Vierlagenkatalog an den gewählten Aufbau gebunden. Ein Wechsel der Schichtstärke oder des Systems löst dessen Zuordnung. Der ungedämmte Innenwandtyp hat noch keine eigene Produktdatenbank. Die allgemeine Bauteilbibliothek für Fachberechnungen bleibt separat.

## Einzelwand im laufenden Gespräch

| Sprache | Auftrag |
|---|---|
| Deutsch | Kopiere den Aufbau Ziegel 25. |
| Italienisch | Copia la stratigrafia Ziegel 25. |

Der getippte Befehl nutzt die Auswahl. Im laufenden Gespräch zählt das gebundene Ziel, auch während im OG weitergezeichnet wird. Der lokale Befehl liest den benannten Typ aus dem Projekt und kopiert seinen Aufbau einmalig. Die Wand bleibt unabhängig vom Typ und kann weiter detailliert werden. Der Befehl ändert weder die Wandhöhe noch die Tragabsicht. Bei veraltetem Ziel, vorhandener gemeinsamer Aufbaubindung, eigener Fachzuordnung oder ungelöstem neuen Stellplatzkonflikt bleibt die Wand unverändert. Der Wandauftrag lässt sich im Gespräch zusammen mit seinen Möbelverschiebungen gezielt zurücknehmen.

## Prüfgrenzen

Die [Stellplatzprüfung](../ENT-01/Moebel.md) vergleicht den Zustand vor und nach der Änderung. Beim Zeichnen sieht man das Ergebnis nach dem Absetzen. Eine laufende Vorschau während des Ziehens steht aus. Die Automatik passt keine Leitungen oder Anschlüsse an. [Einzelne Baustoffe](Baustoffe.md) lassen sich bei vierschichtigen Katalogwänden und beidseitig verputzten Innenwänden typübergreifend verwalten.

## Prüfstand am 15. Dezember 2026

Im Quellstand `e4d93c4` bestanden unter Windows in Debug und Release jeweils 1.121 Tests, davon 1.007 im CAD, 46 im Aufmaßkern, 18 im Bildkern und 50 im Geometriekern. 43 Tests je Lauf waren als ignoriert markiert. Die Offline-Roadmap bestand die Prüfung in Edge bei fünf Fensterbreiten.

- Der Versionsvergleich bewahrte eine lokale Ausnahme und die Höhenvorgabe des Zielprojekts. Nach der Rücknahme von V2 auf V1 wurden beide Vorlagendateien entfernt. Der erneute Ladevorgang aus einer echten KPLAN-Datei ergab denselben Dokument- und Buchstand. Eine manipulierte Prüfsumme, eine fremde Versionsreihe und eine doppelte Veröffentlichung wurden abgewiesen.
- Bei sieben einzeln auf 520 mm verbreiterten Wänden im Hanghaus meldete die Typvorschau neu belegte Stellplätze. Die Einrichtung blieb unverändert. Die Testdicke dient ausschließlich der Konfliktprobe.
- Die Gesprächsprobe verarbeitete den deutschen und italienischen Kopierauftrag ab dem transkribierten Text. Der Folgeauftrag mit Tragabsicht, mittiger 900-mm-Tür und Anschlussprüfung wurde als synthetische strukturierte Antwort eingespielt. Der Test prüfte die Meldungen zu Sturz und Decke, die unveränderte Arbeit im OG und die getrennte Rücknahme beider Schritte im EG. Eine statische Prüfung ist damit nicht verbunden.
- Simulierte Klicks in der nativen Oberfläche führten vom eingerichteten Geschoss über **Bauteile → Ziegel 25** in die Typbearbeitung und zurück. Getestet wurden 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 620. Der Materialwechsel über die Suche funktionierte auch bei 720 × 640.
- Der lokale Start mit **KIONOV-Moebel.cmd** ergab ein reagierendes Windows-Fenster mit `--moebel --cpu`. Die GPU-Startstörung bleibt offen. Der native Dateidialog, die visuelle Kontrolle des geöffneten Fensters, Linux, Mikrofon und der Live-Dienst wurden in dieser Prüfung nicht verifiziert.
