# Tragwerkskern · Herkunft und Umfang

Der Code stammt aus [KION-OV/KIONOV.struct](https://github.com/KION-OV/KIONOV.struct), Commit `278eefb`, Lizenz AGPL-3.0-only. Er wurde herausgelöst, nicht neu geschrieben. Bis zum Umzug bleibt KIONOV.struct die führende Quelle. Fachliche Änderungen gehören zuerst dorthin.

## Übernommen

| Datei | Inhalt | Änderung gegenüber STRUCT |
| --- | --- | --- |
| `gleichungen/` | Dünnbesetzter Cholesky-Löser | keine |
| `src/fem/` | Elemente, Vernetzung, Lagerung, lineare Rechnung | Schubfeld aus dem Holzbau entfernt, Test P27 in eigener Datei |
| `src/system.rs` | Rechenmodell mit Teilen, Lasten, Lagern | nur Felder für den Umfang unten |
| `src/plan.rs`, `src/plan/` | Ableitung aus dem PLAN-Modell | liest ein Abbild im Speicher statt einer Datei |
| `src/gebaeude.rs` | Zuordnung der Bauteile und Lasten | ohne Raumlasten |
| `src/norm.rs`, `src/bilanz.rs` | Kombinationen nach EN 1990 für DE und AT, Lastbilanz | ohne Einwirkungskatalog |
| übrige Dateien | Polygone, Schnitte, Bettung, Linienlager, Anschlüsse | ohne Oberfläche |

Neu sind `src/lib.rs` mit dem Abbild und `src/lauf.rs` mit der Rechnung und den Größtwerten je Bauteil.

## Nicht enthalten

Erdbeben, Brettsperrholz, Stahl- und Kaltprofile, Wetterlasten, Raumlastbuch, Stützwände, Netzstudien und alle Nachweise. Einen Entwurf mit solchen Angaben lehnt der Kern ab. Er übergeht sie nicht.

## Prüfung

`cargo test -p tragwerkskern -p struct-gleichungen` rechnet die FEM-Referenzen aus STRUCT nach und vergleicht das Referenzhaus mit einem gespeicherten Lauf des unveränderten STRUCT. Bericht: [STR-10](../Test/STR-10/Tragwerkskern.md).
