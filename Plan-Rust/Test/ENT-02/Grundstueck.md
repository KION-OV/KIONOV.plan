# ENT-02 · Baugrundstück aus Kataster und OpenStreetMap

Stand 2026-12-17 · Paket ENT-02 · Status **In Prüfung**. Die Unit-Tests sind bestanden. Der gemeinsame Gesamtlauf und die Fensterprobe am Einstieg stehen noch aus.

## Was neu ist

Unter **Grundstück → Standort → Kataster und OSM** öffnet sich ein eigener Arbeitsbereich. Er nutzt den gemeinsamen Rahmen aus `bereich.rs`. Der Arbeitsbereich enthält eine Karte, eine Seitenleiste und einen Prüfbericht.

- **Kataster einlesen …** liest amtliche Flurstücke aus GeoJSON, DXF oder GML. Innenringe werden erkannt und von der Fläche abgezogen. Eine beschriftete Aussparung im DXF ist zugleich ein eigenes Flurstück, etwa eine Enklave.
- **OSM-Auszug oder Plan …** ordnet eine lokale `.osm`- oder GeoJSON-Datei als Kontext zu. Ein Kartenbild in PNG oder JPEG wird mit **Kartenausschnitt …** zugeordnet. Dazu gehören Quellenhinweis, Bezugssystem, Nordrichtung, Maßstab 1:n mit dpi und die Gitterkoordinate der linken oberen Ecke.
- Amtliche Grenzen bleiben getrennt. Kontext wird gestrichelt in Orange gezeichnet und im Bericht als „nicht amtlich“ geführt. Kein Schritt verändert die eingelesenen Katasterkoordinaten.
- Flurstücke wählt man per Klick in der Karte oder in der Liste. Die erste Auswahl legt die **Lage** fest: Der lokale Ursprung 0/0 liegt dann auf der Südwestecke in ganzen Metern, mit 0° Drehung. Ost, Nord und Drehung lassen sich bearbeiten oder **aus der Vermessung** übernehmen. Das gilt bei gleichem EPSG-System und Maßstab 1.
- Eine **Kontrollstrecke** verbindet zwei amtliche Grenzpunkte, die auf 0,5 m gefangen werden. Dazu kommen die in der Örtlichkeit gemessene Strecke und eine Toleranz. Die Prüfung rechnet den UTM-Abbildungsfaktor heraus und vergleicht dann die Strecke in der Örtlichkeit.
- **Übernehmen** speichert alles als einen Projektschritt. Strg+Z nimmt ihn zurück.

Es gibt keinen Netzabruf und keine automatische Übertragung. Alle Dateien werden lokal bis 8 MiB gelesen.

## Bezugssysteme

| Eingabe | Verhalten |
| --- | --- |
| EPSG:25832, 25833 | ETRS89/UTM 32N und 33N, Zielsysteme des Projekts |
| EPSG:6707/7791, 6708/7792, 32632, 32633 | als UTM 32N/33N übernommen, mit Hinweis im Bericht |
| EPSG:4326, 4258, CRS84 | WGS84 Länge/Breite, projiziert nach UTM 32N oder 33N (Projekt oder Länge < 12°) |
| `urn:ogc:def:crs:EPSG::4326` in GML | Achsenfolge Breite, Länge wird gedreht |
| EPSG:3003, 3004 Gauß-Boaga | erkannt und gemeldet. Nur im gleichen System verwendbar, keine Umrechnung ohne amtliche Datumsverschiebung |
| DHDN/Gauß-Krüger und andere | abgelehnt mit Hinweis |
| DXF | ohne Bezugsangabe. Das System wird in der Werkzeugleiste gewählt, `$INSUNITS` m, cm oder mm |

Die Projektion verwendet die Krüger-Reihe (n³) auf dem GRS80 aus `grundstueck/bezug.rs`. Am Zentralmeridian trifft sie den Meridianbogen bei 45° auf 1 cm. Hin- und Rückrechnung stimmen auf 1e-8° überein, das sind etwa 1 mm. Ein Zonenwechsel 32 → 33 → 32 bleibt unter 2 mm. Es wurde **keine neue Abhängigkeit** hinzugefügt. Gelesen wird mit den vorhandenen Paketen `serde_json`, `xml-rs`, `sha2`, `i_overlay`, `earcutr` und `image`.

**Falsches Bezugssystem** wird erkannt, wenn

1. die Werte nicht zum genannten System passen, etwa Gauß-Boaga-Werte unter EPSG:25832. Die Meldung nennt dann die passenden Systeme.
2. die Datei ein anderes System nennt als die Auswahl.
3. Breite und Länge vertauscht sind.
4. die Projektvermessung ein anderes EPSG-System nutzt.
5. ein Kontext mehr als 1 km neben dem Kataster liegt.
6. ein Kataster oder Kontext nicht im System des Grundstücks vorliegt.

## Prüfungen im Bericht

