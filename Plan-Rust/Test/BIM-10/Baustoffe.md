# BIM-10 · Gemeinsame Baustoffe

[Hanghaus starten](../../KIONOV-Moebel.cmd) · [Wandaufbauten](Buerotypen.md) · [Einrichtung](../ENT-01/Moebel.md)

## Vom Wandaufbau zur Mengenänderung

Im möblierten Beispiel **Bauteile → Baustoffe** wählen. Im normalen Grundriss öffnet **Strg+K → Baustoffe** denselben Bereich.

1. Links **Mineralwolle** wählen. Beide Außenwandtypen verwenden denselben synthetischen Materialstand. Die farbigen Streifen zeigen die betroffene Schicht im Verhältnis zur gesamten Wanddicke.
2. Rechts die Wandtypen für die Änderung auswählen. Die Menge bezieht sich auf die angehakten Typen. Die Wände sind nach Geschoss und Kennung ausgewiesen. Lokale Ausnahmen bleiben unverändert. Eine gesonderte Fachzuordnung verhindert die gemeinsame Änderung des betroffenen Typs.
3. **Variante anlegen** öffnet die Kennwerte. Für den Prüffall die Rohdichte von 65 auf 80 kg/m³ ändern, als Wärmeleitfähigkeit 0,034 W/(m·K) einsetzen und einen Namen sowie die eigene Quelle mit Stand eintragen. Das sind frei gewählte Testwerte.
4. Die Vorschau zeigt die bisherigen und die geänderten Kennwerte sowie die Auswirkung auf die Masse. **Material ersetzen** ändert alle ausgewählten Wandtypen und deren gebundene Wände in einem Projektschritt. Der Typ behält seine Schichtdicken. Ein bisheriger Schalldämmwert des gesamten Aufbaus entfällt. Bei einer frei bearbeiteten Variante entfällt auch der Absorptionswert des Ausgangsmaterials.
5. Mit **Zurück** die letzte Projektänderung rückgängig machen. Eine gesicherte Bürodatei bleibt bestehen.

## Eigene Bibliothek

**Datei sichern …** legt einen unveränderlichen Stand als `.kmat` im gewählten Ordner ab. Die Datei enthält Name, Schichtrolle, Kennwerte, Quelle und gegebenenfalls Absorptionswerte sowie eine SHA-256-Prüfsumme. Sie enthält keine Modellgeometrie oder Projektpfade. Der Dateiname verwendet den Namen und einen kurzen Auszug der Prüfsumme. Änderungen erzeugen einen anderen Stand. Ein Ordner muss harte Dateiverknüpfungen unterstützen. Bestehende Dateien werden nicht überschrieben.

**Büroordner …** liest bis zu 512 Baustoffdateien im gewählten Ordner. Identische Stände werden zusammengefasst. Fehlerhafte Dateien werden gezählt und übersprungen. Der eingelesene Bestand bleibt in der laufenden App verfügbar. Die Auswahl **Passenden Baustoff wählen** erscheint, sobald es weitere Materialien mit gleicher Schichtrolle gibt. Alternativ lädt **Baustoff laden …** eine einzelne Datei. Zum Einsetzen in einem neuen Wandtyp zuerst einen Katalogaufbau wählen, dann unter **Baustoffe und Kennwerte** die gewünschte Schicht öffnen und die Datei laden.

Die [Dateiprüfung](../../src/typen/stoffe/datei.rs) lässt reguläre Dateien bis 16 KiB zu. Die Prüfsumme dient der Integritätsprüfung. Herkunft und Eignung sind gesondert zu prüfen. Das Projekt behält eine Kopie der übernommenen Daten. Eine geänderte Datei im Büroordner ändert kein Projekt automatisch.

## Mengen und Dialog

Im synthetischen H1 beträgt die Gesamtdicke der vier Außenwände im EG jeweils 300 mm. W-01 und W-03 enthalten 100 mm Mineralwolle, W-02 und W-04 enthalten 75 mm. Der Test verwendet die Achslänge mal Wandhöhe abzüglich der Fläche von Fenstern und Türen. Schichtvolumen und Rohdichte ergeben die rechnerische Masse.

