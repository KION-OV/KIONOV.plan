# KIONOV CAD NG · lokaler Prüflauf

12. und 13. Dezember 2026 · Windows x64 · synthetische Projekte „Haus am Hof“, „Büropark“ und „Wohnhaus mit Anbau“

## 0.9.8 · Vom Scan bis zur Änderung am Fenster

Windows x64 (`KIONOV-plan-0.9.8.exe`, lokal) · SHA-256 `E67975282733CBC950185AFC125C1DBF8CD4B0B37F68C788F0FB51B391C3055A` · **629 bestandene Rust-Tests** im vollständigen Offline-Wiederholungslauf mit reduzierter Optimierung der App. Im ersten optimierten Lauf bestanden 628 von 629. Die einzige Korrektur betrifft die Testannahme zur Neumessung. Eine neue Bezeichnung und ein geänderter Nachweis reichen nach einem Wandversatz nicht aus. Erst mit aktuellem Messort zählt die Kontrolle. Das Windows-Programm ist der unveränderte optimierte Build. Paketprüfung (`Paket/Protokoll-0.9.8.md`, lokal) · [Arbeitsblatt](Liesmich.md) · [offene Abnahmen](Freigabematrix.md).

- [Aus der Punktwolke zur Zeichnung](Test/AUF-14/Pruefbericht.md) · 72.007 Punkte, zwei unregelmäßige Räume mit unterschiedlichen Höhen, zwölf Wände, zwei Fenster, eine Tür und vier Platten. Eine Verdeckung bleibt geschlossen. Bei Verbreiterung von #132 um 160 mm liegen 75 Messpunkte im neuen Ausschnitt. Die korrigierte Auswertung berücksichtigt die verschnittenen Wandenden.
- [Bauteilquellen](Test/AUF-12/Pruefbericht.md) und [Maßkontrolle](Test/AUF-16/Pruefbericht.md) · Die Versuche trennen belegte Messungen von Annahmen und bereits verwendeten Werten. Nach einem Versatz gilt die alte unabhängige Bestätigung auch bei gleicher Länge nicht mehr. Die früheren [Fehler der Bildrekonstruktion](Test/AUF-08/Pruefbericht.md) bleiben offen.
- [Änderungsfolgen](Test/KER-06/Pruefbericht.md) · Eine verschobene Öffnung ändert die Anschlusslage. Bei geänderter Breite ändern sich auch die Mengen. Von 40 zuvor berechneten Wänden wird bei der isolierten Fensteränderung eine neu berechnet. Das betrifft die hier geprüfte Wandberechnung.
- [GPU-Instanzen](Test/GPU-02/Pruefbericht.md) · 142.400 Türen und Fenster im Komplexmodell. Die wiederholten Teilkörper brauchen 93,4 Prozent weniger Geometriedaten, das gesamte Modell rund 22 Prozent weniger. Die Bildzeiten liegen in der Größenordnung des früheren Pfads.
- Windows-Aufnahmen (`Test/Fenster/0.9.8/1280/Bestandsvorschau.png`, lokal) · 441 Ansichten über sieben Größen und Skalierungen, ergänzt um simulierte Zeigerklicks im tatsächlichen Bediencode. Eine manuelle Sichtprüfung erfolgte stichprobenartig. Die Messdaten, Preise und Gebäudemodelle sind synthetisch. Die persönliche ChatGPT-Anmeldung und die unabhängigen Fachabnahmen sind offen.
- Beim ersten gleichzeitigen Test der Paketstarts und des 720er Fensters beendete Windows den Fensterlauf mit Code −1073740791 nach dem Schreiben aller Bilder. Der Grund ist ungeklärt. In den sieben nachfolgenden Einzelläufen beendete die Anwendung jede Größe regulär. Die Dateien der Wiederholungen wurden neu gezählt.

## 0.9.7 · Vom Kamerabild bis zur Wand

Windows x64 (`KIONOV-plan-0.9.7.exe`, lokal) · SHA-256 `4B4B7EEC3F255423C89B1C09B97AE878C8D8AC224602C0BDF380D48F8D8E4619` · **594 bestandene Rust-Tests** im optimierten Offline-Build. Paketprüfung (`Paket/Protokoll-0.9.7.md`, lokal) · [Arbeitsblatt](Liesmich.md) · [offene Abnahmen](Freigabematrix.md).

Die Desktop-Probe erzeugte 308 Ansichten mit sieben Größen und Skalierungen einschließlich 720, 1280 und 1440 logischer Pixel Breite. Die Dateien dienen der Sichtprüfung. Nutzereingaben und Zustandswechsel prüfen zusätzlich die automatisierten [Mausabläufe](src/ausgabetest.rs). Normalfall (`Test/Fenster/0.9.7/1280/Uebergaenge.png`, lokal) · fehlender Bezug (`Test/Fenster/0.9.7/720/Unterbrechung.png`, lokal) · Tiefenkarte (`Test/Fenster/0.9.7/720/Karte.png`, lokal).

- Die [Kamerakalibrierung](Test/AUF-05/Pruefbericht.md), [Bildfolgen](Test/AUF-06/Pruefbericht.md), [räumliche Orientierung](Test/AUF-07/Pruefbericht.md) und [gemeinsame Optimierung](Test/AUF-08/Pruefbericht.md) wurden mit vorab erzeugten Ansichten und bekannten Referenzwerten verglichen. Von 60 zurückgehaltenen Strecken lagen nach der Spurverfeinerung 34 im Foto- und 46 im Videoversuch innerhalb von 20 mm. Nach Ausgleich waren es 29 und 46. Für das Projektziel wären 57 nötig.
- [Tiefenkarten und Rundgang](Test/AUF-10/Pruefbericht.md) wurden auf der genannten EXE erneut gegen die unabhängigen Auswerter geprüft. Die 6 von 6 gelungenen Kontrollvergleiche der getrennten Rundgangsprobe gelten nur für die Verbindung der Bereiche. [Scanregistrierung](Test/AUF-09/Pruefbericht.md) und [geneigte Ebenen](Test/AUF-11/Pruefbericht.md) verwenden andere synthetische Eingänge.
- Die Messreihen für [100 Millionen Punkte](Test/GPU-06/Pruefbericht.md), [Einstieg mit 500.000 Objekten](Test/GPU-08/Pruefbericht.md), [Geschosswechsel](Test/KER-04/Pruefbericht.md), [Vermessung](Test/KER-08/Pruefbericht.md) und [Wandtypen mit sieben unabhängig gelesenen IFC-Dateien](Test/KER-05/Pruefbericht.md) sind in den jeweiligen Berichten mit ihren konkreten Zwischenständen festgehalten. Sie sind keine vollständige Wiederholungsmessung aller Funktionen auf der letzten EXE.
- Der lokale Auftrag zur Typänderung wurde einmal unvollständig beantwortet. Nach Verschärfung der Eingabeprüfung hat das lokale Sprachmodell die erneute Probe (`Test/KER-05/Lokaler-Auftrag-01.json`, lokal) bestanden. Der persönliche [ChatGPT-Test](Test/KI-07/Pruefung.md) erfordert weiterhin Anmeldung, Modellauswahl und Zustimmung.

## 0.9.6 · Aufnahmen am Bauteil und inkrementelles Speichern

Windows-Anwendung (`KIONOV-plan-0.9.6.exe`, lokal) · Prüfpaket mit Prüfsumme (`Paket/Protokoll-0.9.6.md`, lokal) · [Aufnahme starten](Mobil/Aufmass.html) · [Rundgang am Fenster](Test/KER-09/Aufnahmen.md)

Der optimierte Windows-Lauf bestand alle 489 Rust-Tests. Die Fassung ist über SHA-256 `20FA8726CA7F96A738C59BB77EC5E9A892CE443933EBE11DF42589E3754AA216` identifizierbar. Der Einstieg wurde im interaktiven Windows-Konto sowie aus dem entpackten Testordner wiederholt. In vier Fenstergrößen entstanden 52 Aufnahmen (`Test/Fenster/0.9.6/Fenster.json`, lokal). Die Mausprüfung umfasst Vorschau, Verwerfen, Belegübernahme, Zuordnung und Rücknahme.

