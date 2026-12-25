# BAA-03 · Durchgängiger stufenloser Weg

Stand: 25. Dezember 2026. Übersetzt. 17 Tests dieses Pakets bestanden im Release-Lauf des gemeinsamen Stands am 25. Dezember 2026, kein Fehler, 2238 Tests im Hauptprogramm bestanden und 70 übersprungen. Die Ansicht ist in vier Fensterbreiten am Bild geprüft, mit überwiegend offenen Angaben.

## Umfang

PLAN sucht vom gekennzeichneten Eingang zu jedem gekennzeichneten Raum einen Weg ohne Treppe. Geschosse verbinden nur eingetragene Rampen und Aufzüge. Endet der Weg, nennt der Befund Geschoss, Ort und Grund und zeigt beides im Grundriss.

Der Bereich „Stufenloser Weg“ liegt im Fenster „Bewegungsflächen“. Dort stehen Eingänge, Räume, Rampen und Aufzüge sowie Grenzwerte. Den Anschluss einer Rampe oder eines Aufzugs setzt ein Rechtsklick im Grundriss.

## Eingaben

| Angabe | Herkunft |
|---|---|
| Eingang | Tür ins Freie, von Hand gekennzeichnet |
| Ziel | Raum, von Hand gekennzeichnet |
| Nutzungspunkt | Mitte jeder Bewegungsfläche im Raum, sonst die Stelle hinter der Raumtür |
| Rampe | zwei Anschlüsse, Laufbreite und Lauflänge, Quelle und Stand |
| Aufzug | Anschluss je Geschoss, lichte Türbreite, Quelle und Stand |
| Grenzwerte | Türbreite und Durchgangsbreite aus BAA-02, dazu Höhenunterschied an Türen und Rampensteigung, je mit Fundstelle und Regelprofil |

PLAN hat für Rampe und Aufzug kein Bauteil. Deshalb sind sie Eingaben. Ohne Quelle nimmt der Auftrag sie nicht an.

## Verfahren

Gesucht wird mit der gemeinsamen Wegsuche aus BRA-03. Fehlt ein Weg, fallen die Forderungen der Reihe nach weg. So ergibt sich der Grund:

1. **Alles gefordert.** Weg vorhanden: eingehalten. Fehlt ein Grenzwert oder das lichte Maß einer Tür, bleibt das Urteil offen.
2. **Ohne Maße.** Weg vorhanden: Alle zu schmalen Türen und Durchgänge, Höhenunterschiede und unzureichenden Anlagen stehen in Laufrichtung.
3. **Mit Treppen.** Weg vorhanden: Unterbrechung am Antritt der ersten Treppe.
4. **Ohne Möbel, Sanitärobjekte und Stützen.** Weg vorhanden: letzte erreichbare Stelle durch fortgesetztes Halbieren, dazu der nächste Einbau.
5. **Sonst** hat der Raum keine Tür oder keine Verbindung zum Eingang.

Türen und Durchgänge haben eigene Grenzwerte. Ein Höhenunterschied entsteht aus verschiedenen Fußbodenaufbauten auf beiden Seiten einer Tür. Die Steigung ist Geschosshöhe geteilt durch Lauflänge im Grundriss. Weglänge, Breite und Steigung stehen als Rechenschritte im Rechenstand.

## Abnahme und Gegenproben

| Fall | Handrechnung oder Erwartung | Test |
|---|---|---|
| Nutzungspunkt im 1. OG ohne Aufzug | Unterbrechung am Antritt (8 / 1) im EG | `abnahme_unterbrochene_route_bis_zum_nutzungspunkt` |
| Derselbe mit Aufzug bei (9 / 5) | √(9² + 3,5²) + √(1² + 3²) m | derselbe |
| Grenzfall Aufzugtür 0,90 m | 0,90 eingehalten, 0,91 Abweichung | `grenzfall_der_breiten_und_reihenfolge_der_stellen` |
| Grenzwert 0,93 m | Tür 21, Tür 11, Aufzug in dieser Reihenfolge | derselbe |
| Durchgang 1,40 m, Tür 0,90 m | Tür wird nicht am Durchgangsmaß gemessen | `tuer_und_durchgang_haben_eigene_grenzwerte` |
| Stütze bündig vor Tür 11 | Ende bei x = 4,10 m | `verstellte_tuer_wird_verortet_mit_gegenprobe` |
| Unabhängige Gegenprobe dazu | Flutung auf 5-cm-Raster nur aus Rohmaßen | derselbe |
| Höherer Fußboden in einem Raum | 0,045 m Unterschied an Tür 11 | `hoehenunterschied_an_einer_tuer_ist_eine_stufe` |
| Rampe mit 50 m Lauf | Geschosshöhe / 50, Grenzfall und 0,001 darunter | `rampe_mit_steigung_im_grenzfall` |

Weitere Tests prüfen fehlende Angaben, entfallene Geschosse, Veralten, Rücknahme, Speichern und Laden, leere Angaben sowie die Bedienung über echte Klicks. Alle Maße und Grenzwerte sind erfunden. Alle bestanden.

## Grenzen

- Schwellen, das Gelände vor dem Eingang und Stufen im Freien sind nicht modelliert.
- Kabinenmaß des Aufzugs, Podeste, Quergefälle und Handläufe der Rampe werden nicht geprüft.
- Rampe und Aufzug verbinden Geschosse eines Gebäudes. Rampen innerhalb eines Geschosses und Teilgeschosse fehlen. Der Lauf einer Rampe zählt nicht als Hindernis.
- Höhenunterschiede innerhalb eines Raums werden nicht erkannt.
- Im verstellten Fall nennt PLAN die Stelle auf dem kürzesten Weg ohne Einbauten. Es können weitere Einbauten im Weg stehen.
- Bewegungsflächen zum Wenden prüft BAA-01.

## Offene Punkte

- Fachliche Gegenprobe durch eine zweite Person an einem Projektbeispiel.
- Freigabe durch eine Fachperson. Der Befund ist eine Vorbemessung.

## Geänderte gemeinsame Dateien

Keine Datei aus der Liste der Koordination. An der Wegsuche hängen auch die Fluchtwege aus BRA-03:

- `src/wegsuche.rs`, `src/wegsuche/suche.rs`: eigener Grenzwert für Türen und Netz ohne Einbauten. Ohne diese Vorgaben rechnet BRA-03 wie bisher.
- `src/wegsuche/strecke.rs`: Längenrechnung aus `src/brandschutz/fluchtrechnung.rs` herausgelöst, jetzt gemeinsam genutzt.
- `src/wegsuche/grenzwert.rs`: Grenzwerte erscheinen mit allen eingetragenen Stellen.
- `src/brandschutz/tisch.rs`: Rechtsklick für Bedientests.
