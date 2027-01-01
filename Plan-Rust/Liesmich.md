# KIONOV CAD NG für Windows

Die folgenden Hinweise enthalten auch frühere lokale Windows-Pakete und deren Prüfausgaben. Für diesen Quellstand gelten die [Startbefehle im Repository](../README.md).

Für einen gespeicherten Gebäudelauf wählst du **Tragwerk → Probelauf → Ergebnis → Lauf im Projekt speichern**. Über **Für Bemessung vorbereiten …** kannst du Bauteile, Lasten und offene Annahmen vor der Übernahme prüfen. Das [Laufarchiv](Test/RECH-01/Rechenstand.md) zeigt frühere Ergebnisse. Beachte die [Grenzen der Netzprüfung](Test/STR-14/Gesamtmodell.md) und die [offenen Nachweise in Deutschland und Österreich](Test/STR-18/Fachpruefung-DE-AT.md).

**[0.10.0 aus dem Repository starten](../README.md)** · [Sechs Bildpaare direkt vergleichen](Test/REN-02/Vergleich.html) · [Anleitung](Test/REN-02/Rendern.md)

In 0.10.0 kannst du eine [Handskizze](Test/ENT-03/Skizzen.md) als bearbeitbaren Entwurf übernehmen, die [Bauphysik am Modell](Test/Bauphysik/Arbeitsplatz.md) prüfen und einen [Kollisionstreffer](Test/KOD-05/Kollisionen.md) direkt im Geschoss aufrufen.

Das Wohnhaus öffnet sich in einer eigenen Übungskopie. Unter **Kamera → Standpunkt** klickst du in den Grundriss, um direkt in einem Raum zu stehen. Unter **KI-Rendering** kannst du eine zweite Material- oder Lichtvariante vorschlagen lassen. Prüfe die Änderungen am Bild und korrigiere sie vor der Übernahme. Ohne Sprachmodell stehen dieselben Bildregler zur Verfügung. [Durchgehende Fassaden](Test/REN-01/Pruefbericht.md), [Bildgeometrie](Test/REN-02/Pruefbericht.md) und [KI-Bearbeitung](Test/REN-03/Pruefbericht.md) wurden getrennt geprüft.

**Haus mit Fensterfamilie öffnen (`KIONOV-Fenster.cmd`, lokal)** · Bei **Strg+K → Fensterfamilien** änderst du Rahmen und Fensterteilung, prüfst die Folgen am Haus und kannst die Variante für ein anderes Gebäude ablegen. [Anleitung](Test/CAD-11/Fensterfamilien.md) · [Prüfung der beiden Häuser](Test/CAD-11/Pruefbericht.md)

## Vorherige Paketversion

**KIONOV CAD NG 0.9.8 für Windows starten (`KIONOV-plan-0.9.8.exe`, lokal)** und **Wohnhaus mit Anbau** wählen. Das synthetische Haus umfasst Untergeschoss, Erdgeschoss, Obergeschoss, Dach, einen Wintergarten und sieben technische Netze. Im [Rundgang](Test/Wohnhaus/Lesen.md) kannst du das Ostfenster ändern und die Messwerte prüfen. Das leere Blatt, der Büropark und das Haus am Hof bleiben im Einstieg erreichbar. Version 0.9.7 (`KIONOV-plan-0.9.7.exe`, lokal) bleibt als Rückweg verfügbar.

Grundrisse als PDF (`Test/Wohnhaus/0.9.5-01/Plan-WH-01-A-DE.pdf`, lokal) · [Feldbuch](Test/AUF-01/Feldbuch.md) · [Windows-Prüfung](Test/UX-02/Pruefbericht.md) · Prüfpaket (`Paket/Protokoll-0.9.8.md`, lokal) · [Mobile Erfassung](Mobil/Lesen.md) · [Fotos und Kontrollmaße am Modell](Test/KER-09/Aufnahmen.md)

Mit **Strg+K** und **#125** gelangst du zum Ostfenster. Eine Auswahl bleibt beim Wechsel der Ansicht erhalten. **Aufmaß** öffnet die Messungen. **Datei → Projektstruktur** zeigt die Zuordnungen zu Grundstück, Wohnhaus, Anbau und Zonen. Das Kontosymbol in der Kopfzeile öffnet **KI und Konto**. Der persönliche Test bleibt bis zur Anmeldung und ausdrücklichen Autorisierung offen.

[Roadmap durchsuchen](Roadmap.html) · [Arbeitspakete bearbeiten](Roadmap.md) · Ausgangsprojekt (`Test/Werkstatt.json`, lokal) · [Prüfprotokoll](Pruefung.md) · [Freigabestand](Freigabematrix.md) · [Pilot DE und IT](Test/Pilot/Start.md)

## Aus Messpunkten eine Wohnung zeichnen

1. Im unveränderten Wohnhaus **Aufmaß → Laserscans → Wohnung mit Nische → Punktwolke → Flächen → Flächen suchen → Raum ableiten** wählen. In der [Anleitung zum Bestandsraum](Test/AUF-14/Bestand.md) steht, wie du Innenkanten, Höhen, Wandstärken und Öffnungen bearbeitest. Eine leere Stelle im Scan kann auch eine Verdeckung sein.
2. Die Arbeitskopie der Wohnung (`Lokal/Uebungen/Bestandswohnung-0.9.8.kplan`, lokal) in der App öffnen. Zum Zurücksetzen die unveränderte Übung (`Test/AUF-14/0.9.8-03/Bestand.kplan`, lokal) zusammen mit **Bestand.kplan.Daten** in einen neuen Ordner kopieren. Über **Strg+K → #132** zum ersten Fenster springen. **Quellen am Bauteil → Mit Scan prüfen** zeigt den Abstand der Modellkanten zu den Messpunkten.
3. Am Ostfenster **#125** im Wohnhaus die [Änderungsfolgen](Test/KER-06/Aenderungsfolgen.md) sichern. Das Fenster verbreitern und die veränderten Mengen, Kostenansätze und Planverweise vergleichen. Die [Bauteilquellen](Test/AUF-12/Bauteilquellen.md) zeigen auch, welche Maße nur angenommen wurden.
4. Über **Aufmaß → Maßkontrolle** getrennt [Gebäude, Detail und Fertigungsmaß](Test/AUF-16/Masskontrolle.md) prüfen. Schon zum Anpassen benutzte Messungen sind keine unabhängigen Kontrollen. Alle Übungen verwenden synthetische Daten.

## Das Aufmaß ausprobieren

1. Im Wohnhaus **Aufmaß → Übergänge → Rundgang laden** wählen. Vom Außenbereich gelangst du über das Treppenhaus in den Keller. Im Schnitt zeigen türkise Punkte die Einpassung und gelbe Quadrate die unabhängige Kontrolle. [Die Verbindung unterbrechen und wiederherstellen](Test/AUF-10/Uebergaenge.md).
2. Für den fotografischen Weg **Aufmaß → Bildfolge → Bildbeispiel laden** öffnen. Unter **Raumtiefe** zuerst die Geometrie berechnen. [Bildauswahl](Test/AUF-06/Bildfolge.md) · [Kamerabahn](Test/AUF-07/Raumtiefe.md) · [Maßstab und Korrektur](Test/AUF-08/Ausgleich.md) · [Tiefenkarte](Test/AUF-10/Tiefenkarte.md). Für eigene Aufnahmen zuerst das [Kameraprofil](Test/AUF-05/Kamera.md) bestimmen. HEIC und Video benötigen eine lokal verfügbare FFmpeg-Installation.
3. Unter **Aufmaß → Laserscans** kannst du den [Versatz zweier Scans](Test/AUF-09/Laserscans.md) oder mit **Schräger Eckraum** die [Erkennung der Wandflächen](Test/AUF-11/Flaechen.md) untersuchen. In der [Punktwolke](Test/GPU-06/Punktwolke.md) messen zwei ausgewählte Originalpunkte eine Strecke.
4. Eine [Vermessung](Test/KER-08/Vermessung.md) verbindet örtliche Projektachsen mit Landeskoordinaten. Mit einem [Wandtyp](Test/KER-05/Wandtypen.md) lässt sich der Schichtaufbau ausgewählter Wände gemeinsam ändern. Lokale Angaben können erhalten bleiben.

