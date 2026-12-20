# BIM-10 · Arbeitsstand Wandformen

Der Geometriecode aus `feature/bim-10-wandform` wurde am 17. Dezember 2026 in PLAN integriert. Seit der [Abnahme](Abnahme.md) liegen Wandformen im Projekt und ändern sich über eine gemeinsame Fachoperation mit Rücknahme. Für Bild, Schnittbild, IFC und die Studie im Gespräch verwendet PLAN weiterhin [das Wandprofil der Schichtberechnung](../../src/schichten/wandform.rs). Projekte ohne Wandform bleiben unverändert.

## Prüfen

Im Verzeichnis `Plan-Rust` ausführen

```sh
cargo test --locked --release -p kionov-plan baukoerper::wandform
```

Die fünf Geometrietests untersuchen die ebene Wand mit schrägen Laibungen, einen Kegelstumpf, mehrere Öffnungen, den Anschluss an eine geneigte Dachunterseite und ungültige Kombinationen. Die analytischen Vergleiche und die Kontrolle geschlossener Netze stehen in [tests.rs](../../src/baukoerper/wandform/tests.rs).

## Weiterarbeit

| Bereich | Einstieg | Nächster Prüfpunkt |
|---|---|---|
| Planbezug | [bindung.rs](../../src/baukoerper/wandform/bindung.rs) | Mit realen Modelltransaktionen prüfen, was bei Ersatz einer Wand, Geschosswechsel oder gebundenem Streifenfundament passiert. |
| Geometrie | [koerper.rs](../../src/baukoerper/wandform/koerper.rs) | Das Netz im GPU-Bild, im Schnitt und im IFC-Export gegen dasselbe Referenzmaß prüfen. |
| Mengen | [aufmass.rs](../../src/baukoerper/wandform/aufmass.rs) | Innen- und Außenfläche sowie Öffnungsabzug mit einer unabhängigen Kontrollrechnung vergleichen. |

Vor einem Wechsel des regulären Rechenwegs sind Bauteilspeicherung, Konfliktprüfung bei Folgeänderungen, Rücknahme, Bedienung von Hand und per Agent sowie die gemeinsamen Nachweise nach dem [Fachentwurf](Entwurf.md) abzugleichen.
