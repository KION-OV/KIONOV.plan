# IFC-12 · IDS-Prüfung

**Stand 23. Dezember 2026:** Übersetzt. 40 Tests dieses Pakets bestanden im gemeinsamen Release-Lauf aller Pakete am 23. Dezember 2026, kein Fehler. Danach kamen Klassifikation, Material und Beziehungen dazu. Dieser Teil und seine Tests sind geschrieben, aber noch nicht übersetzt und nicht ausgeführt. Der Praxistest fehlt.

KIONOV.plan liest Anforderungen nach IDS 1.0 und vergleicht sie mit einer IFC-Datei. Die Prüfung steht unter **IFC überlagern → IDS**. Sie betrachtet Klassen, Attribute, Eigenschaften, Mengen, Einheiten, Klassifikationen, Materialien und die Zugehörigkeit zu einem Ganzen. Sie ist kein zertifiziertes IDS-Prüfwerkzeug und ersetzt keine fachliche Freigabe.

Geprüft wird immer genau ein Modell, entweder das eigene oder eine einzelne geöffnete Referenz. Prüfungen über mehrere Fachmodelle hinweg gehören zu KIONOV.coordinate.

## Fünf Ergebnisse

| Ergebnis | Bedeutung |
|---|---|
| Erfüllt | Die Angabe ist da und passt zum Sollwert |
| Verletzt | Die Angabe ist da, aber Wert, Datentyp oder Klasse weichen ab. Auch eine verbotene Angabe zählt dazu |
| Fehlt | Eigenschaftssatz, Eigenschaft, Wert oder ein gefordertes Bauteil fehlt |
| Nicht unterstützt | Die Regel liegt außerhalb des Umfangs. Der Grund steht dabei |
| Ungeklärt | Die Regel ist prüfbar, die IFC-Datei lässt aber keine eindeutige Antwort zu, zum Beispiel ohne Einheit |

Eine Spezifikation gilt nur als erfüllt, wenn keine Regel nicht unterstützt oder ungeklärt blieb. Sonst heißt sie „nicht vollständig prüfbar“. Eine optionale Spezifikation ohne passendes Bauteil heißt „kein Bauteil betroffen“.

## Unterstützte Teile

| Teil der IDS | Unterstützt | Nicht unterstützt |
|---|---|---|
| Klasse (`entity`) | Genaue Klasse, Auswahl, Muster. Vordefinierter Typ vom Bauteil, sonst vom Typobjekt. Eigene Bezeichnung bei USERDEFINED | Klassen außerhalb von IfcObjectDefinition, abstrakte Klassen, Klassen eines anderen Schemas. Unterklassen zählen nach IDS nicht mit |
| Attribut (`attribute`) | Texte, Auswahlwerte, Wahrheitswerte, ganze Zahlen. Längen bei OverallHeight, OverallWidth, Elevation, RefElevation, ElevationOfRefHeight und ElevationOfTerrain | Sollwerte zu Verweisen und Listen. Andere Kommazahlen bleiben ungeklärt, weil die Datei keinen Datentyp nennt |
| Eigenschaft (`property`) | Einzelwert, Auswahl, Liste, Tabelle, Wertebereich. Angaben am Bauteil gehen denen am Typ vor | Zusammengesetzte Eigenschaften, Verweise und vordefinierte Eigenschaftssätze. Sie bleiben ungeklärt |
| Mengen | Länge, Fläche, Volumen, Anzahl, Gewicht, Zeit, Zahl | Zusammengesetzte Mengen |
| Klassifikation (`classification`) | System und Code an derselben Zuordnung. Der Code zählt samt allen Obergruppen | `uri` wird nicht geprüft. Der Name einer Klassifikation zählt nicht als Code. `IfcClassificationNotation` aus IFC2X3 bleibt ungeklärt |
| Material (`material`) | Name und Kategorie von Material, Schicht, Profil und Bestandteil, dazu der Name des Aufbaus | `uri` wird nicht geprüft. Materialien der Einzelteile zählen nach IDS 1.0 nicht für die Baugruppe |
| Beziehung (`partOf`) | Zusammensetzung, Gruppe, räumliche Zuordnung, Verschachtelung und Öffnung, auch über mehrere Stufen. Klasse und vordefinierter Typ des Ganzen | Andere Beziehungen und optionale Vorgaben, die IDS 1.0 nicht vorsieht. Abstrakte oder unbekannte Klasse des Ganzen |
| Verbindlichkeit | Pflicht, optional und verboten je Regel und je Spezifikation | Andere Anzahlen und Kombinationen, die IDS 1.0 nicht zulässt |
| Einfacher Wert | Text, Zahl, Wahrheitswert. Texte mit Groß- und Kleinschreibung | Leerer Sollwert, Zahl mit Komma |
| Einschränkung | Auswahl, Muster, Textlänge, untere und obere Grenze | `totalDigits`, `fractionDigits`, `whiteSpace` |
| Muster | Zeichen, Punkt, Klassen, Bereiche, `\d` (nur 0 bis 9), `\s`, Gruppen, Alternativen, Wiederholungen | `\p`, `\w`, `\i`, `\c`, abgezogene Klassen, `^` und `$` als Anker |
| IFC-Version | Abweichung erscheint als Hinweis | Ausschluss wegen der Version. Die IDS behandelt sie als Metadatum |

