# ENT-01 · Vom ersten Strich zum bearbeitbaren Gebäude

Unter Windows öffnet [KIONOV-Entwurf.cmd](../../KIONOV-Entwurf.cmd) den letzten lokalen Build. Nach einem Branchwechsel zuerst neu bauen. Alternativ im Startfenster **Gebäude entwerfen** wählen. Im geöffneten Projekt ist der Entwurf über **Strg+K → Gebäude entwerfen** erreichbar. Für eine Übernahme ein leeres Blatt verwenden. Der direkte Start im Ordner Plan-Rust ist `cargo run --locked -- --entwurf`.

Der interaktive Einstieg `--entwurf` ist vom früheren automatischen Gruppenversuch getrennt. Nur für dessen Bildschirmaufnahmen steht `--entwurf-bilder` zur Verfügung. Der separate Versuch mit KI verwendet weiterhin `--entwurf-ki`.

## Entwerfen auf dem vermessenen Hang

Unter **Gebäude entwerfen → Hanggrundstück · Vermessung** auf **Hanghaus · Messung laden** klicken. Die 25 Messpunkte stammen aus [Bestand](../LAND-01/Bestand.csv). [H1-Kontrollen](H1-Kontrollen.csv) enthält vier unabhängige Höhenpunkte und vier Sollpositionen für die Lage. Eigene Dateien können im selben Format mit **Gelände und Kontrollen laden** nacheinander ausgewählt werden. Die Punkte liegen in lokalen Metern mit X nach Osten und Y nach Süden. Die Dateien müssen denselben Höhenbezug haben.

Die Kontrolldatei verwendet zwei Satzarten in lokalen Metern.

- `K;ID;X;Y;Z` vergleicht eine unabhängige Höhe mit der interpolierten Geländeoberfläche. Mindestens zwei eigene Punkte außerhalb der bereits verwendeten Messpunkte angeben.
- `L;ID;X;Y` gibt die Sollposition eines vorhandenen Messpunkts an. Mindestens drei unterschiedliche Festpunkte wählen, die ein Dreieck mit gleicher Orientierung in beiden Datensätzen bilden. Für jede Kennung zählt der Abstand in der Ebene. Bei einer älteren Datei ohne Lagepunkte bleibt der Entwurf möglich und der Dialog zeigt **Lage ungeprüft**.

Der größte Lagefehler und die größte absolute Höhenabweichung müssen jeweils innerhalb der eingestellten Toleranz liegen. 20 mm sind ein Beispielwert. Bei einer Überschreitung ist die Modellübernahme gesperrt. Es erfolgt keine Koordinatentransformation. Die Herkunft und Unabhängigkeit der Referenzmessungen muss das Planungsteam prüfen. Für eigene Aufnahmen ist der Mittelwert der Messhöhen lediglich ein erster Vorschlag für die EG-Höhe. Im Beispiel beträgt die Höhe 640 m.

Mit **Lokal entwerfen** das Raumprogramm auswerten. Alternativ unter **Handskizze → Varianten und KI-Agent** eine kontrastreiche rechteckige Handskizze laden, den Umriss lokal erkennen, die Außenkontur fixieren und die Räume lokal einteilen. In der Vorschau **Gelände an den Gebäudeecken** öffnen. Eine negative Differenz bedeutet, dass das Gelände dort höher als der fertige Fußboden liegt. Höhen und Versatz lassen sich ändern. Unter **Wandstärken** die Außen- und Innenwände der ausgewählten Variante einstellen.

**Ins Modell übernehmen** überträgt das Grundstück mit den originalen Geländepunkten, das Erdgeschoss und die Bodenplatte gemeinsam in die 3D-Ansicht. Strg+Z nimmt die Übernahme zurück. Die Kontrolldatei und eingestellte Toleranz gehören zum Importdialog und werden nicht als Gutachten im Modell abgelegt. Die Arbeitsweise ersetzt weder die Planung der Gründung noch die Berechnung des Aushubs.

### Varianten mit dem KI-Agenten und von Hand

Im Textentwurf oder bei einem fixierten rechteckigen Skizzenumriss **Variantenplanung** öffnen. Unter **KI-Agent · Varianten aus Text** gehen nur der angezeigte Text und die Fachanweisung an das gewählte, getestete KI-Modell. Die Vorschau der Übertragung zeigt den vollständigen Auftrag. Keine vertraulichen Angaben in den Text aufnehmen. Grundstück, Höhen und Bild werden bei diesem Befehl nicht automatisch mitgesendet.

> Voglio un soggiorno di 24 m², una cucina di 12 m², una camera da letto di 16 m² e un bagno di 8 m². Ingresso a ovest. Riduci al minimo il dislivello tra ingresso e terreno.

Der KI-Agent übersetzt den Wunsch in ein deutsches Raumprogramm und ein Ziel. Ein ausdrücklich genanntes Ziel hat Vorrang vor der Auswahl im Dialog. Das interpretierte Programm lässt sich direkt bearbeiten. Der ursprüngliche Text ist nach erfolgreicher Auswertung bis zur Bearbeitung aufklappbar. Wenn die Auswertung scheitert, bleiben Eingabe und bisherige Variante erhalten.

Für denselben Versuch ohne Konto **Wohnen 24 m², Küche 12 m², Schlafen 16 m², Bad 8 m², Eingang West** eingeben, **Eingang am Gelände** wählen und **Varianten lokal berechnen** drücken. Das ersetzt die bisherigen Vorschauen. Das aktive Projekt bleibt bis zur Übernahme unverändert. **Ins Modell übernehmen** überträgt die ausgewählte Variante als rücknehmbaren Schritt.

Die gewünschte Eingangsseite hat Vorrang. **Wenig Flurfläche** vergleicht die ermittelte Flurfläche. **Sollflächen treffen** minimiert die Summe der absoluten Abweichungen für Räume mit Zielwert. **Eingang am Gelände** benötigt eine Vermessung mit Lagekontrolle. **Automatisch** verwendet bei kontrollierter Vermessung die Geländewertung, sonst die bisherige Grundrisssuche. Wenn unter den angezeigten Varianten eine andere Eingangsseite näher am Gelände liegt, lässt sich diese direkt zum Vergleich öffnen. Zuwegung und Barrierefreiheit sind gesondert zu prüfen.