Die Bilder und Scanbeispiele sind synthetisch. Die fotografisch ermittelten Strecken erreichen das Ziel für ein Bestandsaufmaß noch nicht. In der [Streckenprüfung](Test/AUF-08/Pruefbericht.md) triffst du auf die Abweichungen vor und nach der Korrektur. Keine Fertigungsmaße aus diesen Beispielen übernehmen. Die App erzeugt geometrische Zwischenstände, aus denen sich noch kein vollständiges Bestandsmodell automatisch erstellen lässt.

## Öffnen und speichern

**Strg+O** öffnet die bisherigen JSON-Projekte und neue KPLAN-Dateien. **Strg+S** sichert den geprüften Stand in einer lokalen SQLite-Datei mit der Endung `.kplan`. Beim ersten Speichern eines Altprojekts einen neuen Namen wählen. **Strg+Umschalt+S** legt eine weitere Kopie an. Das Original bleibt erhalten. **Export → JSON** erstellt bei Bedarf eine Austauschkopie. Die Dateirevision schützt vor dem stillen Überschreiben eines zwischenzeitlich geänderten Stands. [Migration mit vier Büroparkgrößen](Test/KER-03/Messwerte.md)

**Aufmaß → Aufnahmen …** liest verschlüsselte Sicherungen aus der [lokalen Erfassung](Mobil/Aufmass.html). Im [Beispiel](Test/KER-09/Aufnahmen.md) ordnest du Fenster #124 ein Kontrollmaß zu. Sichere die KPLAN-Datei und den zugehörigen Ordner mit der zusätzlichen Endung `.Daten` gemeinsam. Die Originalbelege im Arbeitsordner sind nach der Übernahme unverschlüsselt. Wähle einen geschützten Speicherort. JSON enthält nur die Verweise auf die Medien. [Große Projekte und Belegprüfung](Test/KER-09/Pruefbericht.md)

## KI und Konto

Im Einstieg **KI und Konto** öffnen oder im Plan **Strg+K** drücken und „Konto“ suchen. Auf diesem Gerät ist die lokale Verarbeitung voreingestellt. Für ein persönliches ChatGPT-Konto über den Browser anmelden, die Modelle des Kontos abrufen und einen synthetischen Testauftrag prüfen. Die Kontoeinstellungen bestimmen auch die Nutzung zusätzlicher Credits. Modellfreigabe, Datenübermittlung und Übernahme der Änderung sind getrennte Entscheidungen. [Anleitung und offene Prüfungen](Test/KI-07/Pruefung.md)

## Im Gebäude navigieren

Wähle **Büropark** und **3D öffnen**. Ziehen dreht das Gebäude. Mit gedrückter Umschalttaste verschiebst du die Ansicht. Das Mausrad vergrößert den Bereich unter dem Mauszeiger. Ein Doppelklick passt das Gebäude wieder ins Fenster ein. **Dach** blendet die Dachplatte aus und **Explodiert** zieht die Geschosse auseinander. Die Ansichtsänderungen lassen alle Maße im Modell unverändert.

**GPU** hält die Geometrie im Grafikspeicher. **CPU** zeigt die bisherige vereinfachte Bewegungsvorschau und ersetzt sie nach der Drehung durch ein Detailbild. Beide verwenden dieselbe Kamera. Für Rechner mit Problemen beim Start des GPU-Fensters gibt es das Startargument `--cpu`. [Vergleich und Bildnachweise](Test/GPU-01/Pruefbericht.md)

## Große Zeichnungen bearbeiten

Mit **Strg+K → Büropark** öffnest du das Beispiel auch aus dem Editor. Zoome mit dem Mausrad zu einem Fenster. Wähle es aus und gib unten **Verschiebe dieses Fenster um 12,5 cm nach rechts** oder **Sposta questa finestra di 125 mm a destra** ein. Bei eindeutigem Maßbefehl erscheint **Direkte Vorschau**. Die Vorschau funktioniert ohne Sprachmodell. Im Eigenschaftenfenster kannst du den Wert anpassen und die Änderung übernehmen oder verwerfen. **Strg+Z** nimmt sie zurück.

Für die lokale KI wählst du ein Fenster und fragst „Kannst du das markierte Fenster bitte 125 mm nach rechts schieben?“ oder „Puoi spostare la finestra selezionata di 12 cm a destra?“. Bei **Einzelöffnung** erhält das Modell den Auftrag sowie Typ und Kennung der Auswahl. CAD NG prüft Richtung, Maß, Einheit, Wandachse und Abstand zu anderen Öffnungen. Prüfe den Vorschlag im Plan und korrigiere ihn bei Bedarf vor der Übernahme.

Bei anderen Zeichenaufträgen bleibt der größere Kontext verfügbar. **Auswahl** umfasst die Wand und ihre Öffnungen. **Umgebung** verwendet bei großen Plänen bis zu 24 Objekte. Für solche Aufgaben kann die lokale KI deutlich mehr Zeit benötigen.

Während eine einzelne Öffnung im Modus **Auswahl** bearbeitet wird, kannst du an einer anderen Wand weiterzeichnen. Der Vorschlag bleibt prüfbar, wenn Wand, zugehörige Öffnungen und Kennungen unverändert sind und die Änderung ausschließlich das Ziel betrifft. Bei Konflikten bleibt die Handarbeit erhalten. Vor der Übernahme immer Maß, Richtung und Objekt prüfen.

Das XXL-Modell (`Test/Campus/Bueropark-xxl.json`, lokal) mit 107.904 Objekten kannst du über **Datei öffnen** laden. Zum Weiterarbeiten bitte mit **Strg+Umschalt+S** als eigene Projektkopie sichern. Die [Testdateien](Test/Campus/Pruefbericht.md) werden bei einem neuen Messlauf neu erstellt.

**Neu in 0.9.1** · Bei einer nachträglichen Fensteränderung zeigt die Analyse die Unterschiede zum letzten Rechenlauf. Unter **Änderungen → Lokal priorisieren** schlägt das lokale Modell für jede Änderung eine Dringlichkeit und den ersten Prüfschritt vor. Die vollständige Liste bleibt auch ohne KI zugänglich. Für den Freiformaustausch gibt es eine [geprüfte Anleitung mit Blender 5.1.1](Test/Blender/README.md).

## Im Haus am Hof arbeiten

**Strg+K** öffnet die Befehlssuche. Im Grundriss findest du neben der Ansichtswahl die Menüs **Bauteil**, **Ändern** und **Bibliothek**. Große Aufgaben wie Aufmaß, Umbau oder Kosten öffnest du links in der Navigation. Starte dort mit einer der folgenden Aufgaben.

1. **Maßbindungen** öffnen und **Flur 1,50 → 1,60 m** wählen. Die Vorschau zeigt beide Wandachsen und alle bewegten Bauteile. Den Abstand direkt in Millimetern ändern, übernehmen oder verwerfen. Mit **Strg+Z** rückgängig machen. Flur im Grundriss (`Test/Architektur-2-Massbindung.png`, lokal)
2. **Raumbuch** öffnen. Nach „Atelier“ suchen, die Sollfläche anpassen und den Bodenbelag eintragen. Prüfe bei geteilten oder zusammengelegten Räumen die Zuordnung. Der Stempel, die Liste und der IFC-Raum greifen auf denselben Datensatz zu. Neun Räume auf zwei Ebenen (`Test/Architektur-1-Raumbuch.png`, lokal)
3. Fenster F-21 auswählen, **Bauteiltypen** öffnen und einen Typ benennen. Die betroffenen Fenster in der Liste markieren. Eine lokale Breite direkt an der jeweiligen Instanz festlegen. Vor dem Übernehmen die Zahl der Ausnahmen, Flächen und Volumenänderungen prüfen. Typ „Hoffenster“ (`Test/Architektur-3-Typen.png`, lokal)
4. Mit **Z** zwei Wände oder Linien wählen. Prüfe an der Vorschau, welche Enden stehen bleiben. Wo eine Tür oder ein Fenster durch den Schnitt verloren ginge, musst du zuerst die Lage korrigieren. Vorschau (`Test/Alltag-3-Anschluss.png`, lokal)