### Klassifikation, Material und Beziehung

- Eigenes Material ersetzt das Material des Typs. Eine eigene Klassifikation ersetzt die des Typs nur im selben System.
- Nennt eine Beziehungsregel keinen Weg, zählen alle fünf Beziehungen, auch gemischt. Mit Weg muss die ganze Kette aus dieser Beziehung bestehen. Das Ganze zählt nie als Teil seiner selbst.
- Hat eine zugeordnete Klassifikation kein benanntes System, fehlt bei einer Pflicht die Angabe. Eine optionale Vorgabe ist verletzt, so auch in den Prüffällen von buildingSMART. Ein Verbot bleibt ungeklärt.
- Verweist eine Zuordnung auf einen unpassenden Eintrag, laufen Obergruppen im Kreis oder ist eine Kette zu lang, bleibt das Ergebnis ungeklärt. Ausgenommen ist ein Treffer im lesbaren Teil.
- Eine optionale Vorgabe für Klassifikation oder Material ohne Sollwert enthält nichts Prüfbares und gilt als nicht unterstützt.
- Geprüft werden nur Objekte und ihre Typen. Materialien oder Profile als eigener Geltungsbereich, etwa `IFCMATERIAL`, gelten als nicht unterstützt.

## Einheiten

Sollwerte stehen in IDS in SI. Istwerte rechnet das Programm aus der Einheit an der Eigenschaft oder aus der Projekteinheit um. Unterstützt sind SI-Einheiten mit Vorsatz, Umrechnungseinheiten und abgeleitete Einheiten. Grad Celsius wird in Kelvin umgerechnet.

- Fehlt eine Einheit, ist sie doppelt oder passt sie nicht zum Datentyp, bleibt das Ergebnis ungeklärt. SI wird nicht stillschweigend angenommen.
- Bei Gleichheit gilt die Rundungstoleranz der IDS: 1e-6 relativ zuzüglich 1e-6 fest. Sie ist keine Bautoleranz.
- Grenzwerte gelten ohne Toleranz. 2800 mm werden durch 1000 geteilt, damit genau 2,8 m entstehen.
- Die Bestandteile einer abgeleiteten Einheit werden multipliziert, ihre Dimension aber nicht gegen die angegebene Art geprüft.
- Schallpegel ohne Projekteinheit gelten als Dezibel. Geldbeträge werden nicht verglichen.

Der eigene IFC-Export nennt Einheiten für Länge, Fläche, Volumen und Winkel. Ein Sollwert zum U-Wert bleibt dort deshalb ungeklärt. Ob ein U-Wert angegeben ist, lässt sich prüfen.

