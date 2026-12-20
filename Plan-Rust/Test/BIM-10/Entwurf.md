# BIM-10 · Veränderliche Wandgeometrie

## Fachlicher Einsatz

Eine gerade oder gekrümmte Bestandswand folgt selten einem einfachen Rechteck. Die Achse bleibt vermessbar. Anlauf, Dicke und Oberkante unterscheiden sich zwischen Anfang und Ende. Eine Öffnung braucht einen eigenen Bezug zur geneigten Wand und beide Laibungen. Die Außenseite muss auch unter flachem Licht durchgehend wirken.

## Entwurf

- Eine markierte Wand führt über **Wandform** zur tatsächlichen Wandachse. Koordinaten und Durchbiegung sind im Grundriss zugänglich. Anfang und Ende sowie die Richtung der Außenseite sind eindeutig gekennzeichnet.
- **Verlauf**, **Querschnitt** und **Öffnungen** teilen sich eine große Zeichnung. Eine Schnittmarke verschiebt den Querschnitt. Gleichbleibende Maße werden nur einmal eingegeben. Erst ein abweichender Endwert benötigt ein weiteres Feld.
- Bei einer Öffnung bleiben Lage, Unterkante und Höhe nachvollziehbar. Beide Laibungen lassen sich mit einem seitlichen Versatz prüfen. Der Entwurf zeigt freie Breite an Innen- und Außenseite und die engste Stelle bis zum oberen Rand.
- Eine manuelle Eingabe bleibt während eines Vorschlags zugänglich. Bei einer fachlich unmöglichen Konstellation die betreffende Station bezeichnen. Die Prüfung umfasst Maße, Seitenflächen mit und ohne Abzug, Rauminhalt, Folgen für Öffnungen und Grenzen der Darstellung. Vorher und Vorschau verwenden dieselbe Kamera.
- Farben auf hellem Zeichengrund und Gliederung gemäß KIONOV-App-Standard. Im schmalen Fenster bleiben Arbeitsansicht und Eingaben einzeln direkt erreichbar.

## Abgrenzung und Test

Die Modellgeometrie ist für Flächen, Schnitte und Austausch maßgeblich. Eine kreisförmige Wandachse behält Radius und Bogenlänge unabhängig von der Anzahl sichtbarer Facetten. Innere Flächen am Achswechsel und fiktive Rahmenkanten dürfen weder in den Mengen noch im Bild erscheinen. Abweichungen zwischen exakten Kurven und tessellierter Übergabe ausweisen. Reine Darstellungsvarianten dürfen das Projekt nicht ändern.

Prüfen mit einem rechteckigen Grenzfall, einem geneigten Wandzug unter einer steigenden Dachfläche, beidseitig schiefer Laibung, einer runden Wand und unzulässigen Überschneidungen. Erinnerung bei einer späteren Änderung der Ausgangsdaten, gemeinsames Rückgängigmachen und unabhängige Kontrolle am exportierten Körper gehören zur Abnahme.

## Deckenrand im Geschossschnitt

Die Wandachse verläuft bei den Beispielhäusern am Rand der Plattenkontur. Die Platte endet dort. Die außen liegenden Anteile aus Beton, Dämmung und Putz entstehen in `src/schichten.rs` am Fuß der oberen Wand. Am Sockel berücksichtigt der Putz die eingestellte Tiefe. Der Geschossschnitt in `src/schnittbild/plattenrand.rs` schneidet die Grundpolygone der Randkörper mit der begrenzten Schnittachse und übernimmt ihre tatsächlichen Höhen relativ zur Fertigfußbodenoberkante. Ein zusätzlicher Punkt auf der Geraden ändert weder das Gehrungsende noch das Volumen.