- **Feldbuch und Aufnahmen.** Das Beispiel verbindet Fenster #124 im Erdgeschoss mit einem Kontrollmaß von 1.750 mm. Die Zeichnung bleibt unverändert. Die Prüfdaten umfassen zwei synthetische Fotos und eine gesondert abgelegte Punktdatei mit 4.860.000 Punkten. Rust-Versuch (`Test/KER-09/0.9.6-02/Ergebnis.json`, lokal) und unabhängiger Rückvergleich (`Test/KER-09/0.9.6-02-Gegenprobe.json`, lokal) prüfen Übergabe und Kopie.
- **Freigabeschutz.** Ein geänderter Bildinhalt sperrt den Bericht und die Ausgabe selbst bei identischer Länge und identischem Änderungsdatum. Abbruch und zwischenzeitlich geänderte Vorschau erzeugen keine Freigabe. Die [Planbuchprüfung](src/planbuch/revision.rs) kontrolliert den Ordner und den Revisionsindex. [Tests der Belegprüfung](src/aufnahme/dialog/freigabe.rs)
- **Speicherverhalten.** Im [Vergleich](Test/KER-09/Pruefbericht.md) mit 107.904 und 500.000 Objekten wurde jeweils ein Fenster verschoben. Bei offenem Projekt änderte sich genau eine Geometriezeile. Die Zeit für einen vollständigen Neuaufbau des größten Modells bleibt über dem Ziel.
- **Mobile Erfassung.** Der [Browserversuch](Test/AUF-02/Pruefbericht.md) und die Paketprobe (`Test/AUF-02/CAD-NG-0.9.6-20FA8726CA/Probe.json`, lokal) verwenden synthetische Bilder, Videos und Kontrollen. Echte Kameras, Sensoren und der Start auf Android und iPhone sind offen. Die Punktdatei bleibt in dieser Fassung ein Originalbeleg. Das Rechnen und Zeichnen aus Scanpunkten folgt gesondert.

## 0.9.5 · Arbeitsfläche, Referenzhaus und Feldbuch

Anwendung (`KIONOV-plan-0.9.5.exe`, lokal) · Paket mit SHA-256 (`Paket/Protokoll-0.9.5.md`, lokal) · [Fenster und Maus](Test/UX-02/Pruefbericht.md) · [Kontrollmessungen](Test/AUF-01/Feldbuch.md)

Der optimierte Windows-Lauf bestand alle 469 Rust-Tests. Zusätzlich geprüft wurden das direkt sichtbare Wohnhausfenster, beide Starts aus dem entpackten Paket und 40 gespeicherte Fensteransichten. Die unabhängige Kontrolle (`Test/Wohnhaus/0.9.5-02-Gegenprobe.json`, lokal) stimmt bei Geschossen, 116 Objekten, 38 Öffnungen, 14 vertikalen Netzstrecken und vier Messungen mit dem Referenzfall überein. Das Modell ist eine Übung. Kontoberechtigung, Fachprüfung und reale Aufnahmen bleiben offen.

Die [Browserprüfung](Test/AUF-02/Pruefbericht.md) gehört zum folgenden Entwicklungsstand. Die Version 0.9.5 enthält das manuell bedienbare Feldbuch.

## 0.9.4 · Windows-Prüfstand für GPU, Projektkern und persönlichen KI-Zugang

Anwendung (`KIONOV-plan-0.9.4.exe`, lokal) · Installationsfreies Paket (`Paket/Protokoll-0.9.4.md`, lokal) · [Bedienung](Liesmich.md) · [Grenzen](Freigabematrix.md)

Der optimierte Windows-Lauf dieser Fassung bestand alle 439 Rust-Tests. Die neuen Aufmaß- und Gebäudeprüfungen stehen ab 0.9.5 separat.

Das Anwendungsprogramm hat die SHA-256-Prüfsumme `B9845854BB0B05E09C3C96F67D49E84AE5C1D072FDAE9CC98E34EEF1C79678B2`. Der normale Start wurde am 12. Dezember im interaktiven Windows-Konto geprüft. Im entpackten Testordner öffnete und schloss sich die Anwendung zusätzlich im Standardmodus und ohne verfügbaren lokalen Modellpfad. Alle 462 Dateien bestanden den Integritätsvergleich. Die Anwendung ist unsigniert. Die Lizenzprüfung zur externen Verteilung und die Probe auf einem zweiten Rechner stehen aus.

- **3D im echten Fenster.** Die [Vergleichsfahrten](Test/GPU-01/Pruefbericht.md) wurden mit dem Argument `--gpu-probe` auf der integrierten Radeon 780M unter Vulkan ausgeführt. Die Übersicht des Büroparks erreichte 60,8 Renderaufrufe je Sekunde bei einem 95. Perzentil der Bildabstände von 16,95 ms. Die Bildpunkte im festen Vergleichsausschnitt wurden mit einer Farbkanaltoleranz verglichen (`Test/GPU-01/Bildvergleich.json`, lokal). Die vier GPU-Fahrten benötigten nach dem ersten Aufbau keinen erneuten Geometrieupload. Das sind jeweils drei Sekunden ab einer fertig geladenen Szene. Die Messung belegt weder eine Eingabelatenz noch eine zweistündige Dauerlast. Die Referenzauflösung 1920 × 1200 ist getrennt nachzuweisen. Das Fensterbild zeigt 1800 × 1125 Bildpunkte.
- **Projektdatei.** `--kern-probe` prüft vier [Projektgrößen einschließlich Rücknahme, Kollision und Wiederöffnung](Test/KER-03/Messwerte.md). Während eines parallelen Kompiliervorgangs scheiterte ein Wiederholungslauf an Speichermangel. Die Fehlermeldung (`Test/KER-03/Vorheriger-Lauf-Speichermangel.txt`, lokal) bleibt erhalten. Separat bestanden alle Fälle. Der XXL-Import benötigte 2,24 s und das Öffnen im Editor 1,27 s. Änderungen werden objektweise geschrieben, die Prüfung verarbeitet weiterhin das gesamte Projekt. Ein Zwischenspeicher für vorbereitete Ansichten fehlt.
- **KI.** Lokale Testläufe am großen Plan (`Test/KI-07/lokal.json`, lokal) und [persönlicher Abnahmeweg](Test/KI-07/Pruefung.md) sind getrennt. Es wurden weder vorhandene Anmeldedaten übernommen noch Projektaufnahmen übertragen. Ein erfolgreicher Auftrag mit einem realen Kontomodell ist offen.
- **Oberfläche der 0.9.4.** Die Argumente `--fensterprobe=1440`, `=1280`, `=1024` und `=720` führen über den Einstieg zu Konto, Grundriss, 3D und Suche. Kontodialog (`Test/Fenster/0.9.4/1440/Konto.png`, lokal) · Modell (`Test/Fenster/0.9.4/1280/Modell.png`, lokal) · Schmales Fenster (`Test/Fenster/0.9.4/720/Grundriss.png`, lokal). Bei 720 Pixeln überlagerten sich Teile der Werkzeugleiste und der Statusangaben. Diese zusätzliche Breite war nur im Prüfmodus erreichbar. UX-02 bearbeitet die Abweichungen.

## 0.9.3 · Bewegliche 3D-Ansicht und lokale KI am 12. Dezember 2026

CAD NG 0.9.3 (`KIONOV-plan-0.9.3.exe`, lokal) · Prüfbericht und Messwerte (`Test/Campus/Drehen/Pruefbericht.md`, lokal) · Windows-Prüfpaket (`Paket/Protokoll-0.9.3.md`, lokal)

- 407 Rust-Tests im optimierten Build mit den regulären lokalen Einstellungen und Formatprüfung bestanden. Die optionalen Importprüfungen aus 0.9.2 wurden für 0.9.3 nicht erneut aktiviert.
- Die Windows-Anwendung lud 107.904 Objekte. Beim Kameraschwenk übernahm das Fenster 170 neue Vorschauen in 5,01 Sekunden. Drehung (`Test/Campus/Drehen/Fenster-Orbit.png`, lokal) · Geöffnete Geschosse (`Test/Campus/Drehen/Fenster-Ohne-Dach.png`, lokal)
- Der Vergleich (`Test/Campus/Drehen/Pruefen.cjs`, lokal) umfasst 33 Bildprüfsummen mit der früheren Symbolzeichnung, 360 Bewegungsbilder und fünf lokale KI-Aufträge (`Test/Campus/Drehen/ki.json`, lokal). Die korrigierte Sichtbarkeit von Symbolen und Profilen unter dem Dach wird separat geprüft.
- SHA-256 der gestarteten Anwendung `A076903FB640E808EF7F2D774A6415A9865DB614945875CCB3932B311B1F33C6`. Alle 311 Manifestdateien im entpackten Testpaket stimmten überein. Je ein regulärer Teststart und ein Start mit deaktivierten lokalen Modellpfaden reagierten und ließen sich schließen. Die Prüfung auf einem zweiten PC bleibt offen.
- Die interaktive Roadmap wurde offline bei fünf Fensterbreiten mit Suche, Abhängigkeiten und Direktlink geprüft.

## 0.9.2 · Große Gebäude und parallele KI am 12. Dezember 2026

CAD NG 0.9.2 (`KIONOV-plan-0.9.2.exe`, lokal) · [Büropark und KI](Test/Campus/Pruefbericht.md) · [Messwerte](Test/Campus/Messwerte.md) · Windows-Prüfpaket (`Paket/Protokoll-0.9.2.md`, lokal)

