# KI-05 und KI-07 · Mit dem KI-Agenten weiterzeichnen

## KI beim ersten Start auswählen

Unter **Einstellungen → KI und Konto** lässt sich die Auswahl ändern. **Später** lässt beim ersten Start die KI aus und fragt beim nächsten Start erneut. **Ohne KI weiter** speichert diese Wahl. Manuelles Zeichnen und feste Maßbefehle bleiben verfügbar.

- **ChatGPT** nutzt die vorhandene Anmeldung oder öffnet auf ausdrücklichen Klick die Anmeldung im Browser. Für Planaufträge das Kontomodell prüfen und aktivieren.
- **Lokales CAD-Modell** verwendet die eingerichtete CAD-Laufzeit. **Lokale Adresse** erwartet einen laufenden Dienst auf diesem Rechner, zum Beispiel unter `http://127.0.0.1:11434/v1`, und seine exakte Modellkennung.
- **Modellserver** erwartet eine HTTPS-Basis-URL und eine Modellkennung. Verwende nur einen für die Daten freigegebenen Dienst ohne Anmeldedaten in der URL. Der Dienst muss Chat Completions mit nicht gestreamter Textantwort, passender Modellkennung und abschließendem Status `stop` unterstützen. Es gibt keinen automatischen Anbieterwechsel.

Die Auswahl liegt im Benutzerverzeichnis unter `KIONOV/Plan/ki.json`. Kontodaten verbleiben im geschützten Kontospeicher. Für eigene Adressen zeigt die Planprüfung vor dem Versand den Zielort und den Ausschnitt. Beim laufenden Zeichengespräch gehen nach dem Start die Aufträge und der benötigte Kontext direkt an den gewählten Dienst. Das gilt auch für parallele Prüfungen. Die gesonderten Funktionen für Bilder, Sprachdienste und Fachberechnungen behalten ihre eigenen Freigaben.

### Prüfstand der Anbieterwahl

Zwei gezielte Rust-Tests und acht vorhandene Kontotests bestanden unter Windows. Ein simulierter Dienst auf Loopback erhielt den synthetischen Auftrag „Testwand“ ohne Autorisierungsheader. Der Wechsel der Modellkennung sperrte die alte Freigabe. Die Tests nutzten weder ein echtes Sprachmodell noch eine echte Anmeldung. Die lokale CAD-Laufzeit im Zeichengespräch und ein externer HTTPS-Dienst bleiben praktisch zu prüfen.

### Erster Start und Fensterprobe am 23. Dezember 2026

Ohne `ki.json` öffnet das Programm beim Start **KI und Konto**. Bisher blieb das Fenster dahinter schwarz. Jetzt steht dort der Einstieg mit Navigation, Kopf- und Statuszeile unter der üblichen Abdunklung. Tasten und Text erreichen nur den Dialog. Ein Klick neben den Dialog oder **Esc** schließt ihn, ohne im Einstieg etwas auszulösen. Danach ist der Einstieg bedienbar.

Die [Fensterprobe](../../src/fensterprobe.rs) läuft immer ohne KI. Sie liest weder `ki.json` noch den Kontospeicher und zeigt die API-Transkription unabhängig von `OPENAI_API_KEY` als nicht eingerichtet. Der Dialog des ersten Starts ist als letzte Ansicht **Erststart** enthalten. Liegt **KI und Konto** über einer anderen Ansicht, endet die Probe mit Code 2 und einem Eintrag in `Fehler.txt`. Vorher endete sie auch mit verdeckten Bildern mit Code 0.

| Prüfung | Ergebnis |
|---|---|
| `erststart_zeigt_den_einstieg_hinter_dem_dialog_und_sperrt_ihn` in [Kontotests](../../src/konto/tests.rs) | Bestanden bei 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 640. Geprüft sind der sichtbare Einstieg, Strg+K, Strg+J, Strg+N, W, Tab, Texteingabe, Klick und Esc |
| `probe_laeuft_ohne_ki_und_ohne_konten` in der [Fensterprobe](../../src/fensterprobe.rs) | Bestanden. Auch ein geöffneter Kontodialog startet keinen Zugriff auf Konten |
| Gesamtlauf im Release-Profil | kionov-plan 1716 bestanden, kein Fehler, 70 übersprungen. Dazu aufmasskern 56, bildkern 18 und geometriekern 50 |
| Programmstart unter Windows mit leerem Benutzerordner | Der Einstieg ist hinter dem Dialog sichtbar |
| `--fensterprobe=<Breite> --pruefab=197` mit 1440, 1280, 1024 und 720 | Je 36 Ansichten, Code 0, alle Bilder gesichtet. Zwei Läufe ohne `ki.json`, zwei mit einer gespeicherten Wahl für ChatGPT und Modellserver. Im Benutzerordner entstand keine Datei |
| `--fensterprobe=1440` ohne Einstiegspunkt | 232 Ansichten, Code 0 |