Bei **Bis UK Decke** prüft `src/flaeche/teilung/wand.rs` zuerst die Plattenabdeckung und die Treppenöffnung. Für die zusätzliche Randlösung muss die innere Wandhälfte von der Platte abgedeckt sein. Die Wand darüber muss gleich orientiert sein, dieselben Endpunkte und dieselben Dicken haben und tatsächlich Randdämmung erzeugen. Das Werkzeug ändert die Höhe der unteren Wand, Strg+Z stellt den vorherigen Stand wieder her.

Die Prüfung umfasst keine Tragfähigkeit, keine Befestigungen und keinen Wärmebrückennachweis. Die geometrische Übereinstimmung der Schichtdicken ist keine Prüfung der Materialverträglichkeit. Bei Typbindung, geneigten oder gekrümmten Wänden, versetzten Geschossen und geteilten Gegenwänden bleibt eine gesonderte Bearbeitung erforderlich. Die Dachkante bleibt gesondert zu behandeln.

Prüffälle im Rust-Testlauf
- `hanghaus_schnitt_trifft_reale_randkoerper` vergleicht die geschnittenen Streifen des Hanghauses mit den Prismen des vollständigen Wandmodells je Geschoss.
- `deckenkante_bleibt_bei_zwischenpunkten_und_umkehr_gleich` prüft senkrechten und schrägen Schnitt, umgekehrte Richtung, zusätzliche Eckpunkte, Mengen und einen tatsächlichen Knick.
- `aussenwand_erreicht_passenden_deckenrand` prüft die Höhenänderung, einen widersprüchlichen Aufbau und Rücknahme am Haus am Hof.

## Bodenaufbau und Wandfuß

Ohne Auswahl gilt wie in älteren Projekten die Annahme „Rohdecke“. Bei „Estrich“ laufen Estrich und Trittschalldämmung unter der Wand durch. Nur der Belag entfällt. Bei einer Kreuzung beansprucht der tiefere Wandfuß die gemeinsame Fläche. Eine 6 m lange Wand auf Rohdecke und eine 4 m lange Wand auf Estrich mit je 25 cm Dicke belegen bei rechtwinkliger Kreuzung 1,5 m² auf Rohdecke und 0,9375 m² zusätzlich auf Estrich.

Die Auswahl „Estrich“ setzt eine Geschossplatte mit Belag und Estrich voraus. Die Prüfung umfasst die Wandbreite am Plattenrand und die Treppenöffnung. „Tragend geplant“ bindet die Wand an die Rohdecke. Ein widersprüchlicher Sprachauftrag ändert die Wandgruppe nicht. Die geometrische Annahme zum Aufstand gilt jeweils für die ganze Wand. Sie muss bei Projekten mit schwimmendem Estrich, abweichenden Gründungen oder getrennten Bodenbelägen geprüft werden. Die Schichten am Wandfuß sind geometrische Annahmen. Sie begründen keine Tragwirkung.

`src/platte/boden.rs` ermittelt die horizontalen Querschnitte der Wandschichten auf Höhe des Fertigbodens. Laibungen und die außen liegenden Randstreifen bleiben ausgenommen. Die Vereinigung der Flächen wird mit der Plattenkontur ohne Treppenloch verschnitten. Dadurch zählen Kreuzungen einmal. Bei einer Tür ohne Schwelle reicht der Belag durch die Öffnung. Ein Fenster mit Brüstung unterbricht den Wandfuß nicht.

Der im Projekt bereits vorhandene Polygonkern i_overlay und die Triangulierung earcutr sind jetzt auch direkte Abhängigkeiten. Die Flächenbilanz wird vor der Übergabe geprüft. Bei fehlgeschlagener Zerlegung bleibt die einfache Plattendarstellung erhalten und die Schichtenliste weist auf die ungeklärte Ebene hin. Die schnelle Erstansicht großer Modelle und die separate schematische Umbauansicht zeigen weiterhin eine vereinfachte Platte.

Die detaillierte CPU- und GPU-Ansicht und das Renderstudio verwenden die Flächen aus `src/raum/boden.rs`. Eine Änderung am Grundriss einer bodentiefen Öffnung erfordert auch die Aktualisierung des Bodens. Bis zur getrennten Aktualisierung des Bodenpuffers baut CAD NG die Ansicht dafür neu auf. Fenster mit unveränderter Brüstung über dem Boden können weiterhin einzeln aktualisiert werden.