### Eingänge auf der Hangseite vergleichen

Bei geprüfter Lage und Höhe sucht der lokale Entwurf in bis zu acht Grundrissen mit zwei Flurtypen und vier Orientierungen. Zuerst zählt die ausdrücklich gewünschte Eingangsseite, dann der kleinste maximale Höhenunterschied an den Außentüren in gerundeten Millimetern. Bei Gleichstand entscheidet die bisherige Grundrissbewertung. Bis zu drei gültige Varianten stehen zur Auswahl. Die Suche optimiert weder die gesamte Erschließung noch den Aushub.

**Flächenvergleich** zeigt unter **Max. |Δ|** den größten absoluten Abstand zwischen OK EG und Gelände. **Eingang am Hang** zeigt Minimum und Maximum über die gesamte Außenkante sowie die Werte an den Pfosten und die Geländehöhe in der Mitte. Die Auswertung gilt auch bei manueller Korrektur oder einem Entwurf aus einer Skizze oder vom KI-Agenten. Die Höhenberechnung bleibt lokal. Fehlt ein Geländewert oder eine Außentür, bleibt der Vergleichswert offen. Ohne Lagekontrolle bleibt die Grundrissreihenfolge unverändert.

Der Vorschlag **OK EG auf … m setzen** verwendet die Mitte zwischen der höchsten und tiefsten der ausgewerteten Geländehöhen. Er erscheint bei geprüfter Lage und einer Verbesserung auf ganze Millimeter. Die Wahl verschiebt den Höhenbezug für den gesamten Entwurf. Nach Änderungen von Lage oder Höhe werden die Vergleichswerte neu berechnet. Die Buchstaben der Varianten bleiben dabei erhalten. Podest, Türschwelle, Gefälle der Zuwegung und Entwässerung müssen separat geplant werden.

Nach der Übernahme lässt sich der Grundriss über [Haus aufbauen](Mehrgeschossig.md) um Keller, Obergeschoss und Satteldach erweitern.

## Bogenfassade vergleichen

Im Entwurf die Fixierung der Außenkontur lösen. Unter **Bogenfassade als Variante** die Wandnummer anhand der angezeigten Anfangs- und Endkoordinaten wählen. Die Stichhöhe ist der senkrechte Abstand von der Mitte der ursprünglichen Wandachse zum Kreisbogen. Für den ersten Versuch Wand 1, 0,80 m Stich und maximal zehn Segmente wählen. **Neue Variante prüfen** legt eine zusätzliche Variante an. Die vorherige bleibt zum Vergleich erhalten.

Das Werkzeug teilt die Länge der Ausgangsachse in gleiche Teile und legt ihre Zwischenpunkte auf den Kreisbogen. Innerhalb der Öffnungen und eines beidseitigen Randstreifens von einer halben Wandstärke entfallen Knicke. Die tatsächliche größte Abweichung vom Kreis wird angegeben. Die Bogenform kann deshalb bei großen Fenstern deutlich vom Zielradius abweichen. Die Öffnungen behalten ihre Breite und werden den neuen Wandstücken zugeordnet. Innenwandenden werden entlang ihrer bisherigen Achse verlängert. Vor der Übernahme Raumflächen und Fensterseiten prüfen.

Nach der Übernahme sind die einzelnen Wandstücke im CAD editierbar. Der Bogen ist noch keine durchgehend parametrische Wandfamilie. Die Außenwand wird gemeinsam mit der Bodenplatte neu erzeugt. Eine erneute Bearbeitung der ursprünglichen Stichhöhe nach dem Speichern ist noch offen.

## Lokale Spracheingabe

**Raumwünsche diktieren** startet die kurze lokale Aufnahme. Der erkannte Text lässt sich berichtigen, verwerfen, ergänzen oder als neuer Auftrag einsetzen. Bei **Ergebnis verwerfen** endet die bereits gestartete Aufnahme regulär. Die Anwendung ignoriert das Resultat. Ein Diktat löst keine Übermittlung an den KI-Agenten aus. Whisper benötigt die lokalen Bibliotheken und das Sprachmodell. Ohne diese Komponenten bleibt die Texteingabe verfügbar.

## Freitext mit dem lokalen Agenten auswerten

Unter **Handskizze → Varianten und KI-Agent → Bild wählen** die [synthetische H1-Skizze](H1-Skizze.png) laden. Als Achsbreite 12 m eingeben. Nach **Umriss lokal erkennen** die Außenkontur fixieren. Einen Wunsch eingeben oder den Text aus dem Diktat übernehmen. Zum Beispiel „Ich möchte im Süden einen Wohnbereich mit dreißig Quadratmetern. Gleich daneben die Küche mit 13 Quadratmetern. Wir brauchen zwei Schlafzimmer zu je 14 Quadratmetern und ein Bad mit 7 Quadratmetern. Der Eingang soll im Westen sein.“

**Lokale KI · Raumprogramm erstellen** sendet ausschließlich den eingegebenen Text mit den Formatregeln an den lokalen Modelldienst. Auf dem Testrechner arbeitet Qwen mit llama.cpp. Bei einem eigenen lokalen Dienst dessen Datenschutzkonfiguration prüfen. Die KI schlägt Räume, Flächen, Seiten und Nachbarschaften vor. Rust prüft die erlaubten Angaben und bereitet daraus den bearbeitbaren Auftrag vor. Fehlende Wünsche ergänzen und falsche Werte direkt korrigieren. **Auftrag ersetzen** übernimmt diesen Text. **Vorschlag verwerfen** lässt die bisherige Eingabe stehen. **Räume lokal einteilen** berechnet anschließend die Grundrissvarianten. Ohne Sprachmodell kann man das Raumprogramm direkt eingeben.

Der Test mit echter lokaler Inferenz wird in einer eigenen PowerShell-Sitzung im Ordner Plan-Rust aktiviert. Er benötigt den eingerichteten lokalen Modelldienst. Der normale Testlauf kommt ohne Sprachmodell aus.

