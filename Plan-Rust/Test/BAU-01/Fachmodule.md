# Fachaufträge aus KIONOV.plan

## Arbeitsjournal

Am 17. Dezember 2026 ergänzt die Gesamtkoordination auf `feature/bau-01-fachuebergabe` den bestehenden lokalen Übergabeweg BAU-01. Die Änderung betrifft den Baustellendialog, das persönliche Auftragsregister und den SURVEY-Import. Referenz ist ein gespeichertes Projekt im Format 2 mit Geschoss, Wand und Öffnung. Der bisherige Übergabeweg über das Planbuch bleibt verfügbar.

## Arbeiten im selben Benutzerkonto

1. Das Projekt als .kplan speichern. Unter **Baustelle → Fachmodule** das gewünschte Programm auswählen. Über **Aufträge laden** vorhandene Aufträge und die zuletzt verwendete Modellkennung anzeigen.
2. Beim ersten Mal eine eindeutige, dauerhafte Modellkennung vergeben. Die Kennung steht für das Modell innerhalb des Projekts. Für dieselbe Modellfassung in allen Fachprogrammen dieselbe Kennung verwenden.
3. Bei Bedarf Objektnummern durch Kommas getrennt eingeben. REBAR und TIMBER verwenden ohne Eingabe das gewählte Objekt. STRUCT und ENERGY bearbeiten das Gesamtgebäude. Für SURVEY lässt sich der Auftrag auf das aktuelle Geschoss oder auf einzelne Wände begrenzen. Für eine freie Aufnahme das Feld leer lassen und die Geschossauswahl deaktivieren.
4. **Entwurfsauftrag erteilen**. Die gespeicherte .kplan im Fachprogramm öffnen, den Auftrag verknüpfen und nach der Bearbeitung das Ergebnis als JSON ausgeben. SITE bekommt die zur Ausführung freigegebenen Unterlagen über CDE.
5. In PLAN dasselbe Modul auswählen und **Rückgabe prüfen**. Den Fachinhalt und die Annahmen prüfen. **Im Journal ablegen** speichert den Entwurf getrennt von der Zeichnung. Der Eintrag bleibt auch nach dem Schließen des Projekts im persönlichen Register.
6. Über **Zurückziehen** und die Bestätigung endet der Auftrag. Für eine andere Fassung einen neuen Auftrag erteilen. Ein Widerruf ändert keine bereits gespeicherten CAD-Objekte.

## Aus SURVEY übernehmen

Für einen Geschossauftrag zuerst zur gewünschten Ebene wechseln. Im Dialog **Baustelle → Fachmodule → KIONOV.survey** die Option **Nur aktuelles Geschoss** wählen und den angezeigten Namen prüfen. Beim Erteilen speichert PLAN die dauerhafte Kennung der Ebene. Ein Wechsel der aktiven Ansicht ändert den Auftrag danach nicht mehr. In SURVEY für jede Wand das zugehörige PLAN-Geschoss auswählen. Ein reiner Wandauftrag erlaubt ausschließlich Änderungen an diesen Wänden.

Beim Import prüft PLAN die zurückgegebenen Kennungen für Geschoss, Rohplatte und Bodenaufbau sowie die mitgelieferten Höhen gegen den aktuellen Stand. Bei einer Abweichung von mehr als einem Millimeter oder einer falschen Kennung stoppt die gesamte Übernahme. Ein Geschossauftrag setzt die passende Geschosskennung voraus. Frühere Wandaufträge und freie Aufnahmen bleiben ohne diesen zusätzlichen Beleg verwendbar.

Neue, bestätigte Wände mit bekannter Dicke, Höhe und Messbeleg können mit ihren bestätigten Fenstern und bodenbündigen Türen in die passenden Geschosse übernommen werden. **Wände und Öffnungen in PLAN übernehmen** prüft alle Kandidaten vor der gemeinsamen CAD-Änderung. Die gemessene Vorderkante wird um die halbe Dicke auf die Wandachse versetzt. Der Geschossname muss eindeutig sein. Der Wandfuß muss innerhalb eines Millimeters auf der Geschosshöhe liegen. Die Zeichnung anschließend kontrollieren und speichern.

Bei einer Nachaufnahme in SURVEY die vorhandene Wand und jede zu korrigierende Öffnung über ihre PLAN-Kennung unter `target` zuordnen. Der Import erhält die Objektkennungen, Öffnungsrichtungen und Anschläge. Öffnungen ohne Messauftrag folgen der Wand an ihrer bisherigen Station. Ohne Zielkennung entsteht ein neues Objekt. Ein doppeltes Ziel, ein falscher Wandbezug, eine gegenläufige Achse mit bestehenden Öffnungen oder unvereinbare Maßbindungen stoppen den gemeinsamen Vorgang. Decken und unbestimmte Maße bleiben zur Klärung im Journal.