- 390 Rust-Tests im optimierten Build bestanden. `cargo fmt --all -- --check` und `cargo test --release --locked --offline` mit aktiviertem Rückweg aus Blender und dem Baustellenbrowser. Optional aktivierte Tests sind nur für die jeweils ausdrücklich genannten Läufe belegt.
- Für die IFC-Inventur war `KIONOV_CAMPUS_IFC=1` im vorangegangenen Testlauf gesetzt. 10.176 Bauteile im CAD, 338.271 STEP-Einträge. Die Geometrieprüfung (`Test/Campus/IFC-Geometrie.txt`, lokal) erfasste 11.649 Körper. Von den vier Büroparkgrößen wurde die mittlere als IFC4 geprüft.
- Startfenster (`Test/Campus/Start.png`, lokal), Gesamtansicht (`Test/Campus/Uebersicht.png`, lokal), Fensterauswahl (`Test/Campus/Ausschnitt.png`, lokal) und Raumbuch (`Test/Campus/Raumbuch.png`, lokal) stammen aus dem Windows-Build. Der zusätzliche Eingabetest wählt das Beispiel über den Startdialog und die Tastatur aus.
- Die ältere Fassung 0.9.1 erhielt für die Vorher-Messung nur eine Kopie des Messprogramms. Bereits laufende Programme und ältere Projektstände blieben erhalten. Das Beispiel prüft wiederholte Büros mit Mittelgängen. Es deckt keine komplette Ausführungsplanung eines realen Gebäudes ab.

## 0.9.1 · Lokaler Stand vom 12. Dezember 2026

CAD NG öffnen (`KIONOV-plan-0.9.1.exe`, lokal) · [Roadmap](Roadmap.html) · [Abnahmen](Freigabematrix.md) · [Pilot DE und IT](Test/Pilot/Start.md)

**366 Rust-Tests bestanden.** `cargo fmt --all -- --check` und `cargo test --release --locked --offline` liefen erfolgreich. Beim Durchlauf waren `KIONOV_BLENDER_PROBE=import` und `KIONOV_BAU_BROWSER=1` gesetzt. Den lokalen Modelllauf habe ich mit `KIONOV_LOKALPROBE=1` separat geprüft. Tests mit optionalen Laufzeiten überspringen den betreffenden Teil ohne die passende Variable.

| Arbeitsgang | Ergebnis und Grenze |
| --- | --- |
| Lokale KI (`Test/KI-Prueffolge.txt`, lokal) | Beim ersten Versuch mit 0.9 lieferte das Modell eine unvollständige oder ungültige Reihenfolge. Die Anwendung behielt die vollständige Prüfliste. Seit 0.9.1 hat jede Änderung eine feste Kennung, eine Dringlichkeit und die Wahl zwischen zwei ersten Prüfschritten. Unzulässige Antworten werden vollständig verworfen. Ein bis 24 Kennungen und die Reihenfolge bei Gleichstand sind durch Stichproben im [Rust-Test](src/analyse/tests.rs) abgedeckt. |
| Fenster und Treppe | Nach der Änderung von F-21 von 2,00 auf 2,20 m stieg die Fläche von 3,00 auf 3,30 m². Der vorgeschlagene erste Schritt ist der Abgleich der Öffnungsliste, des Sturzes, der Sohle und der Laibung. Der zweite Live-Auftrag lieferte U-Form, 20 Steigungen, 270 mm Auftritt, 1000 mm Laufbreite, 2100 mm Freiraum und 1150 mm Podest. Das Projekt blieb bei beiden Vorschlägen unverändert. Die fachliche Freigabe steht jeweils der planenden Person zu. |
| [Blender 5.1.1](Test/Blender/README.md) | OBJ aus dem Rust-Export, Änderung im offline gestarteten Blender und Rücklesen durch den CAD-Editor (`Test/Blender/CAD-Rueckgabe.txt`, lokal). Punkt 6 stieg um 125 mm. Alle drei Kontrollpunkte und vier Dreiecksrichtungen blieben erhalten. Die Referenz wechselte von Version 1 auf 2. Die Probe gilt für dieses offene Dreiecksnetz, ohne Volumenangabe. |
| Roadmap | 44 von 59 Paketen erledigt. Alle Abhängigkeiten geprüft. Offline in Chromium und Edge über die HTML-Datei geöffnet. Fünf Fensterbreiten, Filter und Direktlinks geprüft. |
| Windows-Paket (`Paket/Protokoll-0.9.1.md`, lokal) | Das lokale Archiv (`Paket/CAD-NG-0.9.1-2578341317.zip`, lokal) wurde entpackt und mit 311 Prüfsummen verglichen. Regulärer Start und Start mit deaktivierten Modellpfaden ergaben jeweils ein reagierendes Fenster und einen regulären Programmabschluss mit Code 0. Der Start aus dem Projektordner wurde über die oben verlinkte EXE separat geprüft. Windows meldete für das laufende Anwendungsfenster 120 dpi, also 125 % Skalierung. Die Bedienprobe bei 150 % und der Test auf einem zweiten Rechner stehen noch aus. |
| BCF und IFC | Für BIMvision 3.0.4 waren auf diesem Rechner nur die Module maintenance und multifile erkennbar. Ein eigenständiger BCF-Rückweg ließ sich damit nicht belegen. Für die Vergleichsimporte mit Revit und Allplan lagen hier keine ausführbaren Programme vor. Die lokalen Struktur- und Geometrietests bleiben separat ausgewiesen. |
| Abgrenzung | Die folgenden Ergebnisse zu Architektur, Ausgabe und Leistung stammen aus den jeweils bezeichneten Builds. Der Status von 0.9.1 ist eine lokale Entwicklungsversion. Es gibt keine Freigabe zur Verteilung oder zum Einsatz als formeller Nachweis. |

## 0.9 · Stand der gemeinsamen Prüfung

**12. Dezember 2026** · Windows-Programm (`KIONOV-plan-0.9.exe`, lokal) · [Prüfumfang und offene Abnahmen](Freigabematrix.md) · [Übungen Deutsch und Italiano](Test/Pilot/Start.md)

Der im Projekt gestartete Release-Build hat die SHA-256-Prüfsumme `BB13DDB2963E6CE30D4A8375400342D9AFA7D955DE2934B6F7C2EAF2725259AD`. Das normale Programmfenster wurde auf dem Entwicklungsrechner geöffnet und reagierte. Der interne Windows-Prüfstand (`Paket/Protokoll-0.9.md`, lokal) wurde separat entpackt. Alle 311 im Manifest geführten Dateien stimmten mit dem Ausgangsstand überein. Das Programm startete auch bei bewusst deaktivierten Modellpfaden und schloss auf regulärem Weg. Für einen zweiten Rechner gibt es keinen Nachweis.

**363 Rust-Tests im gemeinsamen Release-Lauf bestanden.** Für Belegdateien waren die Testvariablen `KIONOV_IFC_BELEGE` und `KIONOV_BAU_BELEGE` gesetzt. Den Rückimport aus dem Browser prüfte ein gesonderter Durchlauf mit `KIONOV_BAU_BROWSER=1` bei entfernter Variable `KIONOV_BAU_BELEGE`. Tests mit optionaler Laufzeit können ohne die jeweilige Variable vorzeitig zurückkehren. Die Zahl der Tests allein belegt deshalb keine Nutzung einer KI, eines Mikrofons oder einer Fremdanwendung.

