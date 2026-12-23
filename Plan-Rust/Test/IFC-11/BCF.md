# BCF-Aufgaben in 2.1 und 3.0

**Ziel** Ein BCF-Paket aus einem anderen Programm lässt sich öffnen, bearbeiten und zurückgeben. Dabei bleiben Elementbezüge und unbekannte Inhalte erhalten.

**Stand 23. Dezember 2026** Übersetzt. 21 Tests dieses Pakets bestanden im gemeinsamen Release-Lauf aller Pakete am 23. Dezember 2026, kein Fehler. Das Öffnen in einem fremden Programm ist noch nicht geprüft.

## Umfang

| Baustein | Aufgabe |
|---|---|
| [paket.rs](../../src/bcf/paket.rs) | Aufbau beider Schemaversionen, Lesen, Schreiben, Gegenprobe |
| [aendern.rs](../../src/bcf/paket/aendern.rs) | Status, Kommentar und neues Thema über `Paket::anwenden` |
| [baum.rs](../../src/bcf/baum.rs) | XML-Baum, der unbekannte Elemente, Namensräume, CDATA und Kommentare behält |
| [blick.rs](../../src/bcf/blick.rs) | Blickpunkt in die Kamera der 3D-Ansicht und zurück |
| [bezug.rs](../../src/bcf/bezug.rs) | IFC-GlobalId zu Geschoss und Bauteil |
| [fenster.rs](../../src/bcf/fenster.rs), [zeichnen.rs](../../src/bcf/fenster/zeichnen.rs) | Bereich „BCF-Aufgaben“ |

Im Programm waren ein begrenzter ZIP-Leser und -Schreiber sowie `xml-rs` schon vorhanden. Beides wird verwendet, eine neue Abhängigkeit kommt nicht dazu. Der vorhandene XML-Baum verwirft Namensräume und gemischten Inhalt, deshalb gibt es für den Rückweg einen eigenen. Das ältere BCF-Profil unter „IFC überlagern“ bleibt unverändert.

Ein Paket behält seine Version. Unveränderte Dateien gehen bytegleich zurück. Ein geändertes Thema wird aus dem gelesenen Baum neu geschrieben. Vor dem Ersetzen der Zieldatei liest die Gegenprobe das neue Paket und vergleicht Dateiliste, Themen, unbeteiligte Dateien und alle IFC-Kennungen. Weicht etwas ab, bleibt die bisherige Datei stehen.

## Bedienung

1. Mit **Strg+K** nach **BCF-Aufgaben** suchen und **Paket öffnen …** wählen.
2. Links ein Thema wählen. Rechts stehen Status, Bauteile, Blickpunkte und Kommentare. Kennungen ohne Gegenstück im offenen Projekt sind als nicht zugeordnet bezeichnet.
3. Den **Status** ändern oder einen **Kommentar** ergänzen. In 3.0 stehen die Statuswerte aus `extensions.xml` zur Wahl. In 2.1 sind es Offen, In Arbeit, Erledigt und alle Werte aus dem Paket.
4. Unten steht die letzte Änderung, die ganze Liste erscheint beim Überfahren. **Zurücknehmen** geht schrittweise zurück.
5. **In 3D zeigen** wählt das erste zugeordnete Bauteil und stellt den Blick ein. Das Paket bleibt dabei geöffnet.
6. **Speichern unter …** schreibt das Paket.

**Neue Aufgabe** legt zum gewählten Bauteil ein Thema mit Modellbezug und Blickpunkt an. Ohne geöffnetes Paket ist die Schemaversion wählbar. Das Projekt selbst ändert sich durch keinen dieser Schritte.

## Prüfpakete

[Fremd-2.1.bcfzip](Fremd-2.1.bcfzip) und [Fremd-3.0.bcf](Fremd-3.0.bcf) sind synthetisch. [Erzeugen.py](Erzeugen.py) schreibt sie ohne Bezug zum Programmcode. Zwei Läufe ergaben bytegleiche Dateien, und Python las Archiv und XML fehlerfrei. Gegen die amtlichen XSD-Dateien wurden sie nicht geprüft. Die Elemente mit dem Präfix `pruef` liegen absichtlich außerhalb der Schemas.

Je Paket gibt es zwei Themen, zwei Kommentare, einen parallelen und einen perspektivischen Blickpunkt, Auswahl, Sichtbarkeit, Einfärbung, Schnittebene, Vorschaubild und eine unbekannte Datei.

## Prüffälle

Alle Fälle bestanden. Sie stehen in [tests.rs](../../src/bcf/tests.rs) und [fenster/tests.rs](../../src/bcf/fenster/tests.rs).

