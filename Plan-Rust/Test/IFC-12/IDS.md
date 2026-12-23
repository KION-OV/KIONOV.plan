# IFC-12 · IDS-Prüfung

**Stand 23. Dezember 2026:** Code und Prüffälle sind geschrieben, aber noch nicht kompiliert und nicht ausgeführt. Dieser Bericht nennt deshalb keine Ergebnisse.

KIONOV.plan liest Anforderungen nach IDS 1.0 und vergleicht sie mit einer IFC-Datei. Die Prüfung steht unter **IFC überlagern → IDS**. Sie betrachtet Klassen, Attribute, Eigenschaften, Mengen und Einheiten. Sie ist kein zertifiziertes IDS-Prüfwerkzeug und ersetzt keine fachliche Freigabe.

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
| Klassifikation, Material, Beziehung (`partOf`) | | Immer als nicht unterstützt ausgewiesen |
| Verbindlichkeit | Pflicht, optional und verboten je Regel und je Spezifikation | Andere Anzahlen und Kombinationen, die IDS 1.0 nicht zulässt |
| Einfacher Wert | Text, Zahl, Wahrheitswert. Texte mit Groß- und Kleinschreibung | Leerer Sollwert, Zahl mit Komma |
| Einschränkung | Auswahl, Muster, Textlänge, untere und obere Grenze | `totalDigits`, `fractionDigits`, `whiteSpace` |
| Muster | Zeichen, Punkt, Klassen, Bereiche, `\d` (nur 0 bis 9), `\s`, Gruppen, Alternativen, Wiederholungen | `\p`, `\w`, `\i`, `\c`, abgezogene Klassen, `^` und `$` als Anker |
| IFC-Version | Abweichung erscheint als Hinweis | Ausschluss wegen der Version. Die IDS behandelt sie als Metadatum |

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

Alle Fälle sind geschrieben und noch nicht ausgeführt. Die Daten sind synthetisch.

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

Ausführen im Ordner `Plan-Rust`:

```powershell
cargo test ids::
```

## Quelle der Regeln

Grundlage sind Schema und Anleitung der IDS 1.0 im öffentlichen Repository [buildingSMART/IDS](https://github.com/buildingSMART/IDS), Zweig `development`, Commit `600ff43819c98de7d5e7a541f63eee65929a18c4`, gelesen am 23. Dezember 2026. Die Prüffälle hier sind eigene Beispiele. Die offiziellen Testdateien sind weder enthalten noch ausgeführt.

## Offen

- Kompilieren, alle Prüffälle ausführen und die Oberfläche ansehen.
- Die offiziellen IDS-Testdateien gegenprüfen.
- Klassifikation, Material und Beziehungen.
- Zuordnung neuer Klassen zu IFC2X3, zum Beispiel IFCAIRTERMINAL zu IFCFLOWTERMINAL.
- Vollständige IDS im Projekt speichern.
- Export des Prüfergebnisses, etwa als BCF-Thema.
- Die IDS-Prüfung setzt eine Quelle voraus, deren Geometrie der Referenzdialog lesen kann.