| Prüfung | Beobachtung und Nachweis |
| --- | --- |
| Fachdetails und KI (`Test/Architektur-8-Anschluesse.png`, lokal) | Die zwölf Fenster im Serienbeispiel zeigen drei Anschlüsse pro Fenster. Für F-21 gab das lokale Modell im separaten Lauf `--anschluss-ki` 15 mm Fuge, 60 mm Überstand und 6° Neigung zurück. Die automatisierte Korrektur auf 65 mm blieb im Änderungsprotokoll (`Test/Architektur-KI.txt`, lokal) als Handkorrektur erhalten. Das Speichern, Öffnen und Rückgängigmachen gelang. |
| Dach (`Test/Architektur-5-Dach.png`, lokal) und Treppe (`Test/Architektur-7-Treppe.png`, lokal) | Der erste Bildschirmtest zeigte ein zu breites Eigenschaftenfeld. Nach der Korrektur sind die Randbedingungen für 1024 × 620 und 1440 × 900 im [Dialogtest](src/baukoerper/tests.rs) hinterlegt. Zwei Löcher ändern die Nettoplatte auf 21,27 m². Eine zweite Platte bleibt 24 m² groß. L- und U-Treppe wurden bei 2,67 und 3,31 m lichter Höhe geprüft. |
| Technik (`Test/Architektur-9-Netz.png`, lokal) | Ein offenes Ende bleibt markiert. 624 W Anschlusswert und 324 W mit den eingegebenen Faktoren bleiben getrennt. Das Raumbeispiel hat zwei Auslässe mit 35 und 40 m³/h, davon 19 m³/h Überströmung in den Nachbarraum. Die Bilanz führt die beiden Seiten mit entgegengesetztem Vorzeichen. |
| Netzplan (`Test/Netzentwurf-03/Netz-00.svg`, lokal), Schema (`Test/Netzentwurf-03/Schema.svg`, lokal) und IFC (`Test/Netzentwurf-03/Plan-A-101-A-DE.ifc`, lokal) | CSV-Längen und Modelllängen wurden auf vier Nachkommastellen verglichen. Jede GlobalId im Leistungsverzeichnis (`Test/Netzentwurf-03/Leistungsverzeichnis.csv`, lokal) ist im Modell vorhanden. Der zweite lokale Geometrieprüfer las 76 von 76 Körpern, 3.236 Dreiecke und 23 Öffnungsbeziehungen. Bei 39 Sollwerten meldete er keine Auffälligkeit. |
| Trassen (`Test/Architektur-14-Trassen.png`, lokal) | Der geometrische Suchlauf zeigt bei drei Kollisionen und zwei Nähefällen Wege von 14,71 und 15,71 m. Die direkt gesetzte Linie ist 10,40 m lang. Automatisch sind bis zu drei Bögen in einer rechteckigen Zone möglich. Übernommene Geometrie ist maßgebend. |
| Kosten (`Test/Architektur-11-Kosten.png`, lokal) | Bei der ersten Handrechnung fehlten die beiden Wangen und der Sturz je Fenster. Die Gegenrechnung enthält jetzt die Rücksprünge. Geometrisch ergeben sich 11,9884365 m³. Eine Projektregel bis 1,20 m² erhöht die Abrechnung um 0,210 m³. |
| Standort (`Test/Architektur-12-Gelaende.png`, lokal) und Freiform (`Test/Architektur-13-Freiform.png`, lokal) | Vergleich von drei Baukörpern auf derselben Fläche und lokales OBJ-Rücklesen einschließlich geänderter Geometrie. Ein offenes Netz bekommt keine Volumenangabe. |
| Planbuch (`Test/Architektur-10-Planbuch.png`, lokal) | Pro Sprachfassung 3 × A2 und 1 × A3 mit eingebetteten Inter-Schriften und Unicode-Zuordnung. Mit pdfinfo, pdffonts und pdftotext unabhängig gelesen. Blatt D-01 (`Test/Druckprobe.png`, lokal) mit pdftoppm gerendert. Blattnamen des Büros bleiben unverändert. |
| Sprache (`Test/Architektur-20-Sprache.png`, lokal) | Je zehn DE- und IT-Transkripte, ungültige Fälle, geänderte Auswahl und Übergabe an Plan, Detailserie und Ausgabe getestet. Eine gesonderte vorhandene Teststimme ließ sich mit der Offline-Laufzeit verarbeiten. Sie enthält Städtenamen und ist keine Befehlsprobe. Kein Mikrofonsignal aufgezeichnet. |
| [Analyse](src/analyse/Pruefmodell.md) | Zonenmodell (`Test/Architektur-16-Zonen.png`, lokal), Wärme (`Test/Architektur-17-Waerme.png`, lokal), Sonnenstand (`Test/Architektur-18-Sonne.png`, lokal) und Luft und Wasser (`Test/Architektur-19-Stroemung.png`, lokal) verwenden synthetische Eingaben. Nach Breitenänderung von F-21 um 200 mm wurde die bisherige Rechnung gesperrt (`Test/Architektur-21-Folgen.png`, lokal). |
| [Leistungsmessung](Test/Leistung/Messung.md) | Separater Vorab-Build mit dokumentiertem Hash und eigenem KI-Hintergrundprozess. Bei 10.000 Objekten lagen Fang, Bildaufbau auf der CPU und Änderung mit Undo im 95. Perzentil jeweils unter 13 ms. Die Messung schließt die Bildschirmausgabe aus. Im 50.000er-Fall wurden die Objekte über fünf Geschosse verteilt. |
| Baustelle (`Test/Baustelle/Ausgabe-02/Start.html`, lokal) | Chromium (`Test/Baustelle/Browser/Pruefung.json`, lokal) und Edge (`Test/Baustelle/Browser-Edge/Pruefung.json`, lokal) liefen offline mit fünf Breiten von 390 bis 1440 Pixeln. Drei JSON-Rückmeldungen aus Chromium wurden im nativen Test eingelesen. Ein Mangel an der alten Tür bleibt mit dem früheren Planindex verknüpft (`Test/Architektur-23-Baustelle.png`, lokal). Das Offline-Formular kann eine neuere Ausgabe erst durch Einlesen ihres Index erkennen. |

## 0.9 · Architektur

Mit `KIONOV-plan-0.9.exe --architektur` startet ein eigener lokaler Prüflauf. Das Beispiel wird als JSON gespeichert, erneut eingelesen und vollständig verglichen. Anschließend erzeugt die Anwendung die Ausgabe und ruft die Fachdialoge auf. Die Bilder dokumentieren die Zustände des laufenden Windows-Programms. Für die Bedienung werden zusätzlich Eingabeereignisse im UI-Test verwendet. Eine unabhängige Bedienprobe mit Menschen steht aus.

| Arbeitsgang | Prüffall und Ergebnis |
| --- | --- |
| Bauteiltyp (`Test/Architektur-3-Typen.png`, lokal) | Der Test `twelve_windows_two_independent_exceptions_and_quantities_survive_reload` prüft zwölf Instanzen über zwei Geschosse mit zwei Ausnahmen. Der abgebildete separate Dialog des Beispielhauses zeigt 14 ausgewählte Fenster. |
| Raumbuch (`Test/Architektur-1-Raumbuch.png`, lokal) | Neun Räume, 152,77 m² nach Abzug der Treppenöffnung. Raum teilen und vereinigen fordert eine Zuordnung. Name, Belag, Ziel und Höhenbezug bleiben erhalten. Die exakte JSON-Zahlenkonvertierung behebt zwei reproduzierte Rundungsfehler der letzten Dezimalstelle. Tabelle (`Test/Architektur/Plan-A-101-A-DE-Rooms.csv`, lokal) · IFC (`Test/Architektur/Plan-A-101-A-DE.ifc`, lokal) · PDF (`Test/Architektur/Plan-A-101-A-DE.pdf`, lokal) |
| Maßbindungen (`Test/Architektur-2-Massbindung.png`, lokal) | Die Flurachse wandert um 100 mm. W-08, W-11, W-12, T-16 und T-17 folgen. Überbestimmung bleibt ohne Teiländerung. Bei 1024 × 620 und 1440 × 900 wurden Übernehmen, Verwerfen und Undo geprüft. |
| Umbau (`Test/Architektur-4-Umbau.png`, lokal) | Eigenständige Probe an einem Atelier. Wand 2 hat 3 × 3 × 0,12 = 1,080 m³. Tür 3 wechselt von X = 1 m auf 5 m. Neu geschnitten werden 1 × 2,10 × 0,24 = 0,504 m³, ebenso viel wird geschlossen. Der Rückbau umfasst 1,584 m³. Im Überlappungsfall mit nur 25 cm Versatz sind es je 0,126 m³. Mengen (`Test/Umbau/Phasen.csv`, lokal) · Modell (`Test/Architektur-Umbau.json`, lokal) |
| IFC-Abgleich (`Test/Architektur-6-Referenzen.png`, lokal) | 80 mm Verschiebung der Nordwand bei 5 mm Restfehler am Kontrollpunkt. Der Vergleich prüft auch gleichwertige Körper mit unterschiedlicher Dreieckszerlegung. Ein Fehlalarm an der Laibung war reproduzierbar und ist im Test behoben. |

## 0.8.1 · Lokaler Arbeitsstand und Unterbrechung

**236 Rust-Tests bestanden.** Ausführbare Datei (`Archiv/0.8.1/KIONOV-plan-0.8.1.exe`, lokal) mit SHA-256 `C2339A1C124DECD6F71746768DB8D5FD191EE6F4E48D7AD0D6CDF819BAAD7B20`. Beim normalen Start wurde das Fenster auf diesem Rechner sichtbar und reagierte.

- Ein eigener Kindprozess brach den Schreibvorgang unmittelbar vor dem Austausch der Datei ab. Original und Wiederherstellung blieben lesbar. Ein weiterer Prozess endete nach der ersten Paketdatei. Erst ein vollständig geprüftes Paket erhielt seinen endgültigen Ordnernamen. Zusätzliche Tests simulierten ein volles Laufwerk, Schreibschutz, eine zwischenzeitlich geänderte Datei und eine getrennte Modellverbindung.
- Die lokalen Testmodi `--alltag-stopp` und `--alltag` liefen nacheinander mit echtem Modellstart im ersten Prozess. F-20 war unterbrochen, F-21 behielt seine manuelle Korrektur von 65 mm und F-24 blieb pausiert. Protokoll (`Test/Alltag.txt`, lokal) · Aufträge (`Test/Alltag-1-Auftraege.png`, lokal) · Projektwechsel (`Test/Alltag-4-Wechsel.png`, lokal)
- Einstieg (`Test/Alltag-0-Einstieg.png`, lokal) und Suche (`Test/Alltag-2-Suche.png`, lokal) wurden im Programm geprüft. Die Fälle 900 mm, 90 cm und 0,9 m führen zum selben Maß. Für Trimmen und Verbinden (`Test/Alltag-3-Anschluss.png`, lokal) wurden zwölf gerade und schräge Fälle sowie die strukturierte Übergabe geprüft. Im Bild wurde der strukturierte Auftrag direkt vorgegeben.

## 0.8 · Erste Runde im Entwurf