Über **CAD-Import zurücknehmen** lassen sich neu angelegte Objekte entfernen und frühere Maße an den korrigierten Bauteilen wiederherstellen. Unabhängige Nacharbeit bleibt erhalten. Wurde ein betroffenes Objekt später verändert oder eine weitere Öffnung eingebaut, stoppt die Rücknahme. Belege älterer Importe bleiben lesbar.

## Geltungsbereich

Die SQLite-Datei `.kionov/plan/auftraege-v1.sqlite` liegt im persönlichen Anwendungsverzeichnis unter LOCALAPPDATA auf Windows und HOME auf anderen Systemen. Sie enthält Aufträge, Rückgaben und Importbelege. Der Benutzer schützt dieses Verzeichnis wie die zugehörigen Projektdaten. Die Programme vertrauen dem lokalen Betriebssystemkonto. Wer dieses Konto kontrolliert, kann auch das Register ändern. Für organisationsübergreifende Berechtigungen ist eine eigene vertrauenswürdige Stelle erforderlich. Aus diesem Register ergibt sich keine Berechtigung zur Ausführung, Freigabe, Publikation oder Zustellung.

Je Projekt und Fachprogramm kann ein Auftrag aktiv sein. Die Auftragskennung wird zufällig vergeben. Der Snapshot bindet Projekt, Modell, angezeigte Revision einschließlich Standnummer und geprüften Revisionsdigest der .kplan. Der gemeinsame Adapter bildet dafür SHA-256 über die Domäne `KIONOV.plan/2/handoff/1` mit abschließendem Nullbyte und die vier UTF-8-Felder mit vorangestellter Länge in Bytes als u64 little endian. Die Rückgabe ist an die ursprüngliche Auftragskennung gebunden. Ein identischer Eingang erscheint einmal. Ein abweichender Inhalt mit derselben Kennung wird gesperrt.

## Prüfstand

Zwei gezielte Prüfungen zum Geschossbezug liefen am 17. Dezember 2026 erfolgreich durch. Das PLAN-Wohnhaus lieferte die Kennungen und Höhen für das Erdgeschoss. Die Prüfung wies eine abweichende Platte sowie eine um zwei Millimeter geänderte Fußbodenhöhe zurück. Im zweiten Fall sperrte ein Geschossauftrag die Übernahme ohne Kennung und mit einer falschen Kennung. Mit der richtigen Kennung waren Übernahme und Rücknahme möglich. Der ältere Auftrag für eine einzelne Wand blieb lesbar.

Die Nachaufnahme wurde am 17. Dezember 2026 mit einer vorhandenen Wand und zwei Fenstern geprüft. Ein falscher Öffnungsbezug blockierte die Änderung. Bei der gültigen Korrektur folgte das zweite Fenster der geänderten Wand und behielt seine Station. Die Rücknahme stellte den ursprünglichen Stand wieder her und ließ eine nachträglich ergänzte Linie stehen.

Zur Integration von BIM-10 und ENE-03 liefen fünf Wandgeometriefälle, der Revisionsvergleich der Bauphysik und die Layoutprüfung der bisherigen Analyseansichten auf zwei Bildschirmgrößen erfolgreich durch. Die neue Ansicht für Anschlüsse braucht noch eine fachliche Sichtprüfung.

Unter Windows bestand KIONOV.plan die Kompilierprüfung mit `cargo check --locked -p kionov-plan` auf der GNU-Toolchain. Ein vollständiger Release-Testlauf steht aus.

Für die zehn direkten Fachprogramme wurde die Registerlogik mit dem gemeinsamen Adapter und synthetischen Daten in einem isolierten Verzeichnis aufgerufen. Alle zehn Rückgaben erfüllten das gemeinsame Schema. Ein falscher Stand, ein abweichender zweiter Entwurf und ein widerrufener Auftrag wurden abgewiesen. Die Wiederholung desselben Ergebnisses behielt genau einen Eintrag. Der direkte Auftrag für SITE blieb gesperrt.

Die Prüfung des Registers deckt die grafische Bedienung, die gesonderte CDE-Ausgabe, reale Aufnahmen und die fachliche Abnahme der betroffenen Module nicht ab.