Die Bilder liegen lokal unter `Test/Fenster` und werden nicht eingecheckt. Eine neue Anmeldung bei ChatGPT aus dem Erststart heraus bleibt eine persönliche Prüfung.

## Einstieg

1. Im Grundriss **Agenten** öffnen. Bei einer vorhandenen Wand **Auswahl binden** drücken. Für eine neue Wand **Nächste Wand** verwenden.
2. **KI-Agent direkt** startet eine Sitzung mit direkten Wandänderungen. Bei **Nur Gespräch** bleiben CAD-Aktionen gesperrt. Für ChatGPT bei Bedarf unter **KI und Konto** anmelden. Bei mehreren Konten zuerst das richtige auswählen.
3. Über **Zuhören** das lokale Diktat einschalten oder Text mit Enter abschicken. Die Aufnahme bleibt freiwillig. Erst nach dem Endpunkt kann der KI-Agent die Maße der neuen Wand erhalten. Folgeaufträge bleiben auf die fixierte Wand bezogen. Die Auswahl im Grundriss darf sich inzwischen ändern.
4. Zum Beispiel „Mach daraus eine Innenwand“, danach „Spiegle ihre Bezugslinie“ und „Wie viel Putz brauche ich auf beiden Seiten?“. **Gespräch und Aktionen** zeigt Antworten, die ausgeführten Änderungen und den gemeldeten Tokenverbrauch.
5. Mit **Stopp** die laufende Sitzung und wartende Sätze verwerfen. Bereits ausgeführte Aktionen bleiben. **Strg+Z** beendet bei erfolgreicher Rücknahme den Dialog und nimmt den letzten Planschritt zurück. Dabei gilt die Reihenfolge aller manuellen und automatischen Schritte. Mit **Strg+Y** lässt sich ein Schritt wiederherstellen.

## Wand und Tür im Erdgeschoss, weiterzeichnen im Obergeschoss

**KI-Agent direkt** bindet die gewählte Wand an ihr ursprüngliches Geschoss. Bei aktiver Sitzung ist folgender Auftrag möglich.

> Mach daraus eine tragende Innenwand mit 25 Zentimetern Ziegel. Setze mittig eine 90er-Tür ein. Prüfe den Anschluss an die Decke und arbeite die Details aus. Ich mache inzwischen im Obergeschoss weiter.

Eine neue Tür setzt eine Wand ohne Öffnungen voraus. Die 90 cm sind die modellierte Öffnungsbreite, die Höhe beträgt 210 cm. Bei einer unpassenden Tür wird die ganze Gruppe abgewiesen. Ziegel und Tragabsicht stehen im Detailvermerk. Der Kern ist geometrisch Mauerwerk. Eine konkrete Produktwahl, Bemessung oder Ausführungsfreigabe folgt daraus nicht. Die geometrische Deckenprüfung vergleicht Achse und beide Wandkanten mit dem darüberliegenden Plattenumriss und die Wandhöhe mit der lichten Höhe. Für die Treppenöffnung über diesem Geschoss prüft sie zusätzlich eine Überschneidung mit der gesamten Wandbreite. Frei geformte Durchbrüche, ein flächiger Auflagernachweis und Tragfähigkeit bleiben offen.

**Letzter KI-Schritt** öffnet die Wandansicht des letzten ausgewerteten Schritts. Die Maßkette läuft von A nach B. Wandfläche und Kernvolumen berücksichtigen die rechteckigen Türöffnungen. Laibungen, Sturzkörper, Überschneidungen mit anderen Wänden und gewerkspezifische Abrechnungsregeln sind nicht berücksichtigt. Das Ergebnis beschreibt den damaligen Stand. Der Detailvermerk bleibt im Projekt erhalten.