Die Windows-Anwendung (`KIONOV-plan-0.8.exe`, lokal) wurde in der Release-Konfiguration offline gebaut. Beim normalen Start über die EXE öffnete sich das sichtbare Fenster „KIONOV · CAD NG · 0.8“ und reagierte auf Windows. Die vorherige Version 0.7 (`Archiv/0.7/KIONOV-plan-0.7.exe`, lokal) bleibt mit Kopien ihrer Testprojekte erhalten. Die erste Runde umfasst KER-01, CAD-02 und IFC-02. Für die vollständige Stufe fehlen vier Pakete einschließlich der Wiederherstellung nach Abbruch eines Schreibvorgangs.

SHA-256 der unsignierten Windows-Anwendung  
`E8B5E47FF7AACEAB68C26E557577A5F0CBA98BBB0188ED51C4174D6E6D3D639D`

**201 Rust-Tests bestanden.** Im Ordner Plan-Rust führt `Bauen.ps1` die Tests und den Build offline aus. Bei geöffneter Version 0.8 kann Windows das Ersetzen der laufenden EXE verhindern. Die beiden ersten Fehlversuche betrafen Mausereignisse. Die Zeichenfläche hat nun eine feste Kennung, und die Dialogprobe wartet, bis das zentrierte Fenster seine Position erreicht hat.

### CAD-02 · Auswahl und KI-Vorschau

Die Zeigerprobe bei 1024 × 620 und 1440 × 900 prüft beide Rahmenrichtungen, Umschalt-Klick, Kopieren durch Ziehen und Zweipunkteingabe, Abbrechen, Übernehmen und Rücknahme. Die Fachtests prüfen zusätzlich die Abhängigkeiten der Fenster, die reservierten Nummern des Obergeschosses und den Erhalt der Detailwerte. Eine Einzelöffnung quer zur Bezugswand oder eine unzulässige Überlappung lässt das Original unverändert.

Die Windows-Anwendung hat mit `--entwurf-ki` das vorhandene lokale Modell gestartet. Der Auftrag (`Test/Entwurf-KI.txt`, lokal) betraf die Wände 1, 2 und 4 mit den Fenstern 20 und 24. Der tatsächliche Vorschlag lautete Kopieren mit X = 0 m und Y = −9 m. Der Test hat die Freigabe simuliert, die Projektdatei auf die Festplatte geschrieben und erneut eingelesen. Anschließend hat eine Rücknahme den ursprünglichen Stand wiederhergestellt. Die getrennte Prüfung der Handkorrektur verwendet −9,5 m. Antworten bei geänderter Auswahl oder einer laufenden Handkorrektur werden verworfen. Die manuelle Variante ist auch ohne Sprachmodell nutzbar.

Startansicht (`Test/Entwurf-0-Auswahl.png`, lokal) · KI-Vorschau (`Test/Entwurf-1-Vorschau.png`, lokal) · Nach der Übernahme (`Test/Entwurf-2-Kopie.png`, lokal) · Projekt (`Test/Entwurf-Stand.json`, lokal) · IFC (`Test/Entwurf-Stand.ifc`, lokal) · Protokoll (`Test/Entwurf.txt`, lokal)

**Unabhängige Nachkontrolle.** `node Test/Entwurf.cjs` vergleicht die beiden gespeicherten Dateien mit dem archivierten Ausgangsstand. F-76 liegt in Wand 74, F-77 in Wand 75. Die STEP-Beziehungen führen jeweils über die Öffnung zur richtigen Wand. Alle 406 bisherigen IFC-Kennungen einschließlich der Beziehungen bleiben mit ihrer Klasse erhalten. 25 kommen hinzu. Die JSON-Datei führt 84 eindeutige Objektschlüssel. Der separate Geometrieprüfer hat 78 von 78 Körpern mit 3.420 Dreiecken gelesen und bei 42 Sollwerten keine Abweichung gemeldet. Die Kopie ist ein Test des Versatzes außerhalb der bisherigen Deckenplatte. Sie bildet keinen fertigen Anbau.

### KER-01 · Dateiversion, Ersatz und Rücknahme

Die Tests lesen [Europa](Archiv/0.7/Test/Europa.json), [Werkstatt](Archiv/0.7/Test/Werkstatt.json) und [Werkstatt mit freigegebenen Details](Archiv/0.7/Test/Werkstatt-Ergebnis.json) ein. Die erneute Serialisierung in Format 1 ist nach dem Einlesen identisch. Fehlerhafte Versionsangaben, doppelte oder fehlende Schlüssel und ungültige Zuordnungen werden abgewiesen. Das Kennungsverzeichnis (`Test/Entwurf-4-Kennungen.png`, lokal) zeigt die GlobalIds des übernommenen Modellstands.

Beim Entfernen des 1. OG (`Test/Entwurf-3-Geschoss.png`, lokal) sinkt im Beispiel die Oberkante des Dachs von +6,280 auf +3,200 m. Der Test löscht die oberste Ebene, speichert, lädt neu und legt Geschoss, Plattenaufbau und Treppe erneut an. Auch bei wiederverwendeter lokaler Nummer unterscheiden sich die neuen Kennungen von den vorherigen. Rücknahme, Wiederholung, Geschosswechsel und erneutes Laden erhalten die jeweils gültigen Kennungen. Das EG bleibt bestehen. Weitere Ebenen lassen sich nur oben anfügen.

### IFC-02 · Unabhängige Prüfräume

Die [14 synthetischen Testdateien](Test/IFC-02/Liesmich.md) enthalten metrische Varianten, verschachtelte Achsen, defekte Verweise, falsche Kennungen und unvollständige Geometrie. Der gedrehte Prüfraum (`Test/Entwurf-5-Achsen.png`, lokal) liefert sieben Körper mit 106 Dreiecken. Im Teilmodell (`Test/Entwurf-6-Teilmodell.png`, lokal) bleibt eine Wand mit zwölf Dreiecken sichtbar. Für #32 erscheint der Hinweis auf die fehlende Geometrie. Beim Faktor 1.000 (`Test/Entwurf-7-Massstab.png`, lokal) bleibt die Größe der Quelldatei sichtbar und die Wandübernahme gesperrt. Der umgekehrte Faktor ist ebenfalls automatisiert geprüft. Eine fachlich falsche, aber plausibel wirkende Einheit kann eine zusätzliche Kontrollmessung erfordern.

**Roadmap und Grenzen.** 11 der 59 Pakete sind lokal abgeschlossen. Chromium und Edge haben die [Offline-Ansicht](Roadmap.html) bei fünf Breiten von 390 bis 1440 Pixeln geprüft, einschließlich Filtern, Paketabhängigkeiten und Direktlinks. Die Kopierfunktion verwendet im Test eine simulierte Zwischenablage. Der erste offene Eintrag ist KER-02. Mikrofon, Windows-Dateiauswahl, Bedienung durch unabhängige Planer, fremde CAD-Systeme und echte Büroprojekte wurden in dieser Runde nicht geprüft. Die Abnahme gilt für die beschriebenen synthetischen Fälle.

## Archivierter Stand 0.7

Die unsignierte KIONOV-plan-0.7.exe (`KIONOV-plan-0.7.exe`, lokal) wurde mit Cargo in der Release-Konfiguration offline gebaut. Beim normalen Start reagierte das Windows-Fenster „KIONOV · CAD NG · 0.7“. Der Einstieg zeigt F-21 im EG. Vorherigen Stand unter `Archiv/0.6` gesichert.

SHA-256 der Windows-Anwendung  
`FB80A9F10292C0C5A0661DBCC5E4279E5A92AC461F86482104A321DB4369567C`

**170 Rust-Tests bestanden.** Die Navigation per Zeiger lief mit 1024, 1152, 1280, 1366, 1440 und 1700 Pixeln logischer Breite. Die Probe wechselt zwischen Technik, Ausgabe und Grundriss, öffnet die Fenstergruppe, bricht ab und übernimmt anschließend zwei manuell vorbereitete Fensterdetails. Weitere Fälle prüfen unter anderem schrägen Versatz mit unterschiedlichen Wandstärken, Dialogkonflikte, Vorlagen, Geschosswechsel, Technikpunkte und die Sperre einer veralteten Gruppe.

**Lauf mit `--werkstatt-ki`.** Der lokale Agent hat F-21 im EG und F-57 im OG nacheinander bearbeitet. Beide Vorschläge erhöhten den Überstand von 45 auf 60 mm und die Neigung von 5 auf 6 Grad. Die simulierte Handkorrektur veränderte nur F-21 auf 65 mm. Der Test hat beide übernommen und die JSON-Datei erneut eingelesen. In beiden Historieneinträgen stehen 60 mm als ursprünglicher Vorschlag. Nur der erste enthält 65 mm als Ergebnis und die Markierung für die Korrektur. Die gemeinsame Rücknahme stellte das ursprüngliche Projekt wieder her.

Auftrag (`Test/Werkstatt-6-Auftrag.png`, lokal) · Prüfung (`Test/Werkstatt-7-Pruefung.png`, lokal) · Detail (`Test/Werkstatt-8-Detail.png`, lokal) · Ergebnisdatei (`Test/Werkstatt-Ergebnis.json`, lokal) · Protokoll (`Test/Werkstatt.txt`, lokal)