## Vom Bestand zum Umbau

Lege unter **Bestand und Umbau** mit **Bestand festhalten** die Ausgangslage fest. Schließe das Fenster, verschiebe die Tür und entferne eine Wand. Beim erneuten Öffnen siehst du die Planstände, über die Liste den Verlauf einer Position und über **Alle Pläne und CSV sichern** die Mengen pro Geschoss. Probiere das Atelier mit versetzter Tür (`Test/Architektur-Umbau.json`, lokal) aus. Der Ausgangsstand erfasst Wände, Öffnungen und Technikpunkte. Geänderte Wände gelten als vollständiger Ersatz.

**Mengen und Kosten** trennt den Geometriewert von der Abrechnung. Wähle eine Materialzeile. Ein Preis braucht Quelle, Datum und Währung. Fehlende Preise bleiben offen. Ob kleine Öffnungen übermessen werden, legst du je Schicht fest. Plattenränder und Sockelbänder erhalten keinen Zuschlag für Wandöffnungen. Die Übersicht enthält die aktuellen Wandmaterialien des gesamten Modells und einen separaten Rückbau. Sie ist keine Gesamtkostenschätzung für alle Gewerke.

## Gebäude, Gelände und Details

- **Platten und Dächer** ergänzt freie Platten, Aussparungen, Kellerkörper und geneigte Dächer. Der Beispielstand (`Test/Architektur-Dach.json`, lokal) zeigt das Dach über beiden Flügeln. Wähle eine Ecke, ändere die Koordinate und prüfe den Schnitt vor dem Übernehmen.
- **L- und U-Treppe** verbindet Platten über Podest und Läufe. Kontrolliere Höhe, Laufbreite, Bewegungsraum und Öffnung. Ein Konflikt bleibt zur Prüfung sichtbar. Geländer, Öffnung und Treppe werden gemeinsam zurückgenommen.
- **Gelände und Varianten** liest lokale Geländepunkte und Bruchlinien. Auf einem leeren Blatt kannst du die ausgewählte Variante in bearbeitbare Geschosse überführen. Unter **Freiform** dient ein OBJ-Netz als Referenz. [Koordinaten, Einheiten und Austausch](src/gelaende/Austausch.md)
- **Gebäudeanalyse** arbeitet mit übernommenen Modellwerten und zeigt fehlende Annahmen an. Öffne [Rechenwege und Grenzen](src/analyse/Pruefmodell.md), bevor du Ergebnisse vergleichst.

## Technik, Austausch und Planbuch

- **Leitungsnetze** öffnen. **Beispiel** erzeugt im leeren Netz einen Übungsentwurf. Alternativ über **2D-Punkte einlesen** vorhandene Punkte übernehmen. Dabei wird die Lage gebunden. System, Höhe und Last prüfen. Mit **Zeichnen** von der Zentrale aus beginnen. Geschoss wechseln und die Steigstrecke verbinden. **3D** zeigt den Verlauf, **Schema** die Stränge und offenen Werte. Strangzuordnungen lassen sich nach Lösen der bisherigen Verbindung ändern. **Netz übernehmen** macht die Änderungen für das Planpaket verfügbar.
- Unter **Trassen** zuerst die Verbindung und die freigegebene Zone festlegen. Wege berechnen, die Punkte mit der Maus verschieben oder den Verlauf selbst setzen. Ein Weg wird erst in den Entwurf und anschließend ins Projekt übernommen. Eine Durchbruchsanfrage schneidet kein tragendes Bauteil.
- **IFC überlagern** verortet zwei Modelle über zwei zugeordnete Punkte und einen Kontrollpunkt. Unter **Vergleich** geänderte Bauteile isolieren. **Wand** übernimmt geeignete gerade Wände mit zuordenbaren Öffnungen. Prüfe bei einem erneuten Import die lokalen Ausnahmen. Unter **IDS** prüfst du eine IFC-Datei gegen Anforderungen nach IDS 1.0. Regeln, die das Programm nicht prüfen kann, stehen mit Grund in der Liste. [Umfang und Grenzen der IDS-Prüfung](Test/IFC-12/IDS.md) BCF-Themen dienen der Abstimmung.
- **Bürovorlagen** trennt Region, Sprache, Planstempel und Projektmaße. Die Beispiele für Südtirol und Alto Adige sind frei änderbare Bürovorgaben. Eine Fachperson muss Regelquellen und Geltung gesondert prüfen.
- **Planbuch** platziert Ansichten und Details auf Blättern. Öffne dazu die vier Beispielblätter (`Test/Architektur-Planbuch.json`, lokal). Im Ausgabestand zuerst Änderungen und Index prüfen. Das Ausgabeprotokoll erkennt fehlende oder veränderte Dateien. PDF Deutsch (`Test/Architektur-Planbuch-DE.pdf`, lokal) · PDF Italiano (`Test/Architektur-Planbuch-IT.pdf`, lokal)
- **Baustelle** bereitet ein lokales Paket aus einem überprüften Ausgabestand vor. Die Rückmeldungen aus **Start.html** werden als Datei eingelesen. Prüfe den Bezug zum Planstand, bevor du sie in das Journal übernimmst.

**F1** öffnet die Tastaturhilfe. Die [Bedienhilfe für den CAE-Arbeitsplatz](Test/UX-03/CAE-Arbeitsplatz.md) beschreibt geteilte Ansichten, Mehrfachauswahl, Preisvergleich und Raumprofile. Für die Bedienprobe gibt es eine [deutsch-italienische Pilotmappe](Test/Pilot/Start.md).

## Zeichnen und Kopieren

**Eine Wandgruppe kopieren**  
Wähle die Bauteile zuerst mit **Umschalt+Klick**. Drücke **Strg+D** oder wähle rechts **Kopieren**. Klicke einen Bezugspunkt und den Zielpunkt im Plan an. Für das Beispiel mit fünf Objekten (`Test/Entwurf-1-Vorschau.png`, lokal) kannst du alternativ X auf 0 und Y auf −9 m setzen. Y wächst im Grundriss nach unten. **Pos1** passt die gesamte Vorschau ein. Prüfe Wandachsen und Öffnungen. **Enter** oder **Übernehmen** setzt die Kopie, **Esc** verwirft die Vorschau. **Strg+Z** nimmt die ganze Gruppe zurück. Mit **Strg+M** verschiebst du die Auswahl. Die ursprüngliche Zuordnung von Fenster und Wand bleibt bei beiden Befehlen erhalten.

Ziehe auf einer leeren Stelle des Plans nach rechts, um vollständig umschlossene Elemente zu wählen. Ziehst du nach links, kommen die geschnittenen Elemente hinzu. **Umschalt+Klick** oder **Umschalt+Rahmen** ändert die Auswahl. **Strg+A** wählt die aktive Ebene. Beim Platzieren hilft **Umschalt** für orthogonale Bewegungen. **Alt** setzt den Fang aus. Wände nehmen ihre Öffnungen mit. Unmarkierte Anschlusswände bleiben stehen. Prüfe daher neu entstandene Ecken und Kreuzungen. Kopierte Technikpunkte brauchen eine neue Zuordnung zu einem System.

**Die Auswahl durch die lokale KI bearbeiten**  
Unten zeigt **Auswahl · 5**, worauf sich der Vorschlag bezieht. Klicke **Beispiel** oder gib den Auftrag ein, etwa „Kopiere die Auswahl 9 m nach oben.“ Auch **Diktat** führt ins Textfeld. Kontrolliere den Text und klicke **Vorschlag erstellen**. Das Modell schlägt nur Kopieren oder Verschieben und den Versatz in Metern vor. Die Geometrie, die Auswahl und die Zuordnung aller Öffnungen bleiben beim Zeichenwerkzeug.