| Größe | Ausgang | Variante |
|---|---:|---:|
| Betroffene Wandtypen | 2 | 2 |
| Wände | 4 | 4 |
| Mineralwolle | 9,062 m³ | 9,062 m³ |
| Masse | 589,008 kg | 724,933 kg |

Die [Auskunft](../../src/typen/stoffe/auskunft.rs) beantwortet etwa „Wie viel Mineralwolle ist verbaut?“ und „Dove usiamo la lana minerale?“. Sie verwendet die aktuellen Typbindungen aller Geschosse. Bei mehreren Ständen mit gleichem Namen fordert sie zur Auswahl anhand der Quelle auf. Der Rechenweg läuft lokal nach der Transkription.

**Achse** bezeichnet die Näherung aus der Tabelle. **Modell** summiert die Volumen aus den [3D-Schichtkörpern](../../src/typen/stoffe/mengen.rs) mit den modellierten Anschlüssen und Öffnungen. Für dieselben vier Wände ergeben sich im Modell 9,361 m³ Mineralwolle und bei der ursprünglichen Rohdichte 608,455 kg. Die Werte werden erst für die Anzeige gerundet. Die Abweichung zur Achse ist kein Verschnittzuschlag.

## Innenwand mit Tür

1. Im Hanghaus **Bauteile → Ziegel 25 → Baustoffe der Innenwand** öffnen. Den Mauerwerkskern und den Putz separat wählen. Derselbe Putz gilt für beide Seiten. Fehlende Angaben bleiben offen. Die Auswahl enthält passende Materialien der aktuellen Bibliothek und des eingelesenen Büroordners.
2. Unter **Baustoffe** auf die Zuordnung achten. Eine lose Kopie des Aufbaus und lokale Ausnahmen mit eigenen Materialdaten erscheinen als **Einzelwand**. Sie sind beim Austausch nicht vorausgewählt. Die projektweite Auskunft zählt jede Wand einmal, die Putzfläche auf beiden Seiten.
3. Die Wand auswählen und „Welche Mengen hat diese Wand?“ eingeben. Im italienischen Dialog funktioniert „Quanto materiale serve per questa parete?“. Die Antwort nennt für jede Schicht das Volumen und bei zugeordnetem Baustoff die rechnerische Masse. Der Sturzbereich bleibt ungeprüft. Ein geometrisch nicht abbildbarer Sturz verhindert die vollständige Modellmenge.

Der [Einzeltest](../../src/typen/stoffe/tests.rs) verwendet eine gerade, freistehende Wand mit 4,00 m Länge und 2,80 m Höhe. Nach Abzug der Tür mit 0,90 × 2,10 m bleiben 9,31 m² Wandfläche. Der 250-mm-Kern ergibt 2,3275 m³ nach Achse. Der 1,20 m breite und 0,20 m hohe Sturzbereich belegt davon 0,0600 m³. Es bleiben 2,2675 m³ Ziegel und für zweimal 15 mm Putz insgesamt 0,2793 m³. Der [Geschosstest](../../src/begleitung/gespraech.rs) verwendet eine eigene Wandhöhe im Hanghaus.

**Grenzen.** Der projektweite Auszug zählt zugeordnete Katalogschichten und Materialien symmetrisch verputzter Innenwände. Bei mehr als 8.192 Zeichnungsobjekten auf einem Geschoss entfällt dessen 3D-Summe. Betroffene Summen werden als unvollständig markiert. Die Einzelabfrage bleibt nutzbar. Deckenränder, Dachschrägen, Verschnitt und Bestellmengen erfordern eigene Prüfungen. Die IFC-Ausgabe übernimmt den Materialnamen und die Schichtrolle. Eine unabhängige Prüfung in Fremdsoftware steht aus.

## Prüfstand unter Windows am 15. Dezember 2026

