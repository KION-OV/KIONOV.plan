# CAD NG · Kurzhandbuch für den lokalen Pilot

[Zur Testmappe](Start.md) · [Guida in italiano](Guida-IT.md)

## 1. Mit einer Kopie beginnen

Die bereitgestellte Windows-Anwendung ohne Startparameter öffnen. **Leeres Blatt** beginnt ein neues Projekt. **Letzte Datei** führt zum zuletzt verwendeten Pfad. **Haus am Hof** lädt das eingebaute Beispiel. Für die Büroaufgabe stattdessen Hof.json (`Beispiel/Hof.json`, lokal) in ein lokales Arbeitsverzeichnis kopieren und diese Kopie über **Strg+O** öffnen. Sie enthält zusätzlich ein vorbereitetes Planbuch.

Mit **Strg+Umschalt+S** als neue Projektdatei speichern. **Strg+S** sichert den übernommenen Stand. Unbestätigte Vorschläge gehören nicht dazu. Die Datei enthält die Objektkennungen, die für einen Vergleich über Revisionen stabil bleiben sollen. Für die Umbauaufgabe keine neuen IFC-Kennungen erzeugen.

## 2. Zeichnen, prüfen, korrigieren

**F1** zeigt die Tastaturhilfe im Grundriss. **Strg+K** öffnet die Befehlssuche. Einen Begriff wie „Wand“ eingeben, mit Pfeiltasten wählen und mit **Enter** starten. Außerhalb eines Textfelds funktionieren die einzelnen Tasten direkt.

| Ziel | Vorgehen |
|---|---|
| Waagrechte Wand | **W** drücken. `=0;0` eingeben, **Enter**. Danach `4m<0` eingeben, **Enter**. Mit **Esc** den Wandzug beenden. **Pos1** passt den Ausschnitt an. |
| Fenster | **F** drücken. `90 cm` eingeben, **Enter**. Auf die Wandmitte zeigen. Erst bei „Mittelpunkt“ klicken. **V** wählt das fertige Bauteil. |
| Koordinaten | `=2;3` bezeichnet X und Y ab Ursprung in Metern. `2;3` bezeichnet den Versatz ab dem letzten Punkt. Im Grundriss wächst Y nach unten. |
| Änderung zurücknehmen | **Strg+Z** nimmt den letzten übernommenen Schritt zurück. **Strg+Y** wiederholt ihn. Einen offenen geometrischen Vorschlag verwirft **Esc**. |
| Zusammenhang prüfen | **S** öffnet den Gebäudeschnitt, **D** das Detail, **J** die Detailserie. Im Modellmenü stehen unter anderem Raumbuch, Umbauphasen und Planbuch. |

### Architektur

Im EG mit **V** das südwestliche Fenster F-21 an Wand W-05 wählen. Die Breite rechts in der Bauteilbearbeitung auf 1,80 m setzen und die Mitte beibehalten. Die Einheit direkt am Eingabefeld beachten. Die Öffnung und beide Nachbarn kontrollieren. Für die Mengen **P** drücken und die Öffnungsliste ansehen.

### Technik

Im Arbeitsbereich **Elektro** die Leuchte **L-31** im EG auswählen. Gruppe und Leistung prüfen. Den Leistungswert anklicken, 30 W eintragen und die Vorschau prüfen. Erst **Übernehmen** ändert das Projekt. **CSV-Liste** sichert die Technikdaten gesondert für alle Geschosse. Unter **Luft** die Auslässe A-35 und A-36 prüfen.

## 3. Sprachbefehle und Detailserien

Über **Datei → Sprachbefehle** Deutsch oder Italienisch wählen. Einen Beispielsatz anpassen oder nach eigenem Klick einmalig bis zu acht Sekunden diktieren. Die Erkennung braucht die optionale lokale Laufzeit. Getippte Eingaben funktionieren unabhängig davon.

- „Wähle Fenster 21“ zeigt das Ziel im Plan. Erst **Auswählen** ändert die Auswahl.
- „Dieses Fenster 1,80 m breit“ setzt eine passende Auswahl voraus. Die Anzeige nennt ID, Geschoss, Wand und Maßänderung. Bei einem falschen Ziel den Text korrigieren oder verwerfen. **Im Grundriss prüfen** übergibt den Vorschlag. Erst dort übernehmen.
- „Details für Fenster 21 und 57“ öffnet die ausgewählte Gruppe nach Prüfung. Maße und Vorlagen dort festlegen. Direkteingabe oder lokalen Agenten bewusst starten. Abweichungen je Fenster prüfen.
- „Planausgabe Italienisch A2 1:50“ bereitet die Ausgabe vor. Das schreibt noch keine Datei.

Die Sprachsteuerung erkennt begrenzte Befehlsformen. Ein Maß braucht Eigenschaft, Zahl und Einheit. Bei unklarer Erkennung den Text direkt korrigieren. Den Objektbezug auch bei plausiblen Zahlen kontrollieren.

## 4. Profil, Pläne und Fremdmodelle

**Bibliothek → Bürovorlagen** bietet Südtirol auf Deutsch und Italienisch. Zielmaße, Land, Sprache und Planstempel sind getrennt änderbar. Die Anzeigeeinheit betrifft Zielmaße. Die Geometrie bleibt in Metern. Eine Bürovorlage enthält wiederverwendbare Angaben und Projektziele. Ziele aus einer Datei werden erst auf ausdrückliche Auswahl vorgeschlagen. Vor der Übernahme die Gegenüberstellung prüfen. Eingetragene Quellen bleiben ungeprüfte Notizen. Die Zielvergleiche sind keine baurechtlichen Prüfungen.