Vergleiche rechts den KI-Vorschlag mit dem Plan. Ändere zum Beispiel Y von −9,000 auf −9,500 m. Das ursprüngliche Maß bleibt darüber sichtbar. **Übernehmen** setzt die geprüfte Fassung, **Abbrechen** verwirft den Schritt. Bei einem Konflikt mit einer laufenden Handkorrektur hat die Handkorrektur Vorrang. Mit **Esc** löst du anschließend die Gruppe und kannst wieder für den ganzen Plan arbeiten.

**Geschoss und Kennungen kontrollieren**  
Öffne **3D** und dann **1. OG löschen**. Im Dialog (`Test/Entwurf-3-Geschoss.png`, lokal) siehst du vor der Bestätigung, was entfällt und welche Höhe das Dach erhält. Nur das oberste Geschoss lässt sich entfernen. Mit **Strg+Z** stellst du den vorherigen Stand samt Kennungen wieder her. Über **+ Geschoss** neu angelegte Bauteile erhalten eigene Kennungen. Das Dach behält seine Kennung.

Unter **Ausgabe → IFC-Abgleich → Objektkennungen · Format 1** öffnest du die Objektliste (`Test/Entwurf-4-Kennungen.png`, lokal). Ein Klick auf eine GlobalId kopiert sie. Die lokale Nummer dient zur Orientierung im Plan. Bei einem Ersatz kann dieselbe Nummer erneut vorkommen. Für den Abgleich von zwei Planständen verwende die GlobalId.

**Dateien weiterbearbeiten**  
Bei älteren Dateien eine neue Kopie speichern. **Strg+Umschalt+S** öffnet „Speichern unter“. Neue Modellfelder brauchen die passende Programmversion. Beim Projektwechsel und Beenden kannst du sichern, verwerfen oder abbrechen. Die zuletzt geöffnete Datei bleibt getrennt vom lokalen Arbeitsstand.

**IFC-Referenzen prüfen**  
Lade unter **Ausgabe → IFC-Abgleich** zuerst den [gedrehten Prüfraum](Test/IFC-02/03-Raum-mm-gedreht.ifc), dann das [Teilmodell](Test/IFC-02/08-Teilmodell-mm.ifc) und danach die [fehlerhafte Datei](Test/IFC-02/11-mm-als-m.ifc). Der Prüfraum enthält sieben darstellbare Körper einschließlich Raum. Im Teilmodell fehlt der Körper einer Wand. Eine auffällige Größenordnung sperrt die Wandübernahme. Prüfe vor dem Weiterarbeiten ein bekanntes Maß, denn auch eine falsche Einheit kann plausibel wirken. [Sollwerte für alle 14 Tests](Test/IFC-02/Liesmich.md)

## Weitere Werkzeuge

**Bauteilserie · B**  
Klicke F-21 im Grundriss an und öffne rechts **Bauteilserie**. **Alle Geschosse** und **Gleiche Breite** wählen. Eine Breite von 2.200 mm, 1.500 mm Höhe und 850 mm Unterkante einstellen. „Sturz je Öffnung halten“ bleibt für dieses Beispiel aus. Kontrolliere die vier geänderten Öffnungen samt Abzug von 0,5040 m³ Wandvolumen. Über den Fixpunkt legst du fest, welche Seite oder Achse an Ort und Stelle bleibt. Vorlagen speicherst du im Projekt. Sie lassen sich erneut anwenden. Bereits gezeichnete Instanzen folgen späteren Vorlagenänderungen nicht automatisch.

**Parallelversatz · O**  
Wähle eine Wand oder Linie. Öffne rechts **Versatz** und klicke in der Vorschau auf die gewünschte Seite. Du kannst einen Achsabstand oder bei Wänden das lichte Maß vorgeben und eine ganze Reihe anlegen. Neue Wände übernehmen die Höhe des Vorbildes. Ihre Öffnungen und Schichtaufbauten legst du gesondert fest. Bei Wand 11 lassen sich etwa vier parallele Linien im Abstand von 600 mm erzeugen. Das Werkzeug arbeitet mit geraden Elementen. Prüfe neue Kreuzungen und Anschlüsse.

**Detailserie · J**  
Öffne die Detailserie im Grundriss. Wähle die Fenster, bei Bedarf zuerst **Auswahl leeren**. Gib Überstand und Neigung direkt ein und wähle **Maße vorprüfen** oder formuliere unten einen Auftrag und wähle **KI-Serie vorbereiten**. Das Fenster darfst du schließen und weiterzeichnen. Über **J** oder **Detailaufträge** gelangst du zu den Vorschlägen. Die lokale Warteschlange bearbeitet Gruppen mit bis zu 16 Aufträgen. Nach einer Unterbrechung wählst du selbst, welche Aufträge fortgesetzt werden. Handkorrekturen behalten Vorrang. **KI parallel** merkt Änderungen an Fenstern und geeigneten Wänden im Hintergrund vor.

In der Prüfung siehst du je Fenster die konkreten Maße, Begründung und offene Frage. **Im Detail ändern** öffnet die Handkorrektur. Gehe nach der Änderung über **Grundriss → Detailserie** zurück. Mit den Häkchen entscheidest du, welche Vorschläge zusammen übernommen werden. Veraltete oder widersprüchliche Entwürfe blockieren die Übernahme der Auswahl. Änderungen an gemeinsamem Wand- oder Plattenaufbau prüfst du einzeln. **Strg+Z** nimmt die zuletzt übernommene Gruppe zurück.

**Technik**  
Wähle **Elektro** oder **Luft**. Setze einen Punkt, ändere die Gruppe, Leistung oder Luftmenge und bestimme die Reihenfolge. Die Raute verändert den Zwischenpunkt eines Abschnitts. Ein Klick auf **Übernehmen** übernimmt die Vorschau in das gemeinsame Gebäudemodell. Die **CSV-Liste** erfasst die Geschosse. Die Musterwerte im EG sind 96 W und 70 m³/h. Die Wege sind horizontal zwischen den Punkten gemessen. Sie enthalten keine Zuleitungen, Steigstrecken, Querschnittsbemessung oder Kollisionsprüfung. Die Technikliste wird separat ausgegeben. Der IFC-Export stellt Leuchten und Luftauslässe als Einzelobjekte dar.

**Ausgabe → IFC-Abgleich**  
Öffne Werkstatt.ifc (`Test/Werkstatt.ifc`, lokal) als Referenz oder erstelle mit **Aktuelles Modell als IFC-Referenz laden** einen Schnappschuss. Ziehen dreht, das Mausrad zoomt, Ziehen mit der rechten Taste verschiebt die Ansicht. Wähle Bauteile im Modell oder in der Liste. Für die geometrische Ansicht gelten 64 MiB, ASCII oder UTF-8 und höchstens 15.000 Produkte mit Darstellung. Übersprungene Elemente kontrollieren. Die externe Referenz bleibt für die Sitzung geladen.

Für eine einzelne, gerade, rechteckige Vollwand ohne Öffnungen ist eine geprüfte Übernahme möglich. Dazu in einem leeren Blatt die Beispieldatei als Referenz öffnen und eine geeignete Wand am Nullniveau wählen. **Übernahme prüfen** zeigt Lage, Länge, Stärke und Höhe. Erst **Wand übernehmen** legt eine neue Wand ohne Materialverknüpfung an. Andere Körper bleiben Referenzgeometrie. Gleiche GlobalIds und Klassen belegen keine geometrische Übereinstimmung.

Grundriss (`Test/Werkstatt-0-Grundriss.png`, lokal) · Serie (`Test/Werkstatt-1-Serie.png`, lokal) · Versatz (`Test/Werkstatt-2-Versatz.png`, lokal) · Elektro (`Test/Werkstatt-3-Elektro.png`, lokal) · Luft (`Test/Werkstatt-4-Luft.png`, lokal) · IFC (`Test/Werkstatt-5-IFC.png`, lokal) · KI-Prüfung (`Test/Werkstatt-7-Pruefung.png`, lokal) · Ergebnis (`Test/Werkstatt-Ergebnis.json`, lokal)

**Ausgabe** oder **P** öffnet die zuletzt benutzte Ausgabeansicht.

## Vom Prüfhinweis zum geänderten Plan