| Prüffall | Erwartung |
|---|---|
| Abnahme je Version | Status ändern, schreiben, wieder einlesen. Alle sieben IFC-Kennungen sind vorhanden, gezählt durch reine Textsuche. Unbekannte Elemente bleiben, übrige Dateien sind bytegleich |
| Gegenprobe | Eine ausgetauschte Kennung wird erkannt |
| Kommentar | Stelle nach Schema, in 2.1 unter `Markup`, in 3.0 unter `Topic/Comments` |
| Statuswerte | In 3.0 nur Werte aus `extensions.xml` |
| Ungültige Änderung | Paket bleibt unverändert |
| Neues Paket je Version | Kamera und Bauteilbezug kommen gleich zurück, `AspectRatio` nur in 3.0 |
| Feindliche Pakete | Pfade nach außen, doppelte Namen und Themen, falsche Version, zu große und beschädigte Einträge werden abgewiesen |
| XML-Grenzen | Dokumenttyp, eigene Entitäten, Tiefe, Anzahl, Größe und Kodierung |
| Kamera | Von Hand gerechneter Blick unter 45 Grad und 11,547 m Bildhöhe bei 60 Grad aus 10 m. Dazu senkrecht, von unten, gerollt und 25 Hin- und Rückwege |
| GlobalId | Wände und Fenster beider Geschosse gegen die Zeilen des IFC-Exports |
| Oberfläche | Zeichnen in zwei Größen, Zurücknehmen, Speichern und erneutes Öffnen |

### BCF-Themen im Baustellenpaket

**Geschrieben, noch nicht ausgeführt.** Das Baustellenpaket bildete die GlobalId eines Bauteils anders als der IFC-Export. BCF-Themen fanden deshalb ihr Blatt nicht. Paket und Export verwenden jetzt dieselbe Kennung. Ein Paket, das schon übergeben und registriert ist, behält seine bisherige Zuordnung, damit Rückmeldungen dazu weiter passen.

| Prüffall in [tests.rs](../../src/baustelle/tests.rs) | Erwartung |
|---|---|
| `bauteile_im_paket_tragen_die_globalid_des_ifc_exports` | Alle Wände, Türen und Fenster des Beispielprojekts gegen die Zeilen des IFC-Exports, auch mit neu vergebener Kennung |
| `paket_mit_drei_eintragstypen_und_zwei_ausgaben` | Das Thema zur Tür liegt auf dem richtigen Blatt. Die Kennung stammt aus dem Export |
| `schon_uebergebenes_paket_bleibt_unveraendert` | Erneutes Erstellen ergibt dasselbe Paket. Jede andere Abweichung bleibt ein Widerspruch |

## Grenzen

| Bereich | Grenze |
|---|---|
| ZIP | 32 MiB insgesamt, 4 MiB je Datei, 600 Einträge, Namen bis 512 Byte. Nur Store und Deflate. Kein Zip64, keine Verschlüsselung, kein mehrteiliges Archiv. Bei mehr als 600 Einträgen lautet die Meldung „Mehrteiliges oder ungültiges BCF-Paket“ |
| XML | Nur UTF-8, 2 MiB je Datei, 30.000 Elemente, 48 Ebenen, 80 Attribute. Kein Dokumenttyp und keine eigenen Entitäten |
| Paket | 100 Blickpunkte je Thema. Nichts wird auf die Platte entpackt |
| Schreibweise | In einem geänderten Thema können sich Anführungszeichen, leere Elemente, Zeichenverweise, wiederholte Namensraumangaben und Leerraum außerhalb der Wurzel ändern. Der Inhalt bleibt gleich |
| Versionen | Nur 2.1 und 3.0, keine Umwandlung |
| Kamera | Die 3D-Ansicht projiziert parallel, blickt von oben und rollt nicht. Perspektive, Untersicht und Rollwinkel werden genähert und im Hinweis genannt |
| Lage | Es gilt das lokale IFC-Koordinatensystem dieses Projekts. Georeferenz und abweichende Modellnullpunkte werden nicht umgerechnet |
| Zuordnung | Wände, Türen, Fenster, Leuchten und Luftauslässe sind wählbar. Geschoss, Decke, Dach und Treppe werden benannt. Alles andere bleibt als Kennung stehen |
| Neue Aufgabe | Nur zu einem wählbaren Bauteil. Der Blickpunkt übernimmt die Richtung der 3D-Ansicht, der Ausschnitt richtet sich nach dem Bauteil |
| Anzeige | Schnittebenen, Sichtbarkeit und Einfärbung bleiben im Paket, wirken aber nicht auf die Ansicht. Als Vorschau erscheinen nur PNG bis 2048 Punkte |
| Benutzerliste | Der Name aus dem Projekt wird nicht mit `Users` in `extensions.xml` abgeglichen |

## Offene Punkte

1. **Gemeinsamer Bau und Testlauf.** Erledigt am 23. Dezember 2026.
2. **Öffnen in einem Fremdprogramm.** Dafür aus dem Beispielhaus eine IFC-Datei exportieren und zu einer Wand je eine Aufgabe in 2.1 und 3.0 anlegen. IFC und BCF in einem unabhängigen Programm öffnen, das die jeweilige Version unterstützt. Zu prüfen sind Titel, Status, Umlaute, das ausgewählte Bauteil und der Blick. Dort den Status ändern, einen Kommentar ergänzen, speichern und das Paket hier wieder öffnen. Programm, Version und Abweichungen festhalten. Bis dahin ist die Verträglichkeit mit anderen Programmen nicht belegt.
3. **Prüfung gegen die amtlichen Schemas.** Selbst angelegte Pakete beider Versionen mit den XSD-Dateien von buildingSMART prüfen.
4. **Anbindung des KI-Agenten.** Alle Änderungen laufen bereits über `Paket::anwenden`. Ein Werkzeug für den KI-Agenten fehlt noch.
5. **Sichtprüfung** des Bereichs am laufenden Programm nach dem KIONOV-Designstandard.