Der Quellstand `2b63cd2` bestand in Debug und Release jeweils 1.130 Tests, davon 1.016 im CAD, 46 im Aufmaßkern, 18 im Bildkern und 50 im Geometriekern. 43 Tests pro Lauf waren als ignoriert markiert. Die Offline-Roadmap bestand den Edge-Test mit fünf Breiten, Filter und Direktlink.

- Die [Modelltests](../../src/typen/stoffe/tests.rs) prüften den Mengenauszug, Typauswahl, eigene Ausnahmen, abweichende Materialstände mit gleichem Namen, Rücknahme, Wiederholung, KPLAN, eine unpassende Schichtrolle sowie gespeicherte und manipulierte Dateien. Die Stellplatzprobe prüfte die sieben Konfliktfälle sowohl am freien Grundriss als auch nach Zuordnung der Außenwandaufbauten. Eine widersprüchliche Gesamtdicke bei vorgegebenen Schichten wurde abgewiesen.
- Simulierte Klicks in der nativen Oberfläche öffneten bei 1440 × 900 über Strg+K die Baustoffe und übernahmen eine neue Quelle für vier Wände. Die anschließende Rücknahme stellte den alten Stand wieder her. Der zweite Weg über **Bauteile → Baustoffe** mit Anlegen und Verwerfen einer Variante lief bei 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 620.
- Die Dialogprobe stellte die deutschen und italienischen Materialfragen ab dem transkribierten Text. Zeichnung, Markierung und Zeichenpunkt im OG blieben unverändert. Kein Live-Dienst und kein Mikrofon waren beteiligt.
- Der lokale Start über **KIONOV-Moebel.cmd** ergab ein reagierendes Windows-Fenster von KIONOV.plan 0.9.9 mit `--moebel --cpu`. Der reguläre GPU-Start, Linux, der native Dateiauswahldialog und eine visuelle Abnahme am Bildschirm sind offen.

## Prüfstand unter Windows am 16. Dezember 2026

Für `611d729` bestanden in Debug und Release jeweils 1.131 Tests im Workspace. Davon entfielen 1.017 auf CAD, 46 auf den Aufmaßkern, 18 auf den Bildkern und 50 auf den Geometriekern. Pro Lauf waren 43 Tests als ignoriert markiert. Die Offline-Roadmap bestand die Edge-Prüfung bei fünf Breiten mit Filter und Direktlink.

- Der Einzeltest bestätigte die Volumen aus dem Beispiel mit 2,80 m Wandhöhe. Ein Sturz, dessen Auflager über die Wand hinausreichen, verhinderte eine vollständige 3D-Summe. Geprüft wurden auch die unabhängige Änderung von Typ und Kopie bei gleicher Kennnummer, die Zuordnung beider Putzseiten, die Rolle der Schicht, die Prüfsumme, der IFC-Materialname, die KPLAN-Datei und die Rücknahme.
- Beim [Geschosstest](../../src/begleitung/gespraech.rs) mit 900-mm-Tür und geplanter Tragfunktion ergaben sich 2,4675 m³ Ziegel, 0,3033 m³ Putz und 0,06 m³ ungeprüfter Sturzbereich. Die Fragen liefen auf Deutsch und Italienisch ab dem transkribierten Text. Die Arbeit im OG blieb erhalten.
- Die [Einrichtung](../ENT-01/Moebel.md) ergab im EG 19 Möbel und Einbauten in fünf Räumen. Bei einer Wegbreite von 60 cm blieben drei Ziele in den Schlafzimmern offen. Die kompakte Variante erreichte alle geprüften Ziele mit fünf Maßänderungen. Die Prüfung umfasst Wege innerhalb eines Raums.
- Der Start über `KIONOV-Moebel.cmd` ergab ein ansprechbares Fenster mit `--moebel` ohne `--cpu`. Das ist eine einzelne Startprobe. Bildrate und dauerhafte GPU-Stabilität wurden nicht gemessen. Die Oberflächentests liefen mit simulierten Eingaben. Visuelle Abnahme, Mikrofon und Live-Dienst, Linux, unabhängige IFC-Prüfung und fachliche Abnahme bleiben offen.