**Modellkontrolle.** In der 3D-Referenz (`Test/Werkstatt-5-IFC.png`, lokal) ließen sich 73 Körper mit 3.200 Dreiecken aufbauen. Kein Körper wurde übersprungen. Der normale Filter blendet neun Räume aus. Ein synthetischer Test rekonstruiert eine gedrehte rechteckige Vollwand. Die Technikliste (`Test/Werkstatt-Technik.csv`, lokal) hat zwölf zugeordnete Punkte über zwei Geschosse. Im EG sind 13,55 m Elektrotrasse, 96 W und 70 m³/h projektiert. Die erste Strecke jeder Gruppe beginnt bei 0,000 m.

**Grenzen.** Der Test verwendet allein das synthetische Haus und lokale Testkörper. Keine Bestätigung der Fremdkompatibilität, baurechtlichen Konformität, Anlagenauslegung oder Druckmaßhaltigkeit. Die Windows-Dateidialoge und das Mikrofon wurden in diesem Durchgang nicht interaktiv geprüft. KI-Vorschläge sind prüfpflichtige Entwurfsentscheidungen. Die Rechenzeit auf diesem Rechner erlaubt das parallele Weiterzeichnen, ist für eine einzelne Maßänderung deutlich länger als die Direkteingabe.

**Roadmap.** [Interaktive Ansicht](Roadmap.html) aus [der Arbeitsdatei](Roadmap.md). Der Generator prüft Kennungen, Feldanzahl, Statusangaben, Abhängigkeiten und Zyklen. Der [lokale Browsertest](Roadmap/Test.cjs) umfasst Navigation, Filter, Abhängigkeiten und Direktlinks bei fünf Fensterbreiten von 390 bis 1440 Pixeln. Für den Test der Auftragskopie wurde die Zwischenablage im Testbrowser ersetzt. Die echte Windows-Zwischenablage blieb unberührt.

## Archivierter Stand 0.6

Die lokal gebaute, unsignierte KIONOV-plan-0.6.exe (`KIONOV-plan-0.6.exe`, lokal) öffnet das Planblatt des Beispielhauses. Der normale Start wurde mit dem Fenstertitel „KIONOV · CAD NG · 0.6“ und reagierendem Fenster geprüft. Der vorherige Projektstand liegt unter `Archiv/0.5`.

SHA-256 der Windows-Anwendung  
`E88489A85718EC06B64D59670F65C69A79D76D789ED42BD088C86CDE327DBBB3`

## Planstand, Austausch und Prüfung in 0.6

**148 Rust-Tests bestanden.** Die Bedienproben senden Zeigerereignisse an die echte Oberfläche. Sie umfassen den Sprachwechsel mit Verwerfen, Übernahme und Rücknahme, das Öffnen und Abbrechen des Paketdialogs, den Sprung zum betreffenden Bauteil und die Türkorrektur bei 1024 × 620. T-15 verändert sich von 900 auf 950 mm. Die Zahl der Hinweise sinkt von sechs auf fünf. Strg+Z stellt die ursprüngliche Geometrie wieder her.

- Planblatt (`Test/Europa-0-Blatt.png`, lokal) · Räume (`Test/Europa-1-Raeume.png`, lokal) · Mengen (`Test/Europa-2-Mengen.png`, lokal) · Öffnungen (`Test/Europa-3-Oeffnungen.png`, lokal) · Prüfliste (`Test/Europa-4-Pruefliste.png`, lokal) · Fensterkorrektur (`Test/Europa-9-Korrektur.png`, lokal)
- IFC-Vergleich (`Test/Europa-5-IFC.png`, lokal) · Vorschlag der lokalen KI (`Test/Europa-6-Vorschlag.png`, lokal) · Obergeschoss (`Test/Europa-7-OG.png`, lokal) · Paketdialog (`Test/Europa-8-Paket.png`, lokal)
- Laufprotokoll (`Test/Europa.txt`, lokal) · Projekt B1 (`Test/Europa.json`, lokal) · Manifest (`Test/Europa-01/Manifest.json`, lokal) · Prüfprotokoll (`Test/Europa-01/Plan-A-101-B1-IT-Pruefung.txt`, lokal)

Die EXE lief mit `--europa-ki` im Testmodus. Der lokale Agent hat aus dem deutschen Auftrag IT, A2, 1:50 und Index B ermittelt. Erst nach der simulierten Handkorrektur auf B1 hat die Anwendung die Metadaten übernommen. Nach dem Speichern und Wiedereinlesen waren Dokument und Projektbuch identisch. Der zweite Paketlauf hat einen neuen Ordner angelegt. Alle sechs im Manifest aufgeführten Nutzdateien hatten die richtige Größe. Die siebte Datei ist das Manifest selbst. Der CSV-Import mit Semikolon ergab jeweils acht Spalten und 9 Räume, 26 Bauteile sowie 23 Öffnungen.

**PDF.** Poppler erkennt für Deutsch, Englisch und Französisch zwei A3-Seiten, für Italienisch zwei A2-Seiten. Gerenderte Stichproben waren EG auf Deutsch (`Test/Papier.png`, lokal) und 1. OG auf Italienisch (`Test/Papier-IT.png`, lokal). Der lokale Renderer meldete eine fehlende Anzeigeschrift „Symbol“. Im PDF werden Helvetica und Helvetica-Bold verwendet. Beide Darstellungen waren lesbar. Ein Ausdruck auf Papier steht aus.

**IFC.** Der eigene Schreiber und der STEP-Leser aus IFC-lite ergaben 2.676 Einträge. Alle 102 Produktkennungen und Klassen stimmen in den Sprachfassungen überein. Das separate Geometrieprüfprogramm (`Test/IFC-Geometrie/src/main.rs`, lokal) hat beide IFC-Dateien als Dreiecksnetze eingelesen. In jeder Datei ließen sich 73 von 73 Körpern mit insgesamt 3.200 Dreiecken aufbauen. 23 Öffnungsbezüge und 39 Sollwerte für Mengen wurden ohne Auffälligkeit geprüft. Die Deckenöffnung zieht 3,4944 m² ab. Die Prüfung deckt dieses Beispiel, IFC4 in Metern und waagerechte Platten ab. Sie setzt geschlossene, richtig orientierte Netze voraus.

Prüfergebnis DE (`Test/Europa-DE.ifc.protokoll.txt`, lokal) · Prüfergebnis IT (`Test/Plan-A-101-B1-IT.ifc.protokoll.txt`, lokal)

Für den Nachlauf im Ordner Plan-Rust lässt sich `& '.\target\ifc-qa\debug\ifc-geometrie.exe' '.\Test\Europa-DE.ifc'` verwenden. Das Hilfsprogramm wird separat aus `Test/IFC-Geometrie` gebaut.

**Offen** bleiben Tests mit Fremdmodellen und in Revit, Allplan oder einem anderen Büroprogramm, die vollständige IFC-Konformität, die geometrische Übernahme von Referenzen, landesspezifische Regelprüfungen, der physische Druck, das Mikrofon und die interaktive Bedienung der Windows-Dateiauswahl. Der Testmodus schreibt die Dateien über dieselben Exportfunktionen direkt in den lokalen Testordner.

## Frühere Prüfläufe bis 0.5

## Treppe und Deckenöffnung

**117 Rust-Tests bestanden.** Zwei zusätzliche Bedienfolgen schicken Mausereignisse durch die Oberfläche. In der ersten wird die Deckenkante gezogen, die Änderung übernommen und mit Strg+Z zurückgenommen. In der zweiten wird ein neuer Lauf mit zwei Punkten gezeichnet und verworfen. Weitere Tests decken unter anderem den dreidimensionalen Durchblick, schräge Schnittlinien, ungültige Konturen, eine schräge Wand im Lauf, Kollisionen benachbarter Treppen, die Fläche des oberen Raums, Versionskonflikte und die Rücknahme einer Löschung ab.

Der Test mit `--treppe-ki` startet die lokale Windows-App und verwendet das lokale Sprachmodell. Die Teststeuerung löst die Eingaben, die Korrektur und die Freigabe am synthetischen Beispiel aus. Im normalen Fenster entscheidet der Anwender selbst. Im letzten Lauf vergingen zwischen der ersten Aufnahme und dem ersten Entwurf rund 42 Sekunden einschließlich Modellstart.

| Modellstand | Steigungen | Laufbreite | Öffnung | Beton im 1. OG | Frei unter der Rohdecke |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ausgangspunkt (`Test/Treppe-0-Lauf.png`, lokal) | 18 | 1,04 m | 3,494 m² | 18,591 m³ | 2,260 m |
| KI-Vorschlag (`Test/Treppe-3-Variante.png`, lokal) | 19 | 1,04 m | 3,300 m² | 18,634 m³ | 2,124 m |
| Nach Korrektur (`Test/Treppe-4-Korrektur.png`, lokal) | 19 | 1,08 m | 3,418 m² | 18,608 m³ | 2,124 m |