## Fremde Dateien

IDS-Dateien werden nur im Speicher gelesen. Verweise nach außen werden nicht geöffnet.

| Grenze | Wert |
|---|---|
| Dateigröße | 2 MiB, nur UTF-8 |
| Verschachtelung | 32 Ebenen |
| Elemente | 30.000 |
| Text und Attribut | je 8 KiB |
| Dokumenttyp und eigene Entitäten | werden abgewiesen |
| Spezifikationen | 256 mit je 64 Angaben |
| Auswahlwerte | 2.000 je Regel |
| Muster | 500 je Datei, ohne Rückverfolgung ausgewertet |
| Material und übergeordnete Objekte | je 2.000 Einträge |
| Obergruppen einer Klassifikation | 64 Stufen |
| Beziehungen zwischen Bauteilen | 2 Millionen Verweise |
| Prüfschritte | 5 Millionen, danach „nicht vollständig prüfbar“ |
| Ergebnisliste | 20.000 offene und 5.000 erfüllte Zeilen. Die Zähler bleiben vollständig |

Für die IFC-Datei gelten die vorhandenen Grenzen der Inventur.

## Oberfläche

- Die Liste zeigt offene Punkte zuerst. Filter nennen Ergebnis und Anzahl, die Farbe ist nie die einzige Kennzeichnung.
- Ein Klick auf eine Zeile stellt das Bauteil in 3D frei.
- **Im Grundriss zeigen** schließt die Referenzen, wechselt das Geschoss und wählt das Bauteil aus. Das geht nur beim offenen Projekt, für Wände, Türen, Fenster, Leuchten und Luftauslässe. Geschosse und Decken führen zum Geschoss.
- IDS, Filter und Auswahl bleiben für die Rückkehr erhalten, solange das Projekt offen ist.
- Offene Änderungen an den Referenzen verhindern den Sprung. Die Meldung nennt den nächsten Schritt.

Das Projekt speichert weiterhin nur einfache Pflichtwerte je Klasse aus IFC-07. Jede andere IDS gilt für die laufende Sitzung und muss danach neu geladen werden. Die Oberfläche sagt das beim Laden.

## Prüffälle

Diese Fälle bestanden im Lauf vom 23. Dezember 2026. Die Daten sind synthetisch.

| Bereich | Fälle | Datei |
|---|---|---|
| Fünf Ergebnisse | Je ein Fall an derselben Wand. Nicht unterstützte Teile neben einer erfüllten Regel | `src/ids/tests.rs` |
| Einheiten | 2800 mm = 2,8 m, 10 ft = 3,048 m, 1.000.000 mm² = 1 m², 20 °C = 293,15 K, 1,5 kN = 1500 N, U-Wert aus drei Teilen | `src/ids/tests/einheiten.rs` |
| Grenzfälle der Einheiten | Genau auf der Grenze, knapp daneben, fehlend, doppelt, falsche Art, Verweis auf sich selbst | `src/ids/tests/einheiten.rs` |
| Mengen | 6 m · 2,8 m abzüglich 1,6 m · 1,3 m = 14,72 m². Falsche Mengenart | `src/ids/tests/einheiten.rs` |
| Verbindlichkeit | Optional und verboten mit fehlendem, leerem, richtigem und falschem Wert | `src/ids/tests/regeln.rs` |
| Mehrfachwerte | Liste, Auswahl, Tabelle, zwölf Wertebereiche | `src/ids/tests/regeln.rs` |
| Typ und Bauteil | Vererbung, Vorrang des Bauteils, vordefinierter und eigener Typ | `src/ids/tests/regeln.rs` |
| Geltungsbereich | Pflicht, optional, verboten, unklar, unbekannte und abstrakte Klasse | `src/ids/tests/regeln.rs` |
| Fremdes XML | Größe, Tiefe, Elementzahl, Entitäten, beschädigte Datei, 15 unzulässige Regeln | `src/ids/tests/lesen.rs` |
| Muster | Ganzer Text, viele Wege, zu große und unbekannte Muster | `src/ids/tests/lesen.rs` |
| Sprung | Alle Bauteile eines zweigeschossigen eigenen Exports, fremde Kennung | `src/ids/tests/sprung.rs` |
| Oberfläche | Fünf fehlende Werte an Wand 27, Fensterprofil am eigenen Export, Sprung mit offenen Änderungen, Rückkehr | `src/referenzen/ids/tests.rs` |

