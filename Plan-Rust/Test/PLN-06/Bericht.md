# PLN-06 · Bewehrungs- und Montagepläne

Stand 29. Dezember 2026. Umgesetzt sind Bewehrungsplan, Biegeliste, Stahlmenge, Montagepläne für Holz und Stahl und die Montageliste. Schalung und Durchbrüche gehören zu PLN-15, Installationen zu PLN-19.

## Blätter

| Blattart | Nummer | Inhalt |
|---|---|---|
| `bewehrungsplan` | BW | Ansicht mit allen Stäben, Position mit Stückzahl, Durchmesser, Abstand, Länge und Lage, Schnitt 1:10 oder 1:20, Beton, Betondeckung, Übergreifung, Stahlliste. Decken und Fundamente haben je ein Blatt für die untere und die obere Lage. |
| `biegeliste` | BL | 16 Positionen je Blatt mit Biegeform und Außenmaßen, danach Stahlmenge je Durchmesser. Ein weiteres Blatt zeigt die Stahlmenge aller Bauteile. |
| `montageplan_holz` | MH | Stützen, Träger, Deckenbalken, Wechsel und Sparren je Geschoss oder Dach mit Positionsnummern, Achsmaßen, Stückliste und Montagefolge. Ein eigenes Blatt zeigt die Teile der Holzwerkplanung mit Holzliste und Verbindungsmitteln. |
| `montageplan_stahl` | MS | Stahlstützen und Stahlträger in derselben Form. |
| `montageliste` | ML | Stückliste mit mehr als 24 Positionen. |

Die Blätter nutzen Strichstärken, Schriften und Maßketten aus PLN-13 und den Blattaufbau aus PLN-18. Sie entstehen von Hand und durch den KI-Agenten über dieselben Aufträge `ausfuehrungssatz` und `ausfuehrungsblatt`.

## Herkunft der Angaben

- Stäbe, Stückzahlen, Längen, Massen, Betondeckung und Übergreifung kommen aus dem Bewehrungsteil des gesicherten Tragwerksstands. PLAN bemisst nichts und rundet nur für die Anzeige.
- Stützen, Träger, Balken und Sparren kommen aus dem Modell, bearbeitete Anschlüsse und die Holzwerkplanung aus dem Tragwerksstand.
- Gleiche Bauteile teilen sich eine Position. Maßgebend sind Art, Querschnitt, Baustoff und die Länge auf den Millimeter.
- Die Montagefolge ergibt sich aus den Auflagern: Jedes Bauteil kommt nach denen, auf denen es liegt. Sie steht als Vorschlag auf dem Blatt.

## Wann ein Blatt nicht gilt

| Fall | Blatt |
|---|---|
| Keine Bewehrung vorhanden, nur ein Überschlag | Beton mit dem Vermerk „Kein Bewehrungsplan“, kein Stab. Das Blatt gehört nicht zum Ausführungssatz. |
| Gesamtsystem im Tragwerk nicht bestätigt | wie oben, mit diesem Grund |
| Modell nach dem Tragwerksstand geändert | wie oben, mit diesem Grund |
| Eingaben der Bewehrung nicht bestätigt | „Vorabzug, nicht für die Baustelle“ |
| Modell nach dem Blatt geändert | Das Blatt zeigt seinen festgehaltenen Stand und ist als veraltet gekennzeichnet. |

Jeder dieser Gründe steht auch in der Prüfung vor der Ausgabe.

## Handrechnung

Die [Handrechnung](Handrechnung.md) entstand vor dem ersten Lauf und wurde nicht angepasst.

| Prüfkörper | Stück | Länge | Menge |
|---|---|---|---|
| Decke 5,00 × 4,00 m, unten | 28 und 34 Ø 10 | 4,92 m und 3,92 m | 167,106 kg |
| Decke 5,00 × 4,00 m, oben | 21 und 26 Ø 8 | 4,922 m und 3,922 m | 81,022 kg |
| Decke gesamt | 109 | 476,374 m | 248,128 kg |
| Holzbalkendecke 10/20 cm, e = 62,5 cm | 6 | 30,00 m | 0,600 m³, Masse offen |
| Holzträger BSH 16/32 cm | 1 | 4,00 m | 0,2048 m³, 95,232 kg |
| Stahlträger HEA 240 | 1 | 4,00 m | 229,377 kg |

## Tests

- `ausfuehrung::tragwerk::tests` vergleicht Tragwerksstand, Plan, Biegeliste und Stahlmenge mit der Handrechnung und prüft die Fälle ohne gültige Bewehrung.
- `planbuch::tragwerkstest` legt die Blätter über den Auftrag des Agenten an, ändert eine Wand und prüft den Vermerk „veraltet“ sowie die Rücknahme in einem Schritt.
- `fensterprobe::tragwerksplanbild` stellt sieben Prüfbilder her.
- In der Bibliothek `tragwerk`: `fachauszug` und `angaben`.

## Offener Prüfstand

- Die Tests sind geschrieben und noch nicht ausgeführt. Damit ist die Übereinstimmung mit der Handrechnung noch nicht belegt.
- Die Prüfbilder sind vorbereitet und noch nicht aufgenommen. Lesbarkeit, Abstände und Papierformat sind deshalb am Bild noch zu prüfen.
- Nicht geprüft sind echte Projekte, große Decken mit vielen Zulagen und Wände mit Öffnungen.
- Das Programm und seine Tests übersetzen ohne Fehler. Keine Warnung betrifft die neuen Dateien der Blattarten.
- Der Übersetzungslauf umfasst nur das Paket `kionov-plan`. Die neuen Tests in `tragwerk` und `bewehrung` sind deshalb noch nicht übersetzt. Der Code dieser Bibliotheken selbst übersetzt als Teil des Programms.

## Grenzen

- Ohne Bewehrungsentwurf erscheinen Betonplatten, Betonstützen und Betonträger als Blatt mit Vermerk. Wände und Fundamente erscheinen erst mit einem Entwurf.
- Räumlich gebogene Stäbe haben keine ebene Biegeform. Die Liste nennt das. Biegerollendurchmesser stehen im Fachteil des Tragwerks und bleiben auf dem Blatt offen.
- Deckenbalken haben im Modell keine Festigkeitsklasse und keine Rohdichte, Sparren zusätzlich keinen Querschnitt. Diese Angaben stehen als offen auf dem Blatt, eine Teilsumme der Masse erscheint nicht.
- Massen von Walzprofilen gelten ohne Ausrundungen, Kopfplatten, Schrauben und Schweißnähte. Für die Bestellung gilt der Tabellenwert des Herstellers.
- Sparren, die im Grundriss schräg liegen, haben keine Achsmaße.
- Teile der Holzwerkplanung stehen auf ihrem eigenen Blatt. Im Montageplan zählen sie nicht in der Summe, damit ihr Holz nicht doppelt steht.
- Titel sind in vier Sprachen vorhanden, Tabellen und Vermerke in der Zeichnung nur auf Deutsch.
- Die Blätter ersetzen weder die Prüfung durch die Tragwerksplanung noch eine Montagestatik.