Der Agent hat den Textauftrag in 19 Steigungen und ein Ziel von 2100 mm übersetzt. Die App hat daraus fünf überdeckte Auftritte ermittelt. Die KI fragte nach dem Übergang zwischen oberster Trittstufe und Bodenbelag. Die Korrektur der Breite und die zusätzliche Linie im EG (`Test/Treppe-1-Grundriss.png`, lokal) blieben nach dem erneuten Einlesen erhalten. Die Freigabe ist mit ursprünglichem Stand, KI-Vorschlag und endgültigem Stand in der JSON-Datei dokumentiert.

Der exportierte Gebäudeschnitt (`Test/Treppe-Schnitt.svg`, lokal) weist 2,124 m und 19 Steigungen aus. Der betroffene Raum hat im EG 34,58 m² und im OG nach Abzug der Treppenöffnung 31,17 m². Die Berechnung verwendet die ungerundeten Flächen. Beide SVG-Grundrisse und das Schnittblatt konnten als XML gelesen werden. Die DXF-Dateien enthalten getrennte Ebenen für die Stufen, die Laufrichtung und die Deckenöffnung. Ein externer CAD-Import bleibt offen.

Prüfprotokoll (`Test/Treppe.txt`, lokal) · Testmodell mit Verlauf (`Test/Treppe-Ergebnis.json`, lokal) · 3D-Modell (`Test/Treppe-5-Modell.png`, lokal) · Ansicht im Schnitt (`Test/Treppe-6-Schnitt.png`, lokal)

Die sichtbare Version wurde zusätzlich ohne Testparameter gestartet. Windows meldete ein reagierendes Hauptfenster. Mikrofon und Dateidialoge wurden in diesem Durchlauf nicht manuell bedient. Die dargestellten Werte sind Testgeometrie. Tragwerk, zulässige Treppenmaße, Absturzschutz, Bewegungsraum sowie An- und Austrittsflächen sind fachlich offen.

## Vorversion 0.4 mit Haus, Schnitt und Deckenrand

Der native Test startet die ausführbare Datei mit `--haus-ki`. Er verwendet die normale Modelllogik und den lokalen Modellprozess. Die Teststeuerung wechselt selbst zwischen Ansichten und ruft die Eingabe- und Übernahmefunktionen auf. Die Aufnahmen zeigen das tatsächliche Anwendungsfenster. Eine Person hat die komplette Bedienfolge mit Maus und Tastatur noch nicht durchgespielt.

| Arbeitsschritt | Geprüftes Ergebnis |
| --- | --- |
| Ausgangspunkt (`Test/Haus-0-Modell.png`, lokal) | Zwei Grundrisse, zwei Bodenaufbauten und eine abschließende Dachplatte im gespeicherten Haus (`Test/Haus.json`, lokal). Die L-Kontur hat sechs Ecken und 88 m² Fläche. |
| Höhenänderung (`Test/Haus-1-Hoehen.png`, lokal) | Die Vorschau zeigt zwölf betroffene Wände. Erst mit der Übernahme wechselt die lichte Höhe im EG von 3,00 auf 3,15 m. Fertigfußboden im 1. OG bei +3,480 m, Dach bei +6,430 m. Schnittblatt vor der Detailkorrektur (`Test/Haus-Schnitt.svg`, lokal) |
| Weiterzeichnen (`Test/Haus-3-Grundriss.png`, lokal) | Die Teststeuerung setzt während des Auftrags im EG eine unabhängige Linie von (9,0 / 0,4) nach (10,5 / 0,4) m. Beim Ebenenwechsel bleibt der Bezug des Auftrags zur Wand 42 im 1. OG erhalten. |
| Lokaler KI-Vorschlag (`Test/Haus-5-Deckenrand.png`, lokal) | Qwen3.5-9B liefert für D05 die beauftragten 40 mm Trittschalldämmung und 65 mm Estrich. Der Abstand der Testaufnahmen vor und nach dem Auftrag beträgt rund 50 Sekunden. Das ist eine einzelne Messung einschließlich Modellstart. Die Zielmaße gibt der Versuchsauftrag vor. |
| Handkorrektur und Verlauf (`Test/Haus-6-Verlauf.png`, lokal) | Die Teststeuerung korrigiert den Estrich auf 60 mm. Modell und Verlauf enthalten nach der Übernahme den ursprünglichen Vorschlag und die Korrektur. Der neue Bodenaufbau beträgt 115 mm. Die zweite Bezugswand 40 erhält dieselben Schichtwerte. D05 als SVG (`Test/Haus-Deckenrand.svg`, lokal) |
| Ergebnis (`Test/Haus-7-Ergebnis.png`, lokal) | Fertigfußboden bei +3,485 m, Dach bei +6,435 m. Die EG-Linie bleibt erhalten. Das dekodierte JSON stimmt mit Zeichnung und Gebäudedaten überein. Prüfprotokoll (`Test/Haus-KI.txt`, lokal) · Modell mit Verlauf (`Test/Haus-KI.json`, lokal) · Schnittblatt (`Test/Haus-Ergebnis.svg`, lokal) |
| Abgewiesene Antwort | Beim ersten Durchlauf lieferte das Modell einen Fensterparameter am Deckenrand. Die Prüfung sperrte die Übernahme. Der korrigierte Ablauf fordert für diese Variante ein eigenes Antwortschema an. Rust verwirft fehlende, zusätzliche oder vertauschte Maße. |
| Weitere Tests | Zwei Wege zum selben Deckenrand, Rücknahme der ganzen Plattenänderung, ungültige Grundrisse und Konturen, bereits überholte Antworten, Höhenkonflikt mit einer Öffnung, unabhängige niedrige Wände, Geschosskopie und leere Ebene. Ansichten in 1024 × 620 und 1440 × 900 logischen Punkten. |

## Rust-Tests und frühere Vergleichsläufe

| Prüfung | Beobachtung |
| --- | --- |
| Rust-Tests im Release-Build | In 0.4 waren 92 Tests bestanden, 0 fehlgeschlagen. Sie prüfen Geometrie, Räume, Fang, Schichtaufbau, Schnitte, Details, Änderungsgrenzen, Interaktion, Zeichenbefehle und Rücknahme. |
| Höhenunterschied der Fensterbank | Im Test ergeben 155 mm Rahmeneinrückung, 60 mm Überstand und 6° Gefälle rund 22,6 mm. Nach der Korrektur auf 65 mm sind es 23,1 mm. Beim Wandfuß liegt die Unterkante der Platte 330 mm unter der Oberkante des Fertigfußbodens im Beispiel. |
| Schnittgeometrie | Endliche Linie von (−1, 4) nach (13, 4) durch Fenster 19 und 24. Die Umkehrung vertauscht die Reihenfolge. Getestet sind auch ein schräger Schnitt durch eine Laibung, ein gedrehter Wandzug, eine Tür und ein konkaver Raum mit zwei Teilstrecken. Gerader Schnitt (`Test/EG-0-Schnitt.png`, lokal) · Schräger Schnitt (`Test/EG-2-Diagonal.png`, lokal) |
| Bedienung mit egui-Ereignissen | Zwei Mausklicks legen eine schräge Linie fest. Rückgängig und Wiederholen stellen die Lage wieder her. Ein weiterer Test zieht die Brüstung von 0,90 auf 1,10 m, prüft die unveränderte Kamera, nimmt die Bewegung zurück und öffnet über D03 den Sturz des anderen Fensters. |
| Schnittblatt | Die beiden SVG-Dateien lassen sich als XML lesen. Jede enthält einen Schnitt und vier Anschlusszeichnungen. Fenster 19 wechselt von 0,90 auf 1,05 m Brüstung und von 2,40 auf 2,55 m Oberkante. Fenster 24 bleibt bei 0,90 und 2,40 m. Ein nicht übernommener Entwurf ändert den Export nicht. Vorher (`Test/Schnitt.svg`, lokal) · Nachher (`Test/Schnitt-geaendert.svg`, lokal) |
| Auswahl und Warteliste | Mit dem Umfang „Auswahl“ entsteht ein Auftrag, mit „Im Schnitt“ entstehen zwei. Doppelaufträge werden unterdrückt. Eine vor Arbeitsbeginn veränderte Wandgruppe blockiert den alten Vorschlag. Das andere Ziel bleibt gültig. Ein ungültiges Schnittsegment wird beim Öffnen abgewiesen. |
| Lokales Modell, zwei Fenster | Der vorherige Stand aus Archiv/0.3 lief mit `--schnitt-ki`. In diesem Test lieferte das lokale Qwen-Modell beide Entwürfe mit 60 mm Überstand und 6° Neigung in zusammen rund 114 Sekunden. Der Test ergänzte nach der Beauftragung eine Linie. Fenster 19 wurde auf 65 mm korrigiert und übernommen, der Vorschlag für Fenster 24 verworfen. Nach dem Einlesen waren 37 Objekte, die Schnittlinie und eine Detailrevision mit Vorschlag und Korrektur vorhanden. Protokoll (`Test/Schnitt-KI.txt`, lokal) · Testmodell (`Test/Schnitt-KI.json`, lokal) · Prüfung (`Test/EG-6-Pruefung.png`, lokal) |
| Qualität der KI-Fragen | Im Lauf mit dem Einzelgeschoss fragte das Modell bei beiden Fenstern nach dem seitlichen Anschluss der Fensterbank an die Laibung. Der vorherige Lauf hatte die Eingabegrenzen des Programms abgefragt. Die neue Fassung trennt beide Aspekte. Die Antwort der KI beschreibt ihren ursprünglichen Vorschlag. Die geometrische Auswertung berücksichtigt auch spätere Handkorrekturen. |
| Fünf Detailansichten | Alle fünf SVG-Schnitte ändern sich bei einer Änderung der Dämmung. Sie nutzen dieselbe Baugruppe wie die Oberfläche. SVG-Serie (`Test/Anschluesse.svg`, lokal) |
| Maß direkt im Plan | egui-Test mit Mausereignissen am Maß für den Überstand. Ziehen von 45 auf 60 mm verändert den Entwurf und lässt die Kamera stehen. Separat getestet wurde ein Klick auf dasselbe Maß und die Eingabe von 68 mm mit Enter. |
| Konfliktfälle mit kontrollierten Testantworten | Bei gelöschtem Fenster, verschobener Bezugswand oder Änderung nach Erhalt wird eine veraltete Antwort nicht übernommen. Ein zeitgleich manuell angelegter Entwurf hat Vorrang. Rückgängig erhält die unabhängig gezeichnete Linie. |
| Automatische Vorschläge | Das Vormerken geänderter Fenster ist per Test geprüft. Ein längerer Stapellauf mit vielen KI-Antworten ist offen. |
| Räume | Geprüft wurden zum Beispiel fünf Räume im Beispielhaus, schräge Achsen, T- und Kreuzungspunkte, ungleiche Wandstärken und ein Raster aus 150 Wänden. Die Erkennung begrenzt die Arbeit auf 384 Wandachsen, 4096 Teilkanten und 1024 Räume. |
| Manuelles Zeichnen über egui-Ereignisse | Tastatur und Maus setzen einen Raum und eine Tür, wählen die Tür vor der Wand aus, ziehen die Wand samt Tür und prüfen Rückgängig und Wiederholen. Eine weitere Sequenz tippt 3,25 m ein und prüft das Wandende. |
| Agent und Planstand | Getrennter Vorschlag, Originalansicht, Ablehnen, Übernehmen, Rückgängig und Verwerfen einer inzwischen veralteten Antwort. Im isolierten Test des Agententransports erzwingt ein lokaler Testdienst auch eine fehlerhafte Erstantwort. |
| Start der Windows-EXE | Der Testmodus steuert die Zustandswechsel, ruft die Zeichenfunktionen direkt auf und übernimmt den Vorschlag automatisch im synthetischen Test. Er speichert die Fensteransichten im Testordner und beendet sich. Die normale Anwendung wartet auf eine menschliche Entscheidung. |