1. Öffne **Prüfliste**. Im Beispiel gibt es sechs Hinweise. Als frei gewählte Projektziele sind 950 mm für Türrohöffnungen und 800 mm für Fensterbrüstungen eingestellt. Bei eigenen neuen Projekten sind beide Prüfungen anfangs ausgeschaltet. Du kannst sie rechts ändern und mit 0 ausschalten. Die Rohöffnung sagt allein nichts über den späteren freien Durchgang aus.
2. Wähle bei T-15 **Anpassen …**. Bei einer Änderung von 900 auf 950 mm wandern die Laibungen je 25 mm nach außen. Der Wandanteil sinkt um 0,1050 m² und 0,0126 m³. Gib ein anderes Maß ein, verwirf den Entwurf oder bestätige mit **Öffnung ändern**. **Strg+Z** nimmt die Korrektur zurück.
3. Bei F-23 kannst du die Brüstung anheben. Der Sturz bleibt auf seiner bisherigen Höhe, die Fensterhöhe nimmt ab. Kontrolliere die Vorher-Nachher-Ansicht und prüfe, ob die bisherige niedrige Brüstung beabsichtigt ist. Über **Im Plan zeigen** gelangst du zur einzelnen Öffnung und kannst die Geometrie im Grundriss frei bearbeiten.
4. Öffne **Räume**, **Mengen** und **Öffnungen**. Die Listen und ihre Summen gelten für alle Geschosse. Der Filter grenzt die sichtbaren Zeilen ein. **CSV vollständig** schreibt alle Zeilen mit Semikolon als Feldtrenner. Die Wandmenge beruht auf Achslänge und Höhe abzüglich der Öffnungen. Wandstöße sind nicht korrigiert. Die Geschossdecke und der obere Raum berücksichtigen die Treppenöffnung.

## Mehrsprachige Pläne ausgeben

- **Manuell** änderst du rechts Projekt, Plannummer, Bearbeitung, Datum, Index, Ausgabesprache, Blatt und Maßstab. Prüfe die Vorschau je Geschoss. Bei Platzmangel kannst du einen kleineren Maßstab oder ein größeres Blatt wählen. Das PDF ist für den Druck mit 100 % vorgesehen. Die Zoomanzeige betrifft nur die Vorschau auf dem Bildschirm.
- **Mit der lokalen KI** klickst du im Ausgangsbeispiel unten auf **Ausgabe vorbereiten** oder gibst vorher einen eigenen Auftrag ein. Das Modell schlägt Sprache, Index, Blatt und Maßstab vor. Die App erzeugt zur Kontrolle alle Grundrissblätter. Du kannst die Werte vor der Übernahme ändern. Wenn du zwischenzeitlich das Modell bearbeitest, muss der Vorschlag erneut erstellt werden.
- **Übernehmen** hält den geprüften Planstand fest. **Strg+S** sichert das bearbeitbare Projekt im Format KPLAN einschließlich der letzten 100 Änderungen an der Planausgabe. **Paket speichern …** legt einen neuen Ordner mit einem mehrseitigen PDF, einer IFC4-Datei, drei CSV-Listen, dem deutschen Prüfprotokoll und einem JSON-Manifest an. Keine automatische Übermittlung.
- **DE, IT, EN und FR** betreffen die Plan- und Listenbeschriftungen. Eigennamen bleiben erhalten. Die Oberfläche und das Prüfprotokoll sind deutsch. Das PDF verwendet WinAnsi. Lange Beschriftungen können gekürzt werden. Das Programm meldet nicht darstellbare Zeichen beim Schreiben.

Beispielplan DE (`Test/Europa-DE.pdf`, lokal) · IT (`Test/Europa-01/Plan-A-101-B1-IT.pdf`, lokal) · EN (`Test/Europa-EN.pdf`, lokal) · FR (`Test/Europa-FR.pdf`, lokal) · KI-Vorschlag (`Test/Europa-6-Vorschlag.png`, lokal) · Beispielprojekt B1 zum Öffnen (`Test/Europa.json`, lokal) · Paket (`Test/Europa-01/`, lokal)

## IFC-Abgleich

**Referenz öffnen …** liest eine lokale IFC-STEP-Datei bis 64 MiB ein. Verglichen werden Stückzahlen, GlobalIds und IFC-Klassen. Der Vergleich kann bei zwei Ständen mit identischen Kennungen auch nach einer Maßänderung Gleichstand anzeigen. Er prüft keine Form- oder Eigenschaftsänderungen. Die Referenz bleibt separat. Für das Beispiel kannst du den deutschen Stand A (`Test/Europa-DE.ifc`, lokal) und den italienischen Stand B1 (`Test/Europa-01/Plan-A-101-B1-IT.ifc`, lokal) vergleichen.

Behalte beim Weiterplanen die Projektkennung. Wenn du aus der Vorlage ein eigenes Vorhaben machst, wähle im IFC-Abgleich **Eigene IFC-Kennungen erzeugen** und sichere die neue KPLAN-Datei. Bei älteren Projekten ohne Kennung speichere das Projekt nach dem ersten Öffnen erneut. Wände und Öffnungen behalten ihre Kennungen bei gleichbleibenden Bauteil- und Projekt-IDs. Bei Geschossen, Platten und Treppen spielt die Geschossposition eine Rolle, bei Räumen die begrenzenden Wände. Dadurch können nach Umbauten Kennungen neu entstehen oder weiterverwendet werden.

## Die Treppe ausprobieren

Wechsle oben zu **Treppe** oder drücke im Grundriss **G**. Links steht der Längsschnitt, daneben der Grundriss, rechts alle Maße.

1. **Mit der Maus** ziehst du am türkisfarbenen Punkt die Deckenkante im Schnitt um einen Auftritt nach rechts. Der Ausschnitt wird kleiner, das freie Maß über der letzten überdeckten Stufe sinkt. **Verwerfen** holt den übernommenen Stand zurück.
2. **Mit Zahlen** rechts 19 Steigungen einstellen. Das freie Maß bei 2,100 m lassen und **Einpassen** anklicken. Die App sucht die kleinste Öffnung im Stufenraster für dieses Ziel. Die eingegebenen Werte sind Entwurfsannahmen. Prüfe immer selbst, welche Maße für dein Gebäude gelten.
3. **Mit der lokalen KI** zuerst verwerfen, dann unten **Variante ausarbeiten** wählen. Über **Diktat** kannst du eine eigene Steigungszahl und das freie Maß nennen. Kontrolliere den Text vor dem Absenden. Während der Berechnung kannst du weiterzeichnen. Über **Treppe** oder **G** gelangst du zur Prüfung.
4. Rechts die Laufbreite im Vorschlag von 1,04 auf 1,08 m ändern. Die Öffnung wird 1,16 m breit, da auf jeder Seite 40 mm vorgesehen sind. Prüfe die Änderung der Betonmenge, dann **Übernehmen** oder **Verwerfen**. **Letzte Übernahme** zeigt am Lauf die ursprünglich beauftragten und die endgültigen Werte. **Strg+Z** nimmt die Treppe und ihre Öffnung gemeinsam zurück.
5. Über **Schnitt am Lauf** setzt du die gemeinsame Schnittlinie A–A auf die Treppenachse. **3D-Modell** zeigt den übernommenen Stand mit ausgeblendeter Dachplatte. Die Schaltflächen ganz oben wechseln die Ansicht. Noch offene Vorschläge bleiben beim Wechsel im selben Projekt erhalten. In den Export und die KPLAN-Datei gelangen nur übernommene Änderungen.

Ausgangsmodell (`Test/Treppe.json`, lokal) · KI-Vorschlag (`Test/Treppe-3-Variante.png`, lokal) · Handkorrektur (`Test/Treppe-4-Korrektur.png`, lokal) · 3D (`Test/Treppe-5-Modell.png`, lokal) · Gebäudeschnitt (`Test/Treppe-Schnitt.svg`, lokal) · Ergebnis zum Öffnen (`Test/Treppe-Ergebnis.json`, lokal)

## Selbst platzieren