Die Schichtenliste führt unter P je Geschoss die drei Bodenschichten und das Volumen am Wandfuß getrennt. Die Wandsummen bleiben auf W-Positionen beschränkt. Die Rohplattenmengen enthalten den Tragkörper ohne Bodenaufbau. Die Flächen sind geometrische Entwurfswerte ohne Verschnitt.

### Schichten am Wandfuß

Die Flächen der Wand bei OK Fertigfußboden bilden den Querschnitt der senkrechten Prismen bis zur Rohdecke oder bis zum Estrich. Der tiefere Fuß hat Vorrang. Bei gleicher Tiefe belegen zuerst die Kerne, dann die Dämmung und zuletzt die Putzlagen die verbleibende Fläche. Gleichrangige, unterschiedliche Materialien teilen die Überlappung als „Ungeklärt“ aus. Fehlt ein verwendbarer Wandaufbau, bleibt „Ungeschichtet“ stehen. Die Schichtenliste kennzeichnet die Verlängerung als Annahme. Der Putz kann in der Ausführung früher enden. Insbesondere Abdichtungen, Randdämmstreifen, thermische Trennung und Lastübertragung sind gesondert zu planen.

Der Modellschnitt schneidet die Teilflächen entlang der Schnittachse. Die 3D-Ansicht trianguliert die Oberseiten und zeigt am Plattenrand die Außenflächen. Innere Berührungsflächen werden nicht doppelt gezeichnet. Die P-Positionen geben die Höhe des Wandfußes in mm, die Nettofläche im Grundriss in m² und das zugehörige Volumen in m³ an. Die W-Positionen oberhalb des Fertigbodens ändern sich nicht.

Die Mengenprobe am Hanghaus vergleicht je Ebene die Summe der Volumen mit der Plattenfläche abzüglich Treppenloch und Belag, multipliziert mit 110 mm. Im EG ergeben sich 0,6645 m³ Mauerwerk, 0,2818 m³ ohne Schichtaufbau und 0,0598 m³ Innenputz. Eine zweite Probe führt den 250-mm-Kern mit beidseitig 15 mm Putz an einer 900-mm-Tür vorbei. Bei 6 m Wandlänge bleiben 1,275 m² Kern und 0,153 m² Putz. Der Durchgang bleibt bei beiden Aufstandshöhen frei.

### Rechenprobe

Auf einer 8 × 6 m großen Platte mit 2 m² Treppenloch bleiben 46 m². Eine 6 m lange und 25 cm dicke Wand mit mittigem 90-cm-Durchgang belegt 1,275 m². Damit verbleiben 44,725 m² Boden. Mit einem Fenster auf 80 cm Brüstung belegt die Wand 1,5 m². Die Tests prüfen außerdem eine schräge Wand, die Umkehr der Zeichenrichtung, eine Kreuzung sowie alle drei Ebenen des Hanghauses.

## Laibungen im Direktgespräch

Die Tests mit Filter `laibung_` starten an der strukturierten Antwort. Sie prüfen den Weg bis zum geänderten Modell und zurück. Die Sprach- und Kontoabnahme ist separat offen.

1. An einer 4 m langen Wand „Setze eine 90er-Tür mit 25 cm Abstand der Laibung vom Wandende“. Die Maßkette ab Wandstart lautet 2850 / 900 / 250 mm.
2. „Allargala a 110 cm mantenendo ferma la spalletta verso la fine della parete e cambia la cerniera.“ Erwartet werden 2650 / 1100 / 250 mm mit gewechseltem Band.
3. „Schiebe sie 15 cm zum Wandanfang.“ Der Abstand am Ende wächst auf 400 mm. Das Band bleibt auf derselben Seite. Jeden Schritt einzeln zurücknehmen.
4. Eine schräge Wand von (54, 53) nach (50, 50) m zeichnen. Die nahe Fensterlaibung 350 mm ab Start liegt bei (53,72 / 52,79) m. Beim Verbreitern von 1200 auf 1500 mm mit festgehaltener Startkante bleibt dieser Punkt erhalten.