Fehler stehen oben, Hinweise folgen. Geprüft werden Innenringe mit Fläche und nutzbarer Fläche, die Fläche der Auswahl als Vereinigung sowie getrennte Teile und überlappende Flurstücke. Bei einem **Grenzübertritt** gibt der Bericht die Fläche außerhalb der gewählten Flurstücke an. Ein Innenring zählt dabei als außerhalb. Dazu kommen Kontrollstrecken mit Abweichung in cm und die Abweichung der Lage gegenüber der Projektvermessung. Geprüft werden der erste Geschossumriss des Hauses und freie Baukörper.

## Fachoperationen

`grundstueck::Schritt` umfasst Kataster, Kontext, Auswahl, Lage und Kontrollstrecke einschließlich Entfernen. Oberfläche und Agent nutzen denselben Weg: `Grundstueck::anwenden` → `Plan::grundstueck_anwenden` bzw. `Plan::grundstueck_uebernehmen`. Ein veralteter Entwurf wird abgelehnt. Gespeichert wird in `Site::grundstueck`. Das Feld ist optional, ältere Projektdateien bleiben damit lesbar.

Für ENT-03 und LAND-03 liefert `Grundstueck::umriss_lokal()` den Umriss der Auswahl in lokalen Metern. Das Ergebnis enthält Außen- und Innenringe.

## Testdaten

Alle Dateien in diesem Ordner sind synthetisch.

- `Flurstuecke.geojson`, `.dxf`, `.gml`: dieselben vier Flurstücke 101/1, 101/2 (mit Innenring), 101/3 (Enklave) und 102 in EPSG:25832. Die GML-Datei enthält `posList`, `pos`, GML-2-`coordinates` sowie `Surface/Ring/curveMember`.
- `Gauss-Boaga.geojson`: ein Flurstück in EPSG:3003.
- `Umgebung.osm`: Gebäude, Straße, Multipolygon-Wiese, ein Weg mit fehlendem Knoten.

## Unit-Tests

`cargo test --manifest-path Plan-Rust/Cargo.toml grundstueck`

Ergebnis am 2026-12-17: **14 von 14 ENT-02-Tests bestanden**. Die Filter `gelaende` mit 44 Tests und `vermessung` mit 8 Tests laufen mit dem neuen Feld `Site::grundstueck` ebenfalls grün. Gebaut wurde mit der GNU-Toolchain wie in den anderen Sitzungen.

| Test | Abnahme |
| --- | --- |
| `zwei_flurstuecke_waehlen_mit_kontrollstrecke_pruefen_und_lage_bearbeiten` | zwei Flurstücke, Kontrollstrecke in und außerhalb der Toleranz, Grenzpunkt fehlt, Lage verschieben und drehen, Grenzübertritt und Innenring |
| `geojson_dxf_und_gml_liefern_dasselbe_kataster_mit_innenring` | drei Formate, gleiche Flächen und Innenringe |
| `falsches_bezugssystem_wird_in_allen_formen_erkannt` | sechs Fälle von falschem Bezugssystem |
| `gauss_boaga_wird_erkannt_gemeldet_und_nicht_umgerechnet` | Gauß-Boaga |
| `osm_auszug_ist_getrennter_kontext_mit_quelle_nord_und_massstab` | OSM als Kontext mit ODbL-Hinweis, Konvergenz und Abbildungsfaktor. OSM wird nicht als Kataster angenommen. |
| `kartenausschnitt_mit_quelle_bezug_nord_und_massstab` | Kartenrahmen bei 1:500/254 dpi, Drehung, Pflichtangaben |
| `schritte_landen_als_ein_zuruecknehmbarer_projektschritt_und_ueberstehen_speichern` | Projektschritt, Speichern/Laden, zweimal Strg+Z |
| weitere | UTM-Referenz, Zonenwechsel, EPSG-Erkennung, DXF in mm, GML Breite/Länge, Überlappung, Lage aus Vermessung |

## Offen

- Gesamtlauf und Fensterprobe am Einstieg macht die Koordination. Zu prüfen sind dabei Bedienung, Darstellung bei schmalen Fenstern und der Rückweg mit Esc.
- Das Kartenbild selbst wird nicht angezeigt, nur sein georeferenzierter Rahmen. Datei und Prüfsumme sind festgehalten.
- DXF-Bögen werden als Sehnen übernommen und gemeldet. Beschriftungen werden wie die Linien über `$INSUNITS` skaliert.
- Gauß-Boaga wird ohne amtliche Gitter nicht umgerechnet.
- Grenzpunkte werden nicht interaktiv verschoben. Das ist Absicht, Teilungen gehören zu LAND-03.
- Die bisherige Grundstückswahl in ENT-01 (`entwurf/quelle.rs`) ist unverändert und noch nicht an `Site::grundstueck` angebunden.

## Berührungspunkte

- `src/main.rs`: eine Modulzeile `mod grundstueck;`.
- `gelaende.rs`: neues optionales Feld `Site::grundstueck`, Prüfung in `Site::validate`.
- `gelaende/dialog.rs`: Schaltfläche „Kataster und OSM“ im Standort.
- Keine Änderungen an Rahmen, Roadmap oder anderen Fachmodulen.