```powershell
$env:KIONOV_ENTWURF_LIVE = "1"
try {
    cargo test --locked --offline -p kionov-plan -- entwurf_hanghaus_skizze_raumprogramm_und_kontrolle --nocapture
} finally {
    Remove-Item Env:KIONOV_ENTWURF_LIVE
}
```

## Erster Durchlauf ohne Konto

1. **Textentwurf** wählen. Das Beispiel mit 12 × 9 m beibehalten. Die Maßfelder geben die Abstände der Außenwandachsen an.
2. Optional unter **Grundstück · Kataster / OSM** die [synthetische Parzelle](Grundstueck.json) über **Kataster in Metern** laden. Die Lage wird am umschließenden Rechteck zentriert. X verschiebt nach rechts, Y nach unten.
3. **Lokal entwerfen** anklicken. Oben zwischen A, B und C wechseln. **Flächenvergleich** zeigt die Varianten nebeneinander. Ein weiterer Klick führt zurück zum Grundriss.
4. Über **Raumnamen und Höhe** die gewählte Variante nacharbeiten. Die anderen Varianten bleiben erhalten. Die erweiterte Geometriekorrektur zeigt die zugrunde liegenden Werte. Bei Öffnungen bedeuten die drei Zahlen Wandnummer, Abstand der Mitte vom Anfang der Wand und Breite. Alle Maße sind Meter.
5. Mit **Ins Modell übernehmen** die geprüfte Variante gemeinsam einfügen. In 3D die Höhe prüfen. Im Raumbuch stehen die erkannten Sollflächen. Mit Strg+Z den gesamten Schritt zurücknehmen. Die übrigen Vorschauen werden beim Übernehmen verworfen.

## Mit einem Raumprogramm arbeiten

> Wohnen 30 m² Süd, Küche 13 m² neben Wohnen, zwei Schlafzimmer je 14 m², Bad 7 m², Eingang West

Die lokale Suche liest eine Liste von zwei bis acht Räumen. Sie kennt Wohnen, Küche, Schlafen, Kinderzimmer, Büro, Bad, Gästezimmer, Atelier, Technik, Essen und WC. Für Dezimalwerte funktionieren etwa „13,5 m²“ und „13.5 qm“. „Neben“ bedeutet eine gemeinsame Wand von mehr als 10 cm Länge. Dafür beide Räume einzeln aufführen. Bei mehreren Schlafzimmern genügt ein passender Nachbar. Nord liegt in der Vorschau oben. Die Eingangsseite und die gewünschte Fensterseite können Nord, Ost, Süd oder West sein. Nicht erkannte Begriffe können übergangen werden. Die Raumliste vor der Übernahme abgleichen.

Für eine rechteckige Hülle mit 6–50 m Achsbreite und 6–40 m Achstiefe prüft der lokale Entwurf vier Drehungen, verschiedene Raumverteilungen sowie Mittel- und Seitenflur. Er gewichtet Ausrichtung, Nachbarschaft, Raumproportionen und Flächen. Bis zu drei unterschiedliche Vorschläge werden im CAD-Modell aufgebaut. Ein enger Zuschnitt kann die Auswahl einschränken. Geänderte Eingaben erzeugen beim nächsten Entwurf neue Varianten.

**Flächenvergleich lesen** · Die Innenfläche stammt aus dem erzeugten Raum. Δ entspricht Ist minus Soll in m². Bei mehr als 10 % Abweichung erscheint ein Hinweis. Gesamt enthält den Flur. Der Fensteranteil setzt die Fläche der Außenfensteröffnungen zur Bodenfläche ins Verhältnis. Für eine Tageslichtberechnung fehlen unter anderem Rahmen, Verschattung und Umgebung. Die Türprüfung sucht eine Verbindung nach draußen. Sie prüft weder Bewegungsflächen noch Fluchtweganforderungen. Diese Auswertung läuft auch bei korrigierter Geometrie und bei KI-Vorschlägen. Sollwerte werden anhand gleicher Raumnamen zugeordnet. Bei unlesbarem Raumprogramm bleiben die geometrischen Prüfungen möglich.

## Skizze und Bestandsplan

Die [Handskizze für ein einzelnes Zimmer oder ein ganzes Haus](../ENT-03/Skizzen.md) ist direkt unter **Datei → Handskizze** erreichbar. In diesem Arbeitsbereich lassen sich ein Blatt entzerren, Wände und Öffnungen korrigieren, Maße abgleichen und Räume auch in einem abgewinkelten Grundriss aufteilen. Die Vorschau zeigt die tatsächlichen Innenflächen. Beim Übernehmen bleiben die Bauteile im Projekt einzeln bearbeitbar. Die Bildvorlage lässt sich im Projektbaum ausblenden.

### Varianten aus einem Raumprogramm

Der folgende Weg beschreibt **Handskizze → Varianten und KI-Agent** und den Modus **Bestandsplan** des Entwurfsstudios. Für die Beispiele mit H1 diesen Weg wählen.

Ein eng zugeschnittenes, gerade ausgerichtetes JPEG oder PNG auswählen. Die tatsächliche Breite zwischen den äußersten Wandachsen als Kontrollmaß angeben. Das Bild wird auf dem Gerät auf höchstens 1440 Pixel Kantenlänge verkleinert und als Graustufenbild neu kodiert.

Im Modus **Handskizze** kann die lokale Erkennung eine rechteckige Hülle aus dunklen Linien vorbereiten. **Außenkontur fixieren** wählen, die Räume beschreiben und **Räume lokal einteilen** oder einen KI-Auftrag prüfen. Die lokale Einteilung ist für eine leere rechteckige Hülle gedacht.

Im Modus **Bestandsplan** sucht der lokale Pfad zusätzlich nach geraden Innenachsen. Die Kalibrierung ist bei perspektivisch verzerrten Fotos unzuverlässig. Kontrolliere die Tiefe mit einem zweiten unabhängigen Maß. Öffnungen und verdeckte Bauteile werden lokal nicht ergänzt. Maßlinien, Doppellinien und Beschriftungen können als Wand fehlinterpretiert werden.

## KI-Agent