**KI-Schritt zurück** setzt die letzte Agentenänderung der Sitzung zurück. Dafür müssen die Gruppe, ihre Kennungen und die Geschossbezüge weiterhin stimmen. Die Schaltfläche ist bei laufenden Aufträgen und aktivem Mikrofon gesperrt. Im Direktmodus funktioniert auch ein eigener Satz per Text oder Diktat, etwa „Mach den letzten KI-Schritt rückgängig“ oder „Annulla l’ultima modifica IA“. Diese Sätze verarbeitet die lokale Warteschlange nach den vorherigen Aufträgen ohne weiteren Modellaufruf. Bei einem Fehler hält die Folge an. Bis zu 32 Änderungen bleiben während der Sitzung verfügbar. Stopp beendet diese Liste. Die normale Planhistorie bleibt erhalten.

**Italiano** schaltet vor Beginn der Aufnahme die Transkription auf Italienisch. **Vorlesen** nutzt bei ausgeschaltetem Mikrofon die lokale Systemstimme für die letzte Antwort. Unter Windows wird eine passende installierte Stimme bevorzugt. Andernfalls spricht die Standardstimme. Unter Linux wird espeak-ng benötigt.

## Was gleichzeitig läuft

Bis zu sechs Sätze warten auf die laufende Antwort. Jeder Auftrag verwendet den Wandstand nach dem vorigen Schritt. **Parallel prüfen** startet für denselben Satz zwei getrennte Modellaufrufe mit unterschiedlichen Rollen. Beide müssen dieselben Aktionsfelder liefern. Das verbraucht zusätzliches Kontingent. Die zweite Interpretation ist keine unabhängige fachliche Freigabe. Bei Abweichung, ungültigen Werten, geändertem Ziel oder Dienstfehler wird die Folge abgebrochen. Bereits übermittelte Anfragen können auch nach Stopp zum Verbrauch zählen.

Im Anschluss an die KI-Auswertung laufen die lokale Anschlussprüfung und die Mengenermittlung parallel auf der vorgeschlagenen Geometrie. Danach entstehen die Maßkette und der gemeinsame Bericht. Das sind deterministische Rust-Berechnungen. Sie benötigen keine zusätzlichen Kontingentaufrufe.

## Umfang und Daten

Unterstützt werden einzelne untypisierte Wände ohne Öffnungen oder mit Türen. Der Richtungswechsel bleibt auf Wände ohne Öffnungen begrenzt. Möglich sind der Wechsel zu einer Innenwand aus Mauerwerk mit beidseitigem Putz, Änderung der Kern- und Putzdicke, Wandhöhe, Nettomengen und Umkehrung der mittigen Achsrichtung. Die Achse bleibt mittig. Andere Objekttypen, freier Bezugskantenversatz und das gezielte Zurücknehmen beliebiger früherer Schritte sind offen. Die vorhandene Einzelvorschau bleibt separat verfügbar.

Im Direktmodus gehen der Satz, höchstens fünf vorherige Frage-Antwort-Paare sowie Wandmaße, Türanzahl und gegebenenfalls die lichte Geschosshöhe an den ausgewählten Anbieter. Im reinen Gespräch entfällt die Wand. Im Freitext können selbst eingegebene oder diktierte Projektdaten enthalten sein. Kein Versand von Rohaufnahmen, Dateien oder vollständigen Plänen. Der Verlauf der Sitzung bleibt im Arbeitsspeicher. Bei Fokusverlust stoppt das Mikrofon. Zum Beenden laufender Aufträge **Stopp** verwenden.

## Tests

Die Offline-Tests laufen mit `cargo test --locked --offline -p kionov-plan -- begleitung`. Der separate Test `cargo test --locked --offline -p kionov-plan -- gespraech::tests::live_astra --ignored --nocapture` nutzt vier echte Modellaufrufe bei erfolgreichem Durchlauf. Er verwendet nur synthetische Maße, prüft die tatsächliche Änderung nach zwei Sätzen und nimmt beide Schritte zurück.

Bei mehreren Konten kann für den Live-Test die bestätigte, ab 1 gezählte Position in der Kontoliste als `KIONOV_TEST_ACCOUNT_INDEX` im Testprozess gesetzt werden. Der normale App-Betrieb liest diese Testvariable nicht.

## Prüfstand am 14. Dezember 2026

Der vollständige Workspace-Test vor der letzten Kontoabgrenzung ergab 923 bestandene und zwei ausgelassene Tests. Nach der Kontoabgrenzung bestanden 28 gezielte Offline-Tests für Begleitung und Konto. Unter Windows wurde im Beispiel „Haus am Hof“ Wand 12 fixiert. Der Start von „Astra direkt“ erkannte mehrere Kontoidentitäten und hielt vor der Übertragung an. Die Mikrofonprüfung mit echter deutscher Sprache bleibt offen.