**Planausgabe → Planbuch** öffnet die verknüpften Blätter. Bei **Sprachen und Druck** Bedienung, Begriffe, Datum und Zahlen wählen. Die Zweitsprache ergänzt Ansichtstitel. Freitexte, Raumnamen und manuelle Blatttitel bleiben unverändert. Ansichten lassen sich auf dem Blatt ziehen. Wenn eine Platzierung oder eine Ergänzung rot markiert ist, Quelle und Blattrand prüfen. **Planbuch als PDF** schreibt den angezeigten Entwurf. **Blätter übernehmen** übernimmt das Layout ins Projekt.

**Ausgabestand …** zeigt betroffene Blätter, Änderungen und Indizes. Nach Prüfung erzeugt **Freigeben und Ordner wählen …** einen neuen lokalen Ordner. Danach **Strg+S** für das Arbeitsprojekt verwenden. Über **Ausgabeprotokoll → Paket prüfen …** den zugehörigen Ordner auswählen. Die Projektdatei des laufenden Standes enthält den erwarteten Prüfwert. Das Paket enthält PDF, eingefrorene Projektkopie, Änderungen, Schriftlizenz und Manifest. Ein unverändertes Blatt erzeugt keine neue Revision.

**P → IFC-Abgleich** lädt eine IFC-Referenz zur Prüfung. In der 3D-Referenz drehen, zoomen und eine ID auswählen. Die Übungen liegen in Metern (`Beispiel/Raum-m.ifc`, lokal) und Millimetern mit Drehung (`Beispiel/Raum-mm-gedreht.ifc`, lokal) vor. Prüfe Einheit, Lage, Maß und Hinweise auf ausgelassene Körper. Ein passender Bildausschnitt allein sagt nichts über den Maßstab aus. IFC-Referenzen ersetzen die bearbeitbare Projektdatei nicht.

## 5. Wiederanlauf, Migration und Fehlerdiagnose

Bei regulärem Start führt die Anwendung lokale Sitzungsstände und den letzten Dateipfad im Unterordner `Lokal/Arbeitsstaende` neben der Programmdatei. Prüfe vor dem ersten Versuch, dass dieser Ordner beschreibbar ist und nur für den vereinbarten Personenkreis zugänglich bleibt. Die temporären Sitzungsstände ersetzen kein separat gesichertes Projekt.

| Situation | Vorgehen |
|---|---|
| Unterbrochene Sitzung | Die Anwendung erneut öffnen. Wenn angeboten, **Arbeitsstand wiederherstellen** wählen. Änderungen und offene Detailaufträge einzeln prüfen. Eine unterbrochene Berechnung gilt nicht als abgeschlossen. Mit **Strg+Umschalt+S** unter neuem Namen sichern. Fehlt der Eintrag, auf die letzte geprüfte Kopie zurückgreifen. |
| Früherer Stand | Aktuellen Stand sichern. Im aktuellen Arbeitsprojekt zuerst das frühere Paket über das Ausgabeprotokoll prüfen. Nur die Datei `Projekt.kionov.json` aus diesem Ordner in einen neuen Arbeitsordner kopieren, dort öffnen und mit dem damaligen PDF vergleichen. Das Archiv unverändert lassen. |
| Älteres Dateiformat | Die ursprüngliche Datei mit der damaligen Programmversion aufbewahren. Eine Kopie öffnen. Geschosse, IDs, Öffnungen, Platten, Details, Summen und Planbuch mit der Ausgangsversion vergleichen. Unter neuem Namen sichern und erneut öffnen. Bei Abweichung beide Dateien erhalten und den Ausgangsstand in seiner ursprünglichen Version weiterverwenden. Rückwärtskompatibilität bleibt ungeprüft. |
| Dateikonflikt oder Warnung zur Sicherung | Pfad, Speicherplatz und Schreibrecht kontrollieren. Bei externer Änderung unter neuem Namen sichern, beide Fassungen vergleichen. Keine Sicherungs- oder Sperrdatei bearbeiten. |
| Fehlendes Zeichen, Überlauf oder abweichender Ausdruck | Meldung und Blatt notieren. Schriftzeichen, Maßstab, Ansichtsposition und Format prüfen. In der Druckvorschau **Tatsächliche Größe / 100 %** ohne Seitenanpassung wählen. Den Balken auf A-01 am Papier messen. |
| Problem nachstellen | Auf einer frischen Kopie mit derselben Version die kleinste Schrittfolge wiederholen. Objekt-ID, Ebene, Eingabe, Soll und Ist sowie Wiederholbarkeit in [Befunde](Befunde.md) notieren. Bei Datenverlust, falscher Zuordnung oder stiller Abweichung den betreffenden Vorgang aussetzen. |

## Grenzen des Piloten

Die Bedienoberfläche ist teilweise deutsch. Die getrennten Wege **P** und **Planbuch** haben unterschiedliche Ausgabeinhalte. Ansichten, Mengen, Wege, Detailzeichnungen und Berechnungen verlangen fachliche Prüfung. Eine geänderte Leistung muss in der Technikliste geprüft werden, auch wenn ein Plansymbol gleich aussieht. Eine IFC-Wandübernahme unterstützt nur bestimmte einfache Körper. Die Prüfsummen erkennen Dateiänderungen, bestätigen aber weder Urheberschaft noch fachliche Richtigkeit. Fremdimporte, physischer Maßstab, Test auf einem zweiten Gerät, echte Erstnutzung und Fachfreigaben benötigen eigene Nachweise.