Unter **KI und Konto** bei ChatGPT anmelden, das für den Entwurf vorgesehene Modell auswählen und den Testauftrag abschließen. Erst **KI-Auftrag prüfen** zeigt das Zielkonto, die Fachanweisung und die tatsächlich vorgesehenen Daten. **An den KI-Agenten senden** überträgt den Auftrag. **Nicht senden** verwirft die Freigabe. Ein Abbruch nach dem Senden kann bereits übertragene Daten nicht zurückholen.

Bei Textaufträgen wird kein Bild versendet. Im Bildmodus wird die gesamte angezeigte Graustufenfassung übertragen. Persönliche Angaben und Planköpfe vorher entfernen. Bei geladenem Grundstück enthält die Anfrage die lokale Kontur und den Versatz. Die Antwort muss als prüfbare Geometrie vorliegen. Eine fixierte Kontur wird bei Änderung abgelehnt. Die Geometrie wird erst nach gesonderter Übernahme zum Projekt.

## Grenzen der Varianten aus dem Raumprogramm

- Eine eingeschossige Variante mit Bodenplatte, Wänden, Öffnungen und Raumnamen. Innenwände 12 cm, außen 30 cm. Die Dicken, Höhen und Öffnungsmaße sind vorläufige Annahmen. Dach, Treppe und Fachplanung bleiben separate Schritte.
- Eine geschlossene Parzelle ohne Innenringe mit höchstens 64 Eckpunkten. Für Katasterdaten Koordinatenpaare in ebenen Metern mit X Ost und Y Nord verwenden. Im geografischen Import gelten GeoJSON mit Länge und Breite in WGS84 oder ein einzelner geschlossener Overpass-Weg mit eingebetteter Geometrie. Die lokale Näherung ersetzt keine Vermessung. Die originäre Georeferenz wird nicht gespeichert. Das Gelände wird auf Höhe null angelegt.
- OSM dient zur Orientierung. Für OSM-Daten gelten die [Hinweise zu © OpenStreetMap-Mitwirkenden](https://www.openstreetmap.org/copyright). Es gibt keinen automatischen Kartenabruf.
- Skizzen, Fotos und Aufgaben bleiben in dieser Stufe temporäre Eingaben. Im Projekt werden die übernommenen Bauteile, die Raumeinträge und gegebenenfalls das lokale Gelände gespeichert.
- Für Entzerrung und Maßketten den direkten Weg über **Datei → Handskizze** nutzen. Die Aufnahme realer Räume per Foto, Video oder Laserscan erfolgt in KIONOV.survey. Für eine reale Planung ist eine fachliche Prüfung erforderlich.

## Fenster über Gelände

Unter „Hanggrundstück · Vermessung“ die Hanghaus-Messung laden. In der Variantenplanung „Fenster über Gelände“ wählen und „Varianten lokal berechnen“ drücken. Eine geprüfte Lage und vollständige Messabdeckung der Außenfenster sind erforderlich. Als freier Auftrag für den KI-Agenten eignet sich beispielsweise „Plane Wohnen, Küche, Bad und zwei Schlafzimmer mit Eingang West. Halte die Unterkanten der Fenster möglichst weit über dem Bestandsgelände.“

Für jedes Fenster wird die Unterkante der Öffnung aus OK EG und Brüstung ermittelt. Die Geländehöhe an der Wandaußenseite wird davon abgezogen. „Fenster min.“ im Vergleich zeigt den ungünstigsten Abstand aller Fenster. Unter der aufklappbaren Zusammenfassung stehen die Einzelwerte je Fenster mit Nummer und Himmelsrichtung. Ein negativer Abstand bedeutet, dass das Gelände an mindestens einer Stelle über die Öffnungsunterkante reicht.

Die gewünschte Eingangsseite zählt zuerst. Danach gewinnt der größte Mindestabstand in gerundeten Millimetern, bei Gleichstand der kleinste maximale Höhenunterschied an den Außentüren. Das Ziel vergleicht vorhandene Grundrissvarianten. Brüstungshöhen, EG-Bezug und Gelände bleiben dabei unverändert. Nach manuellen Änderungen der Höhen oder Lage werden die Werte aktualisiert. Für eine neue Rangfolge die Varianten erneut berechnen.

An Türen und Fenstern wird jede Strecke mit den Dreiecken des Messnetzes geschnitten. Auf jedem Abschnitt verläuft die Geländehöhe linear. Deshalb genügen die Abschnittsenden zur Bestimmung der Extremwerte. Bei einer Lücke im Messnetz bleibt die Auswertung offen. Die Ergebnisse beziehen sich auf das interpolierte Bestandsgelände. Sie sagen nichts über eine spätere Geländemodellierung, Lichtschächte, Abdichtung oder Barrierefreiheit aus.

## Fester Mindestabstand

Die Hanghaus-Vermessung mit Lagekontrollen laden und im Raumprogramm zum Beispiel „, Geländeabstand 95 cm“ ergänzen. Für den KI-Agenten ist auch „Finestre almeno 95 cm sopra il terreno“ möglich. Übermittelt wird beim Textauftrag das Raumprogramm. Den Vergleich mit den Messpunkten erledigt CAD lokal. Stimmen der erkannte Zahlenwert und die Antwort vom KI-Agenten nicht überein, bleibt die Übernahme des Auftrags gesperrt.

Bei der Erzeugung jeder Variante prüft CAD die gesamte Außenkante jedes Außenfensters. Nur bei zu geringem Abstand hebt CAD die Brüstung auf den nächsten ausreichenden Millimeter an. Ein ausreichend hoch liegendes Fenster bleibt unverändert. Die Fensterhöhe bleibt in beiden Fällen gleich. Bei vorgegebener Brüstung, zu niedriger Wand oder fehlender Messabdeckung kann eine Variante ausscheiden. Die gewählte Rangfolge gilt für die verbleibenden Varianten. Bei manuellen Korrekturen und Lageänderungen prüft CAD das Maß erneut, ohne das Fenster selbsttätig zu verschieben.

`terrain_window_variants_raise_only_where_needed` prüft die Fenster auf dem synthetischen Hang H1 mit der analytischen Geländeebene und 640,12 m EG-Bezug. Der Test kontrolliert zusätzlich die übernommenen Öffnungen im Gebäudemodell und die Rücknahme. `terrain_window_rejects_fixed_sill_and_missing_survey` prüft widersprüchliche Vorgaben und den fehlenden Höhenbezug.

## Trennwand zwischen zwei Räumen

Mit [KIONOV-Raumentwurf.cmd](../../KIONOV-Raumentwurf.cmd) öffnest du das synthetische Wohnhaus H1. CAD erzeugt aus dem [Raumprogramm](../../src/entwurf/varianten.rs) eine Variante für 12 × 9 m und verwendet dafür die [Geländepunkte](../LAND-01/Bestand.csv) und [Lagekontrollen](H1-Kontrollen.csv). Der Startfall enthält Keller, EG, OG und Dach. Der Entwurf ersetzt keine Ausführungsplanung. Beispielsweise ist die Treppe noch zu planen.

> Wohnen 30 m² Süd, Küche 13 m² neben Wohnen, zwei Schlafzimmer je 14 m², Bad 7 m², Eingang West

Die erste Ansicht zeigt EG und OG nebeneinander. Das Mikrofon ist aus. Du kannst im OG zeichnen und die folgende Eingabe mit „Senden“ lokal ausführen. Wenn der Text nicht ganz ins Feld passt, halte den Mauszeiger darüber. „Lokal #9 zurück“ nimmt gezielt diesen Schritt zurück.

> Mach aus der Wand zwischen Küche und Wohnen im EG eine tragende Innenwand mit 25 cm Ziegel und Tür mittig 90 cm und prüfe den Anschluss an die Decke

Auf Italienisch funktioniert der Auftrag mit den übersetzten Raumnamen des H1-Beispiels.

> Trasforma la parete tra cucina e soggiorno al piano terra in una parete interna portante in laterizio da 25 cm e porta centrale da 90 cm e verifica il raccordo della parete

Für die [Sprachsteuerung](../UX-02/Modellarbeitsplatz.md#gpt-live-11-unter-windows) kannst du das Beispiel aus dem Eingabefeld löschen und selbst sprechen. „Audio an OpenAI · API“ und „GPT-Live 1.1 · kostenpflichtig“ starten die laufende Übertragung des Mikrofontons einschließlich gesprochener Raumnamen und Pausen. „CAD-Befunde an GPT-Live“ ist eine eigene Option vor Sitzungsbeginn. Die Auswahl der CAD-Bearbeitung über lokale Befehle oder den KI-Agenten ist unabhängig davon. Die lokale Raumsuche übergibt den verbleibenden Änderungsauftrag an die Bearbeitung. Der Raumplan wird dafür nicht hochgeladen.

### Was CAD vor der Änderung prüft

Beide Räume müssen auf demselben Geschoss eindeutig verknüpft sein. Die Wandachse muss auf beiden Raumgrenzen vollständig und in umgekehrter Richtung liegen. Eine Wand, die nur teilweise an beide Räume grenzt, wird nicht automatisch geteilt. Bei fehlender oder mehrdeutiger Zuordnung hält CAD die Warteschlange an. Das gilt auch, wenn sich die Zuordnung während der Bearbeitung geändert hat. Ein pausierter Auftrag lässt sich mit beiden Raumnamen bearbeiten. Beim Fortsetzen prüft CAD das Ziel erneut.

### Prüfung am 15. Dezember 2026

Die [Rust-Tests](../../src/begleitung/gespraech/raumbezug/tests.rs) haben die Wand zwischen R 06 Küche und R 05 Wohnen auf Deutsch und Italienisch ermittelt. Beide Wege lieferten für Wand 9 einen Kern von 250 mm, insgesamt 280 mm, eine mittige Türöffnung mit 900 mm und einen bündigen Anschluss an die Decke. Alle sechs Raumstempel blieben verknüpft. Nach Speichern und Wiederöffnen der temporären `.kplan`-Datei identifizierte CAD wieder dieselbe Wand über beide Räume. In der laufenden Sitzung stellte die gezielte Rücknahme den EG-Grundriss wieder her. Zeichnung, Auswahl und Zeichenanker im OG blieben erhalten. Die Bedienprobe betätigte „Senden“ über egui bei 1440 × 900, 1280 × 720 und 1024 × 620.

Der separat ausgeführte Test `room_design_astra_voice` verwendete einen synthetisch gesprochenen deutschen Satz, die echte GPT-Live-1.1-API und zwei parallele Astra-Aufrufe für Planung und Kontrolle. Der Sprachdienst meldete 21 Sekunden Sitzungsdauer. Während der Bearbeitung wurde im OG weitergezeichnet. Das Ergebnis enthielt die tragende Planungsabsicht auf der Rohdecke und einen noch zu bemessenden Sturzbereich von 1200 × 200 mm. Die Tragfähigkeit ist ungeprüft. Der Test prüfte weder die Akustik im Büro noch das reale Mikrofon.

Am 15. Dezember 2026 bestanden mit dem Quellstand `762bc3b` in Debug und Release jeweils 1.077 Tests unter Windows. Davon entfielen 963 auf CAD, 46 auf Aufmaß, 18 auf Bildverarbeitung und 50 auf Geometrie. In beiden Standardläufen waren 36 Tests ausgenommen, darunter der oben separat ausgeführte Sprachtest. Der lokale Start über `KIONOV-Raumentwurf.cmd` öffnete KIONOV.plan 0.9.9 mit `--raumentwurf --geteilt`. Windows meldete ein reagierendes Fenster. Die Klickprüfung lief automatisiert in egui. Eine visuelle Prüfung am Monitor und ein Gespräch über das reale Mikrofon stehen aus.

## Türbreite im Gespräch korrigieren

Öffne den [Raumentwurf](../../KIONOV-Raumentwurf.cmd) und führe den vorbereiteten Wandauftrag aus. Zeichne im OG weiter. Die Trennwand im EG bleibt das Ziel des Gesprächs. Die folgenden Beispiele beziehen sich auf das Rohbaumaß der Türöffnung.

| Auftrag | Antwort oder Änderung |
|---|---|
| „Mach die Tür breiter.“ | CAD nennt die vorhandenen 900 mm und fragt nach der Zielbreite. |
| „Um zehn Zentimeter.“ | Die Öffnung wächst beidseitig um je 50 mm auf 1000 mm. |
| „Letzten KI-Schritt zurück.“ | Die vorherige 900-mm-Öffnung ist wiederhergestellt. |
| „Allarga la porta.“ und „Di dieci centimetri.“ | Die gleiche Änderung in zwei italienischen Sätzen. |
| „Mach die Tür 0,95 m breit.“ | CAD setzt das absolute Maß auf 950 mm. |

Du kannst den Auftrag eintippen oder sprechen. Für die gesprochene Rückfrage von GPT-Live musst du vor dem Sitzungsstart „CAD-Befunde an GPT-Live“ einschalten. Das übermittelt die aktuelle Öffnungsbreite. Im lokalen Dialog lässt sich der Maßwechsel auch ohne externes Modell ausführen.

Die Rückfrage gilt für die gebundene Tür oder die einzige Tür der gebundenen Wand. Antworte innerhalb einer Minute mit einer Einheit. „Doch nicht“ oder „Lascia stare“ bricht die Rückfrage ab. Der direkte Bereich reicht von 500 bis 2400 mm. Bei einem geänderten Ziel, widersprüchlicher Richtung oder einer Kollision mit einer anderen Öffnung darf CAD keine Breite übernehmen. Der Sturzbereich ist ein Entwurf, seine Tragfähigkeit bleibt ungeprüft.

Die [Tests](../../src/begleitung/gespraech/breite/tests.rs) verwenden das generierte H1-Haus. Die Öffnung behält Kennung, Mittelpunkt und Anschlag. Die Sturzlänge wächst von 1200 auf 1300 mm. Die gezielte Rücknahme erhält Zeichnung, Auswahl und Zeichenanker im OG. Im Test mit zwei simulierten Astra-Antworten trifft die Kontrolle zuerst ein. Der Folgeauftrag wartet auf die Planung und verwendet danach die neue Tür.

### Live-Prüfung mit Rückfrage am 15. Dezember 2026

Im ersten deutschen Versuch erkannte GPT-Live zwar „Mach die Tür breiter“, übergab den Satz aber nicht an CAD. Es erfolgte keine Änderung. Die [Sitzungsanweisung](../../src/konto/gpt_live.rs) beschreibt jetzt gemäß der [OpenAI-Anleitung](https://developers.openai.com/api/docs/guides/live-prompting) die zwei Übergaben einzeln. CAD ermittelt das Ausgangsmaß. Nach seiner Rückfrage übergibt GPT-Live auch kurze Maßantworten. Eine bloße Transkription löst weiterhin keine Änderung aus.

Die separaten API-Tests `door_width_live_dialog` und `door_width_live_dialog_it` nutzten je eine durchgehende GPT-Live-1.1-Verbindung mit synthetischer Stimme und freigegebenen CAD-Befunden. Die Eingabe des zweiten Satzes erfolgte erst nach dem Empfang von Audiodaten mit ausreichendem Pegel und der Rückfrage im Ausgabetext. Der Dienst meldete 28 Sekunden im deutschen und 27 Sekunden im italienischen Lauf. Die frühere Sitzung ohne Übergabe dauerte 49 Sekunden. Es waren kostenpflichtige API-Sitzungen. Der Test hat keinen Kontostand ausgelesen.

In beiden erfolgreichen Läufen wurden zwei getrennte Aufträge erkannt. Die Tür blieb bis zur Maßantwort unverändert. Im zurückgelieferten Sprachausgabetext standen die 900 mm in der Rückfrage und die 1000 mm im Ergebnis, einschließlich der offenen Tragfähigkeitsprüfung. CAD nahm anschließend nur die Breitenänderung zurück. Der Test wertete Audiodaten und Ausgabetext aus. Die reale Mikrofon- und Lautsprecherumgebung und die Zuverlässigkeit bei anderen Formulierungen bleiben offen. Die Maßberechnung lief lokal. Der kombinierte Test mit wartenden Astra-Aufträgen verwendet simulierte Modellantworten.

Mit dem Quellstand `92d84f3` vom 15. Dezember 2026 bestanden unter Windows in Debug und Release jeweils 1.080 Tests, davon 966 für CAD, 46 für Aufmaß, 18 für Bildverarbeitung und 50 für Geometrie. 38 Tests waren pro Standardlauf ausgenommen, darunter die beiden separat ausgeführten Sprachproben. Nach einem Stapelüberlauf im ersten Testaufbau legt die Prüfroutine ihr großes Planobjekt auf dem Heap ab. Die vollständigen Läufe bestanden mit den normalen Rust-Einstellungen. Der lokale Einstieg über `KIONOV-Raumentwurf.cmd` startete ein reagierendes Fenster von KIONOV.plan 0.9.9 mit EG und OG im geteilten Arbeitsbereich (`--raumentwurf --geteilt`). Das bisherige Fenster blieb beim Start geöffnet. Das Mikrofon wurde beim Start nicht aktiviert.

## Leitung neben dem Türsturz

Starte [KIONOV-Sturzprobe.cmd](../../KIONOV-Sturzprobe.cmd). Der Einstieg verwendet den generierten H1-Grundriss mit der 25-cm-Ziegelwand zwischen Küche und Wohnen. Die mittige Türöffnung ist 900 mm breit. Eine synthetische Elektroleitung quert die Wand auf 2,20 m Höhe. Ihr Abstand zur Türmitte beträgt 655 mm. Der Fall prüft die Geometrie im Modell. Die Position und der Leitungsquerschnitt sind keine Auslegungsempfehlung.

1. Wähle **Senden**. Die vorbereitete Änderung verbreitert die Tür auf 1000 mm. Die Wandansicht markiert den Konflikt am nun 1300 mm langen Sturzbereich.
2. Wähle **Umlegen + Durchbruch anfragen**. Du kannst im OG weiterzeichnen. Der Suchlauf hält beide Anschlüsse fest und prüft seitliche Wege in beiden Richtungen. Er ändert nur den Leitungsverlauf und legt die Anfrage an. Die Wand bleibt vollständig erhalten. Ein weißes Kreuz markiert den Platz der Anfrage in der Wandansicht.
3. Frage „Welche Maße hat der Durchbruch?“ oder „Ist der Durchbruch freigegeben?“. „Zeig mir den Durchbruch“ öffnet die zugehörige Ansicht. Der Ausschnitt muss fachlich geprüft werden. CAD erteilt keine Freigabe.
4. Mit „Umleitung zurück“ stellst du die ursprüngliche Leitung wieder her und entfernst die Anfrage. Der Konflikt am breiten Sturz erscheint wieder. „Letzten KI-Schritt zurück“ stellt anschließend die 900-mm-Tür wieder her.

Für die Sprachprobe kannst du den vorbereiteten Text vor Schritt 1 löschen und in einem Satz sprechen.

> Mach die Tür zehn Zentimeter breiter und verlege die Leitung neben den Sturz.

> Allarga la porta di dieci centimetri e sposta la linea accanto all’architrave.

Die Breitenänderung bildet einen eigenen Arbeitsschritt. Die Umlegung erfolgt nur bei einem ausdrücklichen Auftrag und einer eindeutig zugeordneten elektrischen Strecke am betroffenen Sturz. Bei mehreren Treffern, ungeklärten Strecken oder einem fehlenden Weg bleibt die Breitenänderung bestehen. Nach einer Pause setzt CAD bei der Leitung fort. Es wendet das relative Türmaß kein zweites Mal an.

### Was die Anfrage bedeutet

Die [Suche](../../src/netze/koordination/umleitung/sturz.rs) berücksichtigt eine gerade Wand und eine waagerechte Strecke mit Anschlüssen auf gegenüberliegenden Seiten im selben Geschoss. Sie prüft bis zu 20 seitliche Positionen pro Seite in 50-mm-Schritten ab der berechneten Reserve. Unter den geprüften Varianten mit zwei Bögen und einer rechtwinkligen Wandquerung wählt CAD die kürzeste geometrisch passende. Andere Wände, Öffnungen und Sturzbereiche dürfen keinen zusätzlichen Treffer erzeugen. Die Anfrage wird am tatsächlich querenden neuen Teilstück gespeichert. Vor der Übernahme prüft CAD die aktuelle Geometrie und den Netzstand erneut.

Im H1-Fall wächst der Verlauf von 1,40 auf 1,75 m. Für die modellierte Leitung von 60 × 40 mm ergibt die hinterlegte Reserve von je 100 mm ringsum eine Anfrage von 260 × 240 mm. Die Mitte liegt rund 2870 mm ab Wandanfang. Es bleiben eine fachliche Prüfung der Eingriffe und die Bemessung des Sturzes erforderlich. Eine weitere Verbreiterung der Tür auf 1200 mm überschneidet die Reserve. Obwohl die Leitung selbst frei liegt, kennzeichnet CAD die Anfrage dann als veraltet.

### Getrennte Prüfwege

Die [Tests](../../src/begleitung/gespraech/trasse/tests.rs) prüfen die aufeinanderfolgenden Schritte auf Deutsch und Italienisch, das Fortsetzen einer angehaltenen Suche, Änderungen während der Berechnung, Rücknahme und Weiterzeichnen im OG. Ein lokaler Test legt die Aufträge in die Sprachwarteschlange und prüft die Antworten auf Maß- und Freigabefragen ohne Geschossbezeichnung oder Objektkennung. Der egui-Test betätigt beide Schaltflächen bei 1440 × 900, 1280 × 720 und 1024 × 620.

Der separat ausgeführte API-Test `lintel_crossing_live_speech` übergab den synthetisch gesprochenen deutschen Doppelauftrag über GPT-Live 1.1 an CAD. Der Dienst meldete neun Sekunden. Die Sprachausgabe bestätigte die Übergabe. Die eigentliche Breitenänderung, die lokale Wegsuche und den offenen Antrag prüfte der Test danach am Modell. Der Versuch enthielt keine reale Mikrofonaufnahme, keine gesprochene Befundrückgabe und keinen Modellaufruf.

Am 15. Dezember 2026 bestanden mit dem Quellstand `7f14904` unter Windows in Debug und Release jeweils 1.085 Tests. Davon entfielen 971 auf CAD, 46 auf Aufmaß, 18 auf Bildverarbeitung und 50 auf Geometrie. In beiden Standardläufen waren 39 Tests ausgenommen, darunter der separat ausgeführte Live-Test. Nach dem Wiederöffnen der temporären `.kplan`-Datei konnte CAD die Wandquerung weiterhin ihrer Wand zuordnen. Der lokale Start über `KIONOV-Sturzprobe.cmd` öffnete ein reagierendes Fenster von KIONOV.plan 0.9.9 mit `--raumentwurf --geteilt --sturz`. Die beiden vorherigen Fenster blieben beim Start geöffnet. Die Prüfung der Schaltflächen lief in egui. Eine visuelle Prüfung am Bildschirm und ein Gespräch über das reale Mikrofon stehen aus.

## Vom Raumentwurf zur koordinierten Querung

[H1-Koordination](../../KIONOV-H1-Koordination.cmd) startet unter Windows mit lokalem Dialog, ausgeschaltetem Mikrofon und zwei Zeichenflächen. Für Italienisch `KIONOV-H1-Koordination.cmd --italiano` aufrufen oder im Dialog „Italiano“ wählen. Das unveränderte Beispiel wechselt die Sprache mit. Die vorhandene [Sturzprobe](../../KIONOV-Sturzprobe.cmd) bleibt separat nutzbar.

1. Das Entwurfsstudio erzeugt den Grundriss aus dem Raumprogramm und der synthetischen H1-Aufnahme mit Kontrollpunkten. In der Probe quert eine Elektroleitung die Trennwand in 2,20 m Höhe und 550 mm neben der Wandmitte.
2. Mit „Senden“ oder „Invia“ den vorbereiteten Auftrag lokal ausführen. Für die mündliche Variante zuerst den lokalen Dialog mit „Stopp“ schließen. In „KI-Agent direkt“ die parallele Prüfung, „Audio an OpenAI · API“ und für die Sprachantwort „CAD-Befunde an GPT-Live“ wählen. Die kostenpflichtige Live-Sitzung separat starten und nach der Probe beenden.
3. „Mach aus der Wand zwischen Küche und Wohnen im Erdgeschoss eine tragende Innenwand mit 25 Zentimeter Ziegel und Tür mittig 90 Zentimeter und prüfe den Anschluss an die Decke und dann verlege die Leitung neben den Sturz.“ Währenddessen im OG weiterzeichnen. Die Sprachverbindung erhält den gesprochenen Satz. CAD ermittelt die Trennwand lokal. Der KI-Agent erhält für die Wandaktion den abgetrennten Wandauftrag mit Bauteilkontext. Die Leitungswahl, die Suche des neuen Wegs und die Ermittlung des Sturzabstands erfolgen lokal.
4. „Wie weit ist der Durchbruch vom Sturz entfernt?“ oder „Quanto dista il foro dall’architrave?“ öffnet die aktuelle Anfrage mit Grundriss und Schnitt. Bei mehreren Anfragen zuerst eine auswählen. Die seitliche Distanz wird ab dem Rand der Anfrage einschließlich Reserve bis zur nächstgelegenen Sturzkante in derselben Höhe gemessen. Ohne passenden Sturz gibt CAD keinen Abstand aus. Eine ungültig gewordene Anfrage zeigt keinen alten Wert.
5. Die Umleitung und die Wandänderung lassen sich einzeln zurücknehmen. Eine geänderte Raumzuordnung oder ein abweichender Netzstand vor Abschluss der Suche stoppt die Elektroarbeit. Eine bereits übernommene Wand bleibt erhalten. Bei einem missverständlichen oder negierten zweiten Auftrag bleibt auch die Wand unverändert.

### Ergebnisse am synthetischen Hanghaus

Die Trennwand hat einen 250 mm starken Mauerwerkskern und beidseitig 15 mm Putz. Die Türöffnung sitzt mit 900 mm Breite mittig in der Wand. Der Wandkern trifft die Decke bündig. Der modellierte Sturzbereich misst 1200 × 200 mm. Seine Bemessung und die Tragfähigkeit bleiben offen. Die angefragte Querung hat 260 × 240 mm einschließlich Reserve. Ihre Mitte liegt 780 mm neben der Türmitte. Der seitliche Abstand beträgt hier 780 − 600 − 130 = 50 mm. Die Strecke verlängert sich von 1,40 auf 1,86 m. Das ist ein geometrisches Testergebnis. Einen zulässigen Mindestabstand legt die Probe nicht fest. Die Anfrage erzeugt keinen Ausschnitt.

Die deutsche und italienische Klickprobe bedient die echte egui-Oberfläche bei 1440 × 900, 1280 × 720 und 1024 × 620. Der Test öffnet die temporäre Projektdatei erneut und prüft das Modell. Die separate Rückfrage prüft bei 1440 × 900 und 1024 × 620 die sichtbare Maßangabe und ihr Verschwinden nach einer Verbreiterung der Tür auf 1200 mm. Die Standardtests verwenden nachgestellte Agentenantworten. Die Reihenfolge der beiden Antworten, Pause und Fortsetzen, eine falsche Leitungsnummer und konkurrierende Änderungen sind eigene Prüffälle.

Die Formulierungen „die Leitung“ und „die Leitungen“ erfordern beide eine eindeutige Leitung. Bei mehreren Treffern ist eine einzelne Nummer oder ein ausdrückliches „alle“ bzw. „tutte“ erforderlich. Der Auftrag für alle gilt nur für die vollständig erfassten elektrischen Treffer im Sturzbereich der gebundenen Wand. Jede Route wird nacheinander am geänderten Modell geprüft. Die durch neue Querungen beanspruchten Bereiche dürfen einander nicht überschneiden. Der Test mit zwei Leitungen kontrolliert beide Anfragen und nimmt die Änderungen einzeln zurück. Die Übernahme einzelner Schritte ist bei späteren Konflikten möglich. Die Auftragsfolge ist keine atomare Sammeländerung.

### Getrennte Live-Prüfung am 15. Dezember 2026

Der Test `fachfolge_design_live` nutzt eine synthetische deutsche Stimme und das in CAD gewählte ChatGPT-Konto für die parallele Planung und Kontrolle. GPT-Live 1.1 transkribierte „Leitungen“ im Plural. Im ersten Versuch stoppte die Prüfung vor der Wandaktion. Nach Ergänzung der eindeutigen Zuordnung delegierte der zweite Versuch genau einen Auftrag. Die Sprachsitzungen meldeten 15 und 56 Sekunden. Die beiden Astra-Aufrufe im erfolgreichen Versuch meldeten zusammen 4329 Tokens. Der Dienst lieferte Antworttext und Audiodaten. Die Antwort nannte den erfassten offenen Antrag, die ausstehende Bemessung, die ungeprüfte Tragfähigkeit und die verlegte Leitung. Die Rücknahmen stellten die Ausgangszeichnung im EG wieder her und bewahrten Zeichnung, Auswahl und Zeichenanker im OG.

Die Abstandsfrage lief separat im lokalen Test mit einem simulierten Rückkanal. Die italienische Live-Verbindung für diese H1-Folge, der reale Raumton, Lautsprecher und die visuelle Prüfung des nativen Fensters sind noch offen.

### Regression und Start der H1-Koordination

Für `ff9d72f` bestanden am 15. Dezember 2026 unter Windows in Debug und Release jeweils 1102 reguläre Tests. Davon entfielen 988 auf CAD, 46 auf den Aufmaßkern, 18 auf den Bildkern und 50 auf den Geometriekern. In beiden Durchläufen waren 43 gesonderte Prüfungen ausgenommen. Der oben beschriebene deutsche Live-Test lief separat. Der lokale Aufruf von `KIONOV-H1-Koordination.cmd` startete KIONOV.plan 0.9.9 mit `--raumentwurf --geteilt --abfolge`. Windows meldete ein reagierendes Fenster. Die vorherigen Fenster blieben geöffnet.