### Geschrieben, noch nicht ausgeführt

Die neuen Fälle stehen in `src/ids/tests/bezuege.rs`. In `src/ids/tests.rs` und `src/ids/tests/lesen.rs` haben sich drei Tests geändert, weil Material und Beziehungen jetzt geprüft werden. Sie brauchen einen neuen Lauf.

| Bereich | Fälle |
|---|---|
| Material | Einzelnes Material, Liste, Schichten, Profile und Bestandteile. Je Name als Pflicht, optional und verboten |
| Material, Grenzfälle | Kein Material, leerer Aufbau, falscher Verweis, Liste mit sich selbst, Vorrang vor dem Typ |
| Klassifikation | System und Code, Obergruppe, falscher Code, anderes System, Vorrang vor dem Typ je System, IFC2X3 |
| Klassifikation, Grenzfälle | Nur das System zugeordnet, System ohne Namen, Kreis, falscher Verweis |
| Beziehung | Alle fünf Wege, mehrere Stufen, gemischte Kette, eigener Typ des Ganzen, Nutzung als Geltungsbereich |
| Beziehung, Grenzfälle | Kreis, falscher Verweis, abstrakte und unbekannte Klasse, auch bei einem Verbot |
| Gegenprobe | Jedes Fenster und jede Tür des eigenen zweigeschossigen Exports gehört zu einer Wand und zum Gebäude. Die Anzahl kommt aus dem Plan |
| Unzulässige Regeln | Fehlendes System, fehlendes Ganzes, fremde Beziehung, optionale Beziehung, leerer Sollwert |

Die Regellogik wurde vorab mit einem getrennten Python-Nachbau an 88 der 90 Prüffälle verglichen, die buildingSMART zu Klassifikation, Material und Beziehung veröffentlicht. Alle 88 stimmten überein. Ausgelassen sind ein Fall mit `IFCMATERIAL` als Geltungsbereich und ein ausdrücklich ungültiger Fall. Der Vergleich bestätigt die Regeln, nicht den Rust-Code.

Mit den offiziellen Dateien läuft `prueffaelle_von_buildingsmart`, wenn `KIONOV_IDS_PRUEFFAELLE` auf deren Ordner `Tests` zeigt. Ohne diese Angabe prüft der Test nichts.

Ausführen im Ordner `Plan-Rust`:

```powershell
cargo test ids::
```

## Quelle der Regeln

Grundlage sind Schema und Anleitung der IDS 1.0 im öffentlichen Repository [buildingSMART/IDS](https://github.com/buildingSMART/IDS), Zweig `development`, Commit `600ff43819c98de7d5e7a541f63eee65929a18c4`, gelesen am 23. Dezember 2026. Die Prüffälle hier sind eigene Beispiele. Die offiziellen Testdateien sind nicht enthalten und mit dem Programm noch nicht ausgeführt.

## Offen

- Klassifikation, Material und Beziehungen übersetzen und alle Tests ausführen.
- Die Oberfläche am laufenden Programm ansehen.
- Die offiziellen IDS-Testdateien mit dem Programm prüfen, auch die zu Klassen, Attributen und Eigenschaften.
- Zuordnung neuer Klassen zu IFC2X3, zum Beispiel IFCAIRTERMINAL zu IFCFLOWTERMINAL.
- Vollständige IDS im Projekt speichern.
- Export des Prüfergebnisses, etwa als BCF-Thema.
- Die IDS-Prüfung setzt eine Quelle voraus, deren Geometrie der Referenzdialog lesen kann.