### Zusätzlich in vorherigen Rust-Ständen geprüft

| Prüfung | Beobachtung |
| --- | --- |
| Einzelauftrag für F-18 | Im Test mit `--parallel` blieb die im Grundriss ergänzte Linie erhalten, als der Test die Fensterbank von 60 auf 65 mm korrigierte, den Vorschlag übernahm und die Zeichnung wieder einlas. Prüfschritte (`Test/Parallel.txt`, lokal) · Modell und Verlauf (`Test/Parallel.json`, lokal) |
| Tatsächliches lokales Sprachmodell | Qwen3.5-9B-Q4_K_M hat über den lokalen Server das Fenster in Wand 1 erzeugt. Die Anwendung prüfte vor dem Übernehmen den unveränderten Originalplan und anschließend alle 36 Bestandsobjekte plus das zusätzliche Fenster. Rund 63 Sekunden bis zur Vorschau im letzten Lauf, rund 89 Sekunden im vorigen Lauf am Beispielhaus. Diese Einzelmessungen hängen von der Auslastung ab. Ergebnis (`Test/Lauf.txt`, lokal) |
| Zweiter Auftrag am Einzelbauteil | Im separaten Modelltest entstand ein 2 m breites Fenster in einer 8 m langen Wand. Nach dem Folgeauftrag lagen Wand und Fenster beide um 0,40 m weiter rechts. |
| Diktat ohne Mikrofon | Die EXE hat mit `--diktat-test` eine synthetisch erzeugte WAV-Datei (`Test/Teststimme.wav`, lokal) an den lokalen Whisper-Adapter übergeben. Erkannt wurden „Hamburg, Berlin, Frankfurt, Munich.“ Protokoll (`Test/Diktat.txt`, lokal) |

**Offene Prüfungen**  
Kein Zugriff auf das reale Mikrofon, kein Praxistest deutscher Fachbegriffe und Maßangaben. Die Windows-Dateidialoge wurden nicht interaktiv durchgespielt. Ein Import des DXF in ein externes CAD-System wurde nicht geprüft. Die Visualisierung ist am Beispielgebäude kontrolliert. Große Gebäude, unterschiedliche Grafikkarten und die Praxistauglichkeit in einem Planungsbüro sind offen.

## Lokale Laufzeit

- Oberfläche, Geometrie, Eingaben, 3D-Rasterung, Änderungsprüfung, Export und die WinMM-Aufnahme sind in Rust implementiert. Die beiden Inferenzlaufzeiten arbeiten als eigene lokale Prozesse.
- Die KI verwendet die bereits vorhandenen Dateien `Grat/engine/runtime/b13171/llama-server.exe` und `Grat/engine/runtime/Qwen3.5-9B-Q4_K_M.gguf` als lokale Laufzeit und Modellgewichte. Diese Dateien liest der Prototyp für seinen eigenen Prozess. Er startet keine GRAT-Anwendung. Optional lassen sich eigene Pfade über `KIONOV_LLAMA_SERVER` und `KIONOV_GGUF` setzen.
- `KIONOV_LLM_PORT` wählt alternativ einen vorhandenen lokalen OpenAI-kompatiblen Dienst auf 127.0.0.1. `KIONOV_LLM_MODEL` bezeichnet dessen Modell. Ein eigener Server läuft auf einem freien Loopback-Port im Offline-Modus. Beim normalen Schließen endet der selbst gestartete Prozess. Der Client akzeptiert keine externen Zieladressen oder Umleitungen.
- Begrenzungen des Agenten sind unter anderem 128 Befehle pro Antwort und ein lokales Kontextfenster von 8192 Tokens. Bei umfangreichen Zeichnungen empfiehlt sich **Auswahl**. Die geometrische Validierung prüft keine vollständige Übereinstimmung mit der Absicht des Auftraggebers.
- Für das Diktat ruft Rust einen isolierten Adapter mit Python 3.12 und Faster Whisper 1.2.1 auf. Pakete liegen in `Lokal/Sprache`. Das mehrsprachige Modell `Systran/faster-whisper-tiny` kommt aus dem vorhandenen lokalen Modellcache. `KIONOV_WHISPER_PYTHON` und `KIONOV_WHISPER_MODELL` können den Interpreter und das Modellverzeichnis angeben. Der Adapter nutzt Offline-Modus und bekommt die PCM-Daten über eine Pipe. Der Windows-Desktop-Erkenner war für Deutsch registriert, ließ sich auf diesem Rechner jedoch nicht starten und ist im aktuellen Ablauf ersetzt.
- Das Kopieren allein der EXE auf einen anderen Rechner überträgt weder die lokalen Modelle noch die Diktat-Laufzeit. Das manuelle Zeichnen benötigt die Modelle nicht.

## Erneut bauen

Im Ordner `Bau-Fachapps/Plan-Rust` die laufende Anwendung schließen und `./Bauen.ps1` ausführen. Das Skript nutzt die vorhandene GNU-Rust-Toolchain und den Cargo-Cache mit `--locked --offline`. Die lokalen Hilfsprogramme unter `target/tools` werden beim Build gebraucht. Ein vollständiges Löschen von `target` würde sie ebenfalls entfernen. Der Build ist auf diesem Rechner geprüft.

Die GNU-Werkzeuge stammen aus den öffentlichen [MSYS2-UCRT64-Paketen](https://repo.msys2.org/mingw/ucrt64/). Für den Build wurden Binutils 2.47-5, gettext-runtime 1.0-1, libiconv 1.19.1-1, zlib 1.4-3 und zstd 1.6.0-1 lokal entpackt und die Archivprüfsummen abgeglichen. Die Rust-Abhängigkeiten stehen in `Cargo.lock`. Schriftlizenzen liegen in `assets`. Die Gestaltung folgt den lokalen KIONOV-Vorgaben.

Die Modi `--werkstatt-ki`, `--europa-ki`, `--treppe`, `--treppe-ki`, `--haus`, `--haus-ki`, `--schnitt`, `--schnitt-ki`, `--studio`, `--parallel`, `--detail-test`, `--bilder`, `--ablauf` und `--diktat-test` sind nur für diesen lokalen Testordner vorgesehen. Sie aktualisieren vorhandene Prüfnachweise. Die Anwendung ohne Parameter schreibt diese Dateien nicht.