Erstelle zwei Geschosse oder nutze das Beispiel. Mit **Treppe → Neu zeichnen** im vergrößerten Plan zuerst die Mitte am Antritt, dann am Austritt setzen. Die Achse rastet waagerecht oder senkrecht ein. Ziehe einen der runden Punkte für Länge und Richtung. Das Quadrat in der Mitte verschiebt den ganzen Lauf. Mit **Position und Richtung** kannst du die Koordinaten exakt eingeben. **Austritt** schaltet die kleine Ansicht zum oberen Geschoss um. Im normalen Grundriss öffnet ein Doppelklick auf Lauf oder Ausschnitt die Bearbeitung.

Bei mehreren Geschossen wählst du oben das Geschosspaar. Beende einen offenen Entwurf zuerst. Um einen Lauf zu löschen, **Treppe entfernen und Öffnung schließen** aktivieren und mit **Entfernen** bestätigen. Ein Lauf darf keine Wand schneiden und keine darunterliegende Öffnung überdecken. Eine Änderung der oberen Platte oder der beteiligten Wände während des Auftrags kann den Vorschlag ungültig machen. In diesem Fall verwerfen und neu beauftragen.

Grundriss EG (`Test/Treppe-Plan-0.svg`, lokal) · Deckenöffnung 1. OG (`Test/Treppe-Plan-1.svg`, lokal) · DXF EG (`Test/Treppe-Plan-0.dxf`, lokal) · DXF 1. OG (`Test/Treppe-Plan-1.dxf`, lokal)

## Das ganze Haus ansehen

Über **3D** siehst du beide Geschosse, Bodenplatte, Geschossdecke und Dachplatte. Ziehe das Gebäude zum Drehen. **Kompakt** zeigt die realen Abstände. **Explodiert** zieht die Ebenen zur Ansicht auseinander. Der Schieberegler und der Schalter **Dach** verändern nur die Ansicht. Für die folgenden älteren Versuche kannst du über **Öffnen** das Haus ohne Treppe (`Test/Haus.json`, lokal) laden.

## 15 cm mehr Raumhöhe im Erdgeschoss

1. Wähle rechts **EG → + 15 cm**. Die Vorschau zeigt, was sich mit der lichten Höhe von 3,00 auf 3,15 m verändert. Zwölf Wände wachsen mit, das erste Obergeschoss rückt von +3,330 auf +3,480 m. Das Dach steigt von +6,280 auf +6,430 m.
2. **Übernehmen** setzt die neue Höhe. **Mit KI-Variante** setzt sie ebenfalls und beauftragt zusätzlich den lokalen Agenten mit einer Variante für den Deckenrand im 1. OG. Nur die Variante bleibt vorerst offen. Die Vorgabe für den Versuch lautet 40 mm Trittschalldämmung und 65 mm Estrich. Der Agent soll die betroffenen Schichten ändern und eine offene Frage zur Höhenabstimmung formulieren.
3. Über **Grundriss** im EG weiterzeichnen, etwa mit **L** eine Linie setzen. Öffne anschließend **1 zur Prüfung** und den Anschluss an Wand 42. Prüfe im Detail D05 die Schichten und die Auswirkungen der Änderung. **Verwerfen** verwirft allein den Detailvorschlag. Die zuvor bestätigte Raumhöhe bleibt erhalten.
4. Zum Nachspielen der Handkorrektur **Maße korrigieren** wählen und den Estrich auf 60 mm setzen. Zur **Prüfung** zurückkehren. Mit 15 mm Belag sind es jetzt 115 mm Aufbau auf der gesamten Decke. Nach **Übernehmen** liegt der Fertigfußboden im 1. OG bei +3,485 m, die Dachoberkante bei +6,435 m. **Verlauf** zeigt den Unterschied zum ersten Entwurf. Mit **Strg+Z** lässt sich die Übernahme separat zurücknehmen.
5. Ohne Agenten wählst du im unveränderten Beispiel unten **Manuell**. Alternativ rechts **1. OG → Aufbau von Hand bearbeiten**. Ändere im selben Anschluss die Trittschalldämmung von 35 auf 40 mm. Damit erhältst du dieselbe Änderung am Aufbau.

Gebäude (`Test/Haus-0-Modell.png`, lokal) · Höhenvorschau (`Test/Haus-1-Hoehen.png`, lokal) · Schnitt durch beide Geschosse (`Test/Haus-2-Schnitt.png`, lokal) · Grundriss (`Test/Haus-3-Grundriss.png`, lokal) · Kompakt (`Test/Haus-4-Kompakt.png`, lokal)

## Ein eigenes Gebäude beginnen

Auf **Leeres Blatt** wechseln, mit **R** zwei gegenüberliegende Ecken anklicken und im Grundriss **Gebäude anlegen** wählen. Über **+ Geschoss** kannst du den obersten Grundriss kopieren oder mit einer leeren Ebene und Platte beginnen. Wähle vor dem Zeichnen die gewünschte Ebene. Oben wechselst du zwischen **Grundriss**, **Schnitt**, **Details** und **3D**. **Speichern** hält alle Ebenen gemeinsam in einer KPLAN-Datei fest.

Die erste Plattenkontur folgt den Außenwandachsen. Im Beispiel ergeben sechs Eckpunkte 88 m² und bei 220 mm Plattendicke 19,36 m³ Beton. Verschiebst du später eine Wand, bleibt die Platte eigenständig. Über **Kontur und Eckpunkte** kannst du die Koordinaten einzeln ändern oder die **Kontur aus Wandachsen** neu ableiten. Im obersten Geschoss kannst du die Kontur auch für die Dachplatte verwenden. Die Höhe des fertigen Bodens im EG ist der feste Bezugspunkt ±0,000 m.

Ausgangsmodell (`Test/Haus.json`, lokal) · Korrigiertes Modell mit Verlauf (`Test/Haus-KI.json`, lokal) · D05 (`Test/Haus-Deckenrand.svg`, lokal) · Schnittblatt nach der Korrektur (`Test/Haus-Ergebnis.svg`, lokal)

Lade die JSON-Dateien über **Öffnen**. Nach dem Öffnen gelangst du mit **S** zum Schnitt und über **3D** zum gesamten Gebäude.

## Ein Schnitt, zwei Fenster

Lade Haus.json (`Test/Haus.json`, lokal) über **Öffnen**. Wähle **EG** und dann **Schnitt**. Die Linie A–A trifft die Fenster 19 und 24.

1. Ziehe links am Fenster den kleinen türkisfarbenen Punkt an der Brüstung nach oben. Das Fenster wandert mit. Der Punkt am Sturz ändert die Fensterhöhe. Die Maus arbeitet in Zentimetern, mit Shift in Millimetern. Alternativ rechts den gewünschten Wert eingeben und **Höhen anwenden** wählen.
2. Klicke den großen Kreis **D01** an. Er öffnet die Fensterbank genau dieses Fensters. **D03** führt zum Sturz. Mit **S** kommst du zurück. Das Mausrad zoomt, Ziehen auf eine freie Stelle verschiebt das Blatt. **Pos1** passt es wieder ein.
3. Für einen gemeinsamen Auftrag unten **Im Schnitt** lassen, **Beispiel** wählen und **2 × ausarbeiten** klicken. **Auswahl** beschränkt den Auftrag auf das markierte Bauteil. Ohne Text schlägt das Modell je eine eigene Variante vor. Das Diktat lässt sich vor dem Absenden bearbeiten.
4. Im Grundriss weiterzeichnen. Über **Detailaufträge** oder **zur Prüfung** die einzelnen Ergebnisse öffnen. Du kannst einen Überstand korrigieren, dieses Fenster übernehmen und den anderen Vorschlag verwerfen. Ein Klick auf eine Detailnummer öffnet auch direkt die Prüfung des Bauteils.

Die Prüfung unterscheidet den Vorschlag des Modells, die von Rust berechneten Maße und die offene Frage für die Fachplanung. Im Beispiel ergeben 155 mm Einrückung und 60 mm Überstand zusammen 215 mm waagerechte Strecke. Bei 6° Neigung beträgt der Höhenunterschied 22,6 mm. Änderst du den Überstand auf 65 mm, steigt er auf 23,1 mm. Ob der tatsächliche Anschluss mit dem gewählten System zusammenpasst, bleibt zu prüfen. Die Eingabegrenzen der Software beschreiben nur den Zeichenbereich.