### Live-Test mit ausgewähltem ChatGPT-Konto

Am 14. Dezember 2026 bestand `gespraech::tests::live_astra` auf Windows mit Stand `caed2fa` in 10,86 Sekunden. Für jeden der zwei aufeinanderfolgenden Textaufträge liefen Planung und Gegenprüfung parallel über `gpt-6.3-astra`. Beide Auswertungen stimmten jeweils in den Aktionsfeldern überein. Die App führte die Änderungen ohne Einzelbestätigung aus.

| Auftrag an der synthetischen Wand 37 | Ausgeführte Änderung | Gemeldete Tokens beider Aufrufe |
|---|---|---:|
| Innenwand mit Standardaufbau | 360 auf 145 mm, davon 115 mm Mauerwerk und beidseitig 15 mm Putz | 1.007 |
| Nur die Bezugslinie spiegeln | Richtung der mittigen Achse von B nach A | 1.076 |

Nach zwei Rücknahmen entsprach das Zeichnungsdokument exakt dem Ausgangsstand. Die Summe von 2.083 Tokens beschreibt den gemeldeten Verbrauch der vier Anfragen. Der Test ermittelt weder das Restkontingent noch eine Abrechnung. Die Kontoauswahl galt nur für diesen Testprozess.

### Stopp und Rücknahme bei ausstehender Antwort

Die Bedienproben in `src/begleitung/gespraech.rs` verwenden vorgegebene Transkripte und simulierte Modellantworten. Eine früh eintreffende Kontrollantwort änderte die Zeichnung nicht. Erst die übereinstimmende Planungsantwort aktualisierte die gebundene Wand. Die inzwischen gezeichnete zweite Wand und der Zeichenanker blieben erhalten. Ein Zeigerklick auf **Stopp** trennte die ausstehende Folgeantwort und beendete das simulierte Diktat. Geprüft wurde die Leiste bei 1440 × 900, 1280 × 720 und 720 × 640. Ein separater Test bei 1280 × 720 prüfte die Rücknahme während der ausstehenden Gegenprüfung. Insgesamt bestanden 30 gezielte Offline-Tests, zwei Online-Tests waren ausgenommen.

### Live-Test am Wohnhaus am Hang

Der Test `gespraech::tests::live_hill` verwendet die tatsächliche synthetische Hanghausvorlage. Er erstellt im Erdgeschoss eine vier Meter lange Wand, startet die parallele Astra-Auswertung, wechselt ins Obergeschoss und zeichnet manuell weiter. Er prüft die Öffnung, das Einlesen des gespeicherten Modellstands und die gezielte Rücknahme inklusive unverändertem Grundstück und unveränderten späteren Linien.

Am 14. Dezember 2026 bestanden beide parallelen Astra-Aufrufe mit insgesamt 1.533 gemeldeten Tokens. Der gesamte Test dauerte 9,28 Sekunden. Wand 208 wechselte von 360 auf 280 mm. Die 900 mm breite Tür ließ beidseits 1.550 mm Wand stehen. Die 220 mm starke Decke überdeckte im Umriss die volle Wandachse von 4 m. Zur lichten Höhe fehlten 0 mm. Die Stimme wurde separat über eine synthetische Audioausgabe in den Arbeitsspeicher geprüft. Windows stellte dabei nur die englische Standardstimme bereit. Die Erkennung realer deutscher und italienischer Mikrofoneingaben ist offen.

### Lokale Fachauswertung und Rücknahme am 14. Dezember 2026

Der Offline-Test zum Hanghaus verwendet eine feste Modellantwort. Bei 4,00 m Wandlänge und 3,00 m Höhe ergibt die Tür von 0,90 × 2,10 m eine Nettofläche von 10,11 m² und ein geometrisches Kernvolumen von 2,5275 m³ bei 25 cm Kernstärke. Die Maßkette lautet 1.550 / 900 / 1.550 mm. Ein simulierter Klick öffnete die Wandansicht bei 1280 × 720.

Ein eigener Geometrietest verschiebt eine Treppenöffnung zunächst an den Wandrand und dann über die Achse. Die erste Lage löste trotz 4,00 m Achsüberdeckung eine Warnung aus, die zweite ergab 2,88 m Überdeckung. Die Treppe zum darunterliegenden Geschoss löste keinen falschen Alarm aus. Die Rücknahme über deutsche und italienische Testtranskripte wartete auf die zweite Modellantwort und stellte das Dokument wieder her. Für diese Prüfungen wurde kein weiterer Live-Aufruf ausgelöst.