Bei widersprüchlichen Lageangaben, Versatz über das Wandende oder einer relativen Verschiebung ohne vorhandene Öffnung darf sich das Modell nicht ändern. Start und Ende folgen der Zeichenrichtung. Bei einer späteren Breitenänderung ohne Lageauftrag bleibt die Mitte erhalten.

## Tragabsicht im Obergeschoss korrigieren

Der Test `wandfuss_tragabsicht_im_og_korrigieren` bindet eine 4 m lange EG-Wand im Hanghaus. Während im OG eine Linie gezeichnet wird, erhält sie 250 mm Ziegelkern, beidseitig 15 mm Putz, eine 900-mm-Tür und die Markierung „tragend geplant“. Der Bericht erwartet (4,00 − 0,90) × 0,28 = 0,8680 m². Die Fläche beschreibt den Nennquerschnitt in der Draufsicht. Überschneidungen mit Nachbarwänden werden hier nicht aufgeteilt. Die Berechnung liefert keinen Tragfähigkeitsnachweis.

„Nimm die Tragabsicht zurück“ oder „Togli la destinazione portante“ entfernt die Markierung. Ohne gesonderte Vorgabe bleibt die Rohdecke gewählt. Das entspricht der manuellen Auswahl „Rohdecke“. Ein bloßer Estrichauftrag bei aktiver Tragabsicht scheitert. Erst nach ausdrücklicher Aufhebung kann der Wandfuß auf Estrich wechseln. Im Hanghaus liegt er dann 15 mm unter Fertigfußboden. Prüfen, speichern, erneut einlesen und zweimal gezielt zurücknehmen. Tür, Geschoss und OG-Zeichnung bleiben erhalten. Die kontrollierten Antworten prüfen die Verarbeitung ab dem strukturierten Auftrag.

Der IFC-Export schreibt im KIONOV-Eigenschaftssatz für einen ausdrücklich gewählten Fuß `WallBaseSurface` mit `StructuralSlab` oder `Screed`. Nur bei aktiver Tragabsicht steht zusätzlich `BearingDesignIntent` auf `PlannedUnverified`. Eine fehlende Markierung erlaubt keine Aussage über den Lastabtrag. Der Test prüft den erzeugten IFC-Text. Import in einer unabhängigen Anwendung steht aus.

Der Test `wandfuss_ueberdeckung_mit_durchgang_und_loch` schneidet eine 6 m lange, 25 cm dicke Wand mit einem 2 m breiten Plattenausschnitt. Eine 90-cm-Tür innerhalb des Ausschnitts darf nicht doppelt abgezogen werden. Über der Platte liegt 1 m² von 1,275 m². Bei umgekehrter Achse bleibt die Fläche gleich. Direkt am Plattenrand sind es 0,6375 m², vollständig außerhalb 0 m².

## Lokale Stimmen

Auf Windows x64 richtet `./Sprachausgabe.ps1` optional eSpeak NG neben der Debug-Anwendung ein. Für den Release-Build gilt `./Sprachausgabe.ps1 -Profil release`. Das Skript benötigt PowerShell, tar und zstd, bezieht fünf per SHA-256 geprüfte Pakete von MSYS2 und überschreibt keine bestehende Einrichtung. Die Anwendung lädt selbst nichts herunter. Die Ausgabe erfolgt über einen lokalen Prozess mit Text auf der Standardeingabe. Ohne das Paket verwendet sie nur eine passende installierte Windows-Stimme. Unter Linux wird eSpeak NG aus dem Suchpfad verwendet.