## Die Linie selbst festlegen

Ziehe die rote Linie oder ihre Endpunkte im kleinen Grundriss rechts. **Linie zeichnen** öffnet die große Ansicht für zwei Klicks. Shift richtet die Strecke waagerecht oder senkrecht aus. **Blick umkehren** vertauscht die Enden. Unter **Koordinaten in Metern** kannst du die Punkte genau eingeben. Die Schnittlinie hat ein 5-cm-Raster für die Maus. **Strg+Z** nimmt einen ganzen Zug zurück. Eine gespeicherte Linie erscheint im Grundriss bei aktiver Auswahl. Über **A–A** kannst du sie dort ausblenden.

Der Mittelschnitt folgt zunächst der Mitte der Wandachsen im Grundriss. Sobald du selbst eine Linie festlegst, speichert die Zeichnung ihre beiden Punkte. Nach dem Öffnen einer JSON-Datei führt **S** zum Schnitt. Jede neue Linie ersetzt die vorherige. **Schnittblatt** gibt den Gebäudeschnitt und verknüpfte Anschlusszeichnungen gemeinsam als SVG aus. Entwürfe vor der Freigabe bleiben aus dem Blatt heraus.

Schnitt mit vier Anschlusszeichnungen (`Test/Schnitt.svg`, lokal) · Vergleich nach Änderung der Brüstung (`Test/Schnitt-geaendert.svg`, lokal) · Schräger Schnitt (`Test/EG-2-Diagonal.png`, lokal)

Gespeichertes Testhaus mit Korrektur (`Test/Schnitt-KI.json`, lokal) in der App über **Öffnen** laden. Mit **S** zum Schnitt wechseln und bei Fenster 19 **D01** und **Verlauf** öffnen. Die KI-Frage bezieht sich auf den ursprünglichen Vorschlag von 60 mm. Die übernommenen Maße und die neu berechnete Höhe beziehen sich auf die Korrektur von 65 mm.

## Ein Detail direkt ändern

1. Öffne beim unveränderten Beispiel **D01**. Oben in der Maßkette steht links **45** für den Fensterbanküberstand. Klicke auf die Zahl, tippe **65** und drücke Enter. Du kannst das Maß auch direkt nach rechts ziehen. Ein farbiger Hintergrund markiert geänderte Werte.
2. Klicke auf **Laibung** oder **Sturz**. Ändere die Dämmung von 160 auf 180 mm. Die Wand wird in den zugehörigen Ansichten um 20 mm stärker. Die Rahmenwerte gehören zum einzelnen Fenster, der Wandaufbau zur ganzen Wand und der Bodenaufbau im Gebäudemodell zur gesamten Platte.
3. Rechts unter **Prüfung** siehst du die Änderungen. **Original** und **Vorschlag** unten wechseln den Stand. **Verwerfen** lässt das Modell unverändert. **Übernehmen** schreibt die Änderung ins Modell und in den Verlauf. Strg+Z nimmt die Übernahme als Ganzes zurück.
4. Im Grundriss siehst du die neu ermittelten Raumflächen. Zoome mit dem Mausrad in die übernommene Wand, um ihre Schichten zu sehen. Doppelklick auf ein Fenster oder eine Wand öffnet die Details. Alternativ ein Objekt wählen und **D** drücken.

## Währenddessen die KI beauftragen

**Einzelauftrag.** Im Detail **Fensterbank** unten **Beispiel** wählen. Prüfe den Auftrag und klicke **Parallel ausarbeiten**. Das leere Feld nutzt den jeweiligen Beispielauftrag. Wechsle mit **Weiterzeichnen** in den Grundriss. Setze zum Beispiel mit **L** eine Linie im freien Bereich neben dem Haus. Sobald die KI fertig ist, öffnet **1 zur Prüfung** die Liste. Klicke auf das beauftragte Fenster. Der Vorschlag bleibt getrennt, bis du ihn freigibst.

**Laufende Mitarbeit.** Aktiviere **KI parallel** oder **Detailaufträge → Beim Zeichnen mitarbeiten**. Neu gezeichnete oder geänderte Fenster und Wände werden nach einer kurzen Zeichenpause vorgemerkt. Wände mit Fenstern werden über die Fenster behandelt. Dünne Trennwände unter 165 mm werden nicht automatisch als Außenwände bearbeitet. Beim eigenen Zeichnen die Außenseite der Wand in Zeichenrichtung links anordnen.

Der lokale Modellprozess bearbeitet die vorgemerkten Ziele in Gruppen von bis zu 16 nacheinander. Du arbeitest gleichzeitig am Plan. Beim Start zählt die Auswahl der Bauteile im damaligen Schnitt. Verschiebst du die Linie, bleiben die Aufträge an diesen Bauteilen. Ändert sich die betroffene Wandgruppe, bleibt die Übernahme gesperrt. Wähle **Am aktuellen Stand neu ausarbeiten**. Eine eigene Detailänderung am selben Objekt hat Vorrang. Wenn du **KI parallel** ausschaltest, entfallen automatische Vormerkungen. Ausdrücklich beauftragte Schnitte bleiben in der Liste. Über **Warteliste leeren** und **Auftrag abbrechen** kannst du sie stoppen.

**Speichern** umfasst das Modell mit übernommenen Details und Verlauf. Noch offene Vorschläge, Aufträge und der Rückgängig-Verlauf sind nur während der Sitzung verfügbar. Prüfe sie vor dem Wechsel zu einem anderen Dokument. Die Modell-KI und die Detail-KI teilen sich einen lokalen Rechenplatz.

Alle fünf Details als Vektorgrafik (`Test/Anschluesse.svg`, lokal) · Beispiel mit Handkorrektur zum Öffnen (`Test/Parallel.json`, lokal) · [Prüfnachweise](Pruefung.md)

## In einer Minute selbst zeichnen

1. Oben auf **Leeres Blatt** klicken. **R** drücken und die erste Ecke anklicken. `6;4` tippen und **Enter** drücken. Es entstehen vier einzeln bearbeitbare Wände mit 6 × 4 m Achsmaß.
2. **T** drücken und auf die Mitte einer Wand klicken. **F** setzt ein Fenster auf eine freie Wandstelle. Die Breite stellst du rechts ein.
3. **V** drücken. Eine Wand mit der Maus verschieben oder einen ihrer beiden Griffe ziehen. Öffnungen folgen der Wand. Die Option **Wandanschlüsse mitziehen** hält die unmittelbar angeschlossenen Wandenden zusammen. Du kannst sie im Eigenschaftenbereich einer Wand ausschalten.
4. Eine Wand auswählen und rechts Länge, Winkel, Höhe oder Stärke ändern. Ziehe einen Wert seitlich oder klicke ihn zum Tippen an. **Anwenden** übernimmt die Änderung. **Strg+Z** nimmt sie zurück.
5. Oben auf **3D** klicken und die Ansicht mit gedrückter linker Maustaste drehen. **Grundriss** führt zurück zur Zeichnung. Mit **Speichern** legst du eine lokal wieder bearbeitbare KPLAN-Datei an.

## Den gleichen Arbeitsschritt delegieren

Öffne **Grundriss** im EG des ursprünglichen Beispiels. Wähle die obere, acht Meter lange Wand 1 aus. **Unten auf Beispiel** setzt einen passenden Auftrag in das Eingabefeld. Dieser zweite Weg verändert die Grundrissgeometrie. Du kannst den Text ändern oder einen eigenen Auftrag eintippen.

> Setze in die gewählte Wand mittig ein 2 Meter breites Fenster. Brüstung 0,90 m, Höhe 1,50 m. Sonst nichts ändern.

1. **Auswahl #1** übergibt der KI die Wand und ihre Öffnungen. Für einen Entwurf über mehrere Wände wähle **Gesamter Plan**. Ist nichts ausgewählt, gilt der ganze Plan.
2. **Vorschlag erstellen** startet das lokale Modell. Bei diesen allgemeinen Grundrissaufträgen machen Änderungen am Plan die ausstehende Antwort ungültig. Die feinere Prüfung auf Ebene einzelner Wandgruppen gilt für die Detail-KI.
3. Im Beispiel muss das neue Fenster auf der acht Meter langen Wand von X = 3 bis X = 5 reichen. Vergleiche **Original** und **Vorschlag**. Wähle rechts das Fenster, ändere etwa die Breite und klicke auf **Anwenden**. Bis hierhin ändert sich nur der Vorschlag.
4. **Übernehmen** ändert den Plan in einem Schritt. **Verwerfen** lässt ihn unverändert. **Strg+Z** nimmt auch eine bereits übernommene Änderung zurück. Die Liste zeigt mitbewegte und entfernte Objekte. Unter **Originalbefehle** stehen die auf den Gesamtplan übertragenen Befehle vor manuellen Korrekturen.

Manuell geht dasselbe mit **F**, Breite **2,00 m**, dann Klick auf den Fangpunkt **Mitte** der oberen Wand. Die Vorgaben sind 1,50 m Höhe und 0,90 m Brüstung. Bei einem zweiten Versuch zuerst das zuvor eingesetzte Fenster entfernen oder rückgängig machen.

**Diktat** öffnet das Standardmikrofon erst nach einem Klick für einen Satz, höchstens acht Sekunden. Die Aufnahme bleibt im Arbeitsspeicher. Lokales Whisper setzt den Text in die Eingabe. Kontrolliere besonders Zahlen, Einheiten und Richtung. Diktat löst selbst keinen Zeichenbefehl aus.

## Zeichnen und navigieren

| Eingabe | Wirkung |
| --- | --- |
| G | Treppe im mehrgeschossigen Haus öffnen |
| S, D | Schnitt A–A öffnen, Detail der Auswahl öffnen |
| W, R | Wandzug oder Raum aus vier Wänden |
| T, F | Tür oder Fenster mit Bezug zur Wand |
| L, K, M | Linienzug, Kreis oder Abstand zwischen zwei Punkten |
| E, A | Leuchte oder Luftauslass als Symbol |
| V, Entf | Auswählen und bearbeiten, ausgewähltes Objekt entfernen |
| Mausrad, mittlere Maustaste, H | Am Zeiger zoomen, Ausschnitt verschieben, Handwerkzeug |
| Pos1 | Zeichnung einpassen |
| Umschalt, F8 | Auf eine Achse beschränken, Orthogonalmodus umschalten |
| Alt | Punktfang beim Zeichnen vorübergehend aussetzen |
| Esc, rechte Maustaste | Laufenden Zug beenden, erneut für die Auswahl |
| Strg+Z, Strg+Y | Rückgängig, Wiederholen |
| Strg+N, Strg+O, Strg+S | Leeres Blatt, Öffnen, Speichern |

Für Längen und Winkel ist kein Eingabefeld nötig. Klicke den Anfangspunkt, zeige die Richtung, tippe `3,25` und drücke Enter. `5<30` zeichnet fünf Meter bei 30° im Uhrzeigersinn. `4;-2` geht vier Meter nach rechts und zwei nach oben. `=4;2` setzt den absoluten Punkt X = 4 und Y = 2. Die Zeichnung rechnet in Metern, X nach rechts und Y nach unten. Die Maße beziehen sich auf Wandachsen.

## Was bereits funktioniert

- 2D-Zeichnung, 3D-Vorschau und Eigenschaften benutzen dieselben Objekte. Die Ansicht zeigt die Geometrie unmittelbar nach dem Übernehmen.
- Der Zeichenkern prüft unter anderem die Lage von Öffnungen in ihrer Wand, die Höhe und Überschneidungen zwischen Öffnungen. Verwirft der Kern eine Änderung, bleibt der vorige Stand erhalten.
- Der Fang erkennt Enden, Mittelpunkte, Schnittpunkte, Kanten und Raster. Frei gezeichnete Grundrissmaße bleiben eigene Objekte und müssen nach Änderungen geprüft werden. Der Gebäudeschnitt leitet seine Maßketten und Höhen aus der Geometrie ab.
- **Export** schreibt die aktive Ebene als 2D-DXF in Metern mit nach oben gerichteter Y-Achse oder einen SVG-Plan. Maße werden als Text ausgegeben. Zum Weiterarbeiten in KIONOV.plan immer zusätzlich im Format KPLAN speichern.
- Die Anwendung prüft alle fünf Sekunden, ob ein lokaler Arbeitsstand unter `Lokal/Arbeitsstaende` nötig ist. Änderungen seit dem letzten Stand können bei einem Absturz verloren gehen. Speichere das Projekt explizit mit **Strg+S**. Die Projektdatei enthält das übernommene Modell. Der Arbeitsstand kann zusätzlich die Detailwarteschlange und Entwürfe enthalten. Andere offene Vorschauen werden verworfen. Rückgängig reicht bis zu 100 Änderungen in derselben Sitzung.

## Grenzen dieser Version

Der gemeinsame Geschossstapel erlaubt bis zu 512 Ebenen einschließlich Keller und Zwischengeschossen. Die bisherige Höhenprobe deckt einen Stapel mit zwölf Geschossen ab. Der einfache Kellerkörper in älteren Studien bleibt erhalten. Pro Zeichengeschoss bleibt eine Regelplatte vorhanden. Freie Platten und Podesttreppen werden in den ergänzenden Modellwerkzeugen bearbeitet. Gerade Regelwände und achsbezogene Öffnungen bilden die Grundlage für Raumerkennung und Details. Die Raumerkennung sucht geschlossene Wandzüge und berechnet die Fläche an den Innenkanten. Wo dieser Versatz scheitert, wird die Achsfläche ausgewiesen oder die Fläche bei komplexen Innenhöfen ausgelassen. Kleine Räume erhalten erst beim Hineinzoomen einen Stempel. Die Werte sind geometrische Entwurfsmaße. Die Berechnung ermittelt keine normgerechte Wohn- oder Nutzfläche.

Die fünf Detailarten sind parametrische Konstruktionsstudien mit Festlegungen wie Dreifachglas, schematischem Rahmenprofil, Aluminiumfensterbank und Parkett. Am Sockel erhalten die Dämmplatten unter und neben der Bodenplatte dieselbe Dicke. Am Deckenrand folgt der Deckenputz dem Innenputz. Das 3D-Modell zeigt Hauptgeometrie, Wandstärken und Öffnungen. Die feineren Bauteilschichten und Anschlüsse sind in den 2D-Details ausgearbeitet. Die SVG-Serie hat keinen festen Druckmaßstab.

Je Zeichnung gibt es eine freie, gerade Schnittlinie für alle Ebenen. Die Detailauswahl und die verknüpften Zeichnungen auf dem Schnittblatt beziehen sich auf die aktive Ebene. D04 zeigt den Sockel im EG, D05 den Deckenrand im Obergeschoss. In einer einfachen Zeichnung ohne Geschosse bleiben Boden und Decke schematisch. Bei Platzmangel entfallen einzelne Beschriftungen. Für Türen und dünne Innenwände gibt es keine Detailvorlagen.

Leitungsnetze verwenden geradlinige 3D-Abschnitte, angenommene Querschnitte und Entwurfswerte. Die Planung ersetzt keine Auslegung oder Fachprüfung. Es gibt keine native Bearbeitung von Revit- oder Allplan-Dateien. Der IFC-Import ist auf eindeutig erkennbare Geometrien begrenzt. Die direkte Gegenprobe in Blender, Revit und Allplan ist noch offen. Befestigung, Abdichtung, Wärmebrücken, Tragwerk und Brandschutz bleiben in der Verantwortung der Fachplanung. Die Anwendung schreibt nichts nach Core oder GRAT.

### Weitere Unterlagen

- [Entwurfsentscheidungen und nächste Ausbaustufe](Entwurf.md)
- [Lokaler Build und Prüfnachweise](Pruefung.md)
- Grundriss (`Test/NG-5-Grundriss.png`, lokal) · Fensterbank (`Test/NG-0-Fensterbank.png`, lokal) · KI-Prüfung (`Test/NG-6-Vorschlag.png`, lokal)