Mit `cargo test --locked --offline lokale_stimmen_als_wav -- --ignored --nocapture` die lokale Windows-Synthese ohne Lautsprecher prüfen. Der Test fordert WAV-Daten beider Sprachen an und vergleicht auch denselben Satz mit beiden Stimmen. Der Modelltest prüft den deutschen und italienischen Vorlesetext vor der Synthese. Das Mikrofon muss beim Vorlesen ausgeschaltet sein. Vor einer Weitergabe der optionalen Programme die Lizenzbedingungen der Pakete prüfen. Im Repository liegen nur die Einrichtung und Tests.

## Wandform am Hanghaus

Über [KIONOV-Sturzprobe.cmd](../../KIONOV-Sturzprobe.cmd) das synthetische Haus H1 öffnen. In der Wandbegleitung steht neben „Anschluss prüfen“ die Schaltfläche „Wandform“. Die obere Zeile zeigt die tatsächlichen Nettoflächen des gebundenen Bauteils. Die Angaben unter der Zeichnung beziehen sich auf die temporäre Variante. Die Zeichnung mit der Maus drehen. „Zurücksetzen“ stellt die unveränderte Geometrie her.

- Die Planrichtung läuft vom Achsanfang A zum Ende B. CAD misst die Hauptflächen der ersten und letzten Schicht entlang der realen Stoßkanten und zieht Öffnungen ab. Ein Sturz im Kern vergrößert die Seitenfläche nicht. Laibungsbekleidung, Rahmen, Plattenrand und Sockelstreifen gehören nicht zur Messung. Das Ergebnis ist eine geometrische Fläche, keine Abrechnungsregel für Putzarbeiten.
- Die Höhenänderungen an A und B definieren eine Gerade. Die Neigung verschiebt die Wand je Meter Höhe quer zur Achse. Bei positiven Werten erweitert sich jede Öffnung auf der rechten Wandseite in Richtung A bzw. B. Alle Öffnungen der Studie verwenden dasselbe Versatzpaar. Der kleinste vertikale Abstand zur Oberkante folgt aus den vier Laibungsecken jeder Öffnung.
- Beispiel für die Studie mit +700 mm an B, 80 mm/m Neigung und 100 bzw. 50 mm Erweiterung. Aus der 900 mm breiten Öffnung links werden rechts 1050 mm. Wenn die Öffnung den Kopf oder einen Stoß erreicht, sich umkehrt oder in ein Nachbarfeld ragt, nennt CAD die betroffene Öffnung. Ändert sich die verwendete Geometrie, wird die bisherige Studie geschlossen.
- „Wie groß ist die Nettofläche dieser Wand?“ oder „Qual è la superficie netta di questa parete?“ bezieht sich bei Sprache auf das zum Wortzeitpunkt gezeigte Bauteil. Bei Texteingabe gilt die gebundene Wand. Der lokale Befund bleibt auch bei geöffneter Studie am Modellstand. Nur bei gewählter [Befundrückgabe an GPT-Live](../UX-02/Modellarbeitsplatz.md#gpt-live-11-unter-windows) geht die Kurzantwort mit Maßen an die laufende Sprachsitzung. Sie enthält weder Wandnummer noch Geschoss.

**Grenze** Die Studie bleibt im Arbeitsspeicher. Sie ändert keine Bauteile, Schichten, Pläne, Mengenlisten oder Exportdateien. Ein Dach wird nicht automatisch geschnitten. Wände mit veränderlicher Dicke, gekrümmte Achsen und unabhängige Versätze pro Öffnung sind noch offen.

### Lokale Referenzfälle

Die [Geometrieprüfungen](../../src/schichten/wandform/tests.rs) vergleichen das Volumen mit einer unabhängigen Summe orientierter Tetraeder und beide Seiten mit den Dreiecksflächen. Die einzelnen Flächenvektoren der Hülle müssen sich aufheben. Das gilt auch bei umgekehrter Tür, Fensterbrüstung, zwei schrägen Laibungen und im 90°-Stoß mit einer Verschiebung um fünf Millionen Meter. Für den 6 m langen, 3 m hohen rechtwinkligen Wandzug mit 25 cm Dicke ergeben sich ohne Öffnung 18,375 m² links und 17,625 m² rechts.

Im H1-Fall liefert die [Prüfung über die Wandbegleitung](../../src/begleitung/gespraech/wandform/tests.rs) an Wand 9 mit 900 mm Türbreite netto rund 8,945 m² je Seite. Bei 1000 mm Türbreite sinkt der Wert um 0,210 m². Die gezielte Rücknahme stellt das Ausgangsprofil wieder her. Der Oberflächentest öffnet die Studie und setzt die geänderten Parameter per Klick zurück. Ein nachfolgender Türumbau verwirft den veralteten Vergleich. Der Test läuft über die Zeichenoberfläche in 1440 × 900, 1280 × 720 und 1024 × 620.

### Flächenfrage mit GPT-Live 1.1

Der gesonderte [Sprachtest](../../src/begleitung/gespraech/zeigen/versuch.rs) verwendet einen synthetisch gesprochenen deutschen Satz, eine simulierte Zeigerspur über der H1-Trennwand und die echte, kostenpflichtige API. Die Zeitzuordnung läuft lokal über denselben Sprachabgleich wie im Zeichendialog. Der Test prüft die Zuordnung zur Anfrage, die Kurzantwort ohne Projektkennung, den Empfang von Audiodaten mit ausreichendem Pegel und den Ausgabetext. Die Mikrofonumgebung, die akustische Wiedergabe und die Erkennungsquote in anderen Situationen sind offen.

Beim ersten protokollierten Versuch lieferte GPT-Live den korrekten Wert in Zahlwörtern. Die ursprüngliche Ziffernprüfung lehnte ihn ab. In einem weiteren Versuch stand „Netzfläche“ im Eingangstext. CAD gab keinen Befund zurück. Die [lokale Erkennung](../../src/begleitung/gespraech/auskunft.rs) behandelt diese Variante nur in der vollständigen gesprochenen Messfrage. Die Texteingabe und Änderungsbefehle bleiben unverändert. Separate Tests prüfen auch falsche Nachkommastellen, einen abweichenden ganzzahligen Anteil und den Unterschied zwischen einer Seite und der Summe.

Im erfolgreichen Lauf erkannte der Dienst „Wie groß ist die Nettofläche dieser Wand“ und übergab genau eine Aufgabe. Der lokale Zeitabgleich lieferte 2320 ms im extrahierten Sprachabschnitt. CAD meldete 8,94 Quadratmeter je Seite ohne Laibungen. Die gesprochene Antwort enthielt „acht Komma neun vier Quadratmeter ohne Laibungen“. Das Modell blieb gleich. Der Dienst meldete 11 Sekunden für diesen Lauf und 32 Sekunden für den ersten protokollierten Versuch. Für die abgebrochene Messung und einen Start ohne auswertbares Abschlussprotokoll liegt kein gesicherter Verbrauch vor. Die neue italienische Messfrage wurde lokal getestet.

### Prüfläufe am 15. Dezember 2026

Der Quellstand `422f2f9` bestand unter Windows in Debug und Release jeweils 1090 Tests im Rust-Workspace, davon 976 in CAD, 46 im Aufmaßkern, 18 im Bildkern und 50 im Geometriekern. 40 gesonderte Prüfungen waren im Standardlauf ausgenommen. Der zusätzliche Lauf mit dem Filter `wandform_` und `--include-ignored --test-threads=1` bestand alle sechs Prüfungen einschließlich des kostenpflichtigen deutschen GPT-Live-Tests. Der Windows-Einstieg über `KIONOV-Sturzprobe.cmd` startete das reagierende Fenster von KIONOV.plan 0.9.9 mit `--raumentwurf --geteilt --sturz`. Die Klicks wurden über egui geprüft. Eine Sichtprüfung des nativen Fensters und ein Versuch mit realem Mikrofon stehen aus.
