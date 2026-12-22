# Gemeinsam an CAD NG arbeiten

## Öffentlicher Quellstand

Die Entwicklung läuft in [KION-OV/KIONOV.plan](https://github.com/KION-OV/KIONOV.plan). Neue Zweige gehen von dessen aktuellem `main` aus. Für die gemeinsame 3D-Ansicht gilt die im Repository festgehaltene Version von [KIONOV.ansicht3d](https://github.com/KION-OV/ansicht3d). Änderungen am allgemeinen 3D-Kern bitte dort einreichen. So bleibt jede Anwendung eigenständig baubar.

Wer direkt mit Schreibzugriff am Hauptrepository arbeitet, kann nach dem Push im Projektstamm `node Plan-Rust/Test/GitHub-Stand.cjs` ausführen. Die Prüfung benötigt Git, Node.js und die angemeldete GitHub CLI. Sie vergleicht Lese- und Schreibziel von `origin`, Sichtbarkeit, alle lokalen Zweigspitzen, Arbeitsbaum und Stash mit dem erwarteten Stand. Sie lädt keine Dateien hoch. Für Beiträge aus einem Fork genügt der normale Pull Request.

## Beiträge von außen

Willkommen! Für einen ersten Beitrag eignet sich ein offenes Issue oder ein Paket aus der Roadmap mit erledigten Voraussetzungen. Größere Änderungen bitte vorher in einem Issue abstimmen.

- Arbeite in einem Fork auf einem eigenen Branch und reiche einen Pull Request auf `main` ein.
- Beiträge zur Anwendung stehen unter `AGPL-3.0-only`, Beiträge zur `Bibliothek` unter `Apache-2.0`, wie in [LIZENZEN.md](LIZENZEN.md) beschrieben. Mit dem Pull Request bestätigst du, dass du die Rechte an deinem Beitrag hast und ihn unter dieser Lizenz einbringst.
- Keine Zugangsdaten, Kundendaten, realen Projektdaten oder Dateien mit unklarer Lizenz einchecken. Testdaten bleiben synthetisch.
- Neue Funktionen brauchen Tests und, wenn sie sichtbar sind, eine Prüfung nach dem [App-Standard](KIONOV-Design/Standard.md).

## Ein Arbeitspaket übernehmen

1. Prüfe [Roadmap](Plan-Rust/Roadmap.md) und offene [Pull Requests](https://github.com/KION-OV/KIONOV.plan/pulls). Wähle ein freies Paket mit erledigten Voraussetzungen. Höchstens drei Pakete dürfen gleichzeitig aktiv sein.
2. Stimme bei gemeinsam genutzten Rust-Modulen vorab ab, wer welche Schnittstelle bearbeitet. Halte Zuständigkeit, Branch, betroffene Dateien und Referenzfall im Arbeitsjournal fest. Übernimm die Statusänderung zeitnah über einen kleinen Pull Request auf `main`.
3. Lege für die Umsetzung einen eigenen Branch auf dem aktuellen Hauptstand an. Beispiel für BIM-12 nach Abstimmung im Team

```sh
git switch main
git pull --ff-only
git switch -c feature/bim-12-platten
git push -u origin feature/bim-12-platten
```

Verwende einen Entwurfs-Pull-Request für frühes Feedback. Lass fremde Zweige und deren Verlauf unverändert. Verknüpfe Änderungen über die Paketnummer. Bei Konflikten in der Roadmap zuerst die Markdown-Quelle zusammenführen und danach die HTML-Datei neu erzeugen.

## Vor dem Review

Im Repository-Stamm mit Node.js und Cargo ausführen

```sh
node Plan-Rust/Roadmap/Bauen.cjs
git diff --check
cargo test --manifest-path Plan-Rust/Cargo.toml --workspace --locked --release
```

Belasse bei parallelen Klonen das Cargo-Ausgabeverzeichnis im jeweiligen Workspace. Ein gemeinsam gesetztes `CARGO_TARGET_DIR` kann zu Wartezeiten und zur Wiederverwendung des falschen Testprogramms führen. Kontrolliere beim neuen Zweig, dass die zusätzlichen Tests im Lauf erscheinen.

Die Roadmap-Prüfung erkennt u. a. Zyklen, unbekannte Voraussetzungen, voreilige Abschlüsse und mehr als drei aktive Pakete. Committe `Roadmap.md` und das erzeugte `Roadmap.html` zusammen. Für Änderungen an den Browseransichten zusätzlich lokal mit Playwright 1.59.1 und Chromium prüfen. Unter Windows mit installiertem Edge ist auch `--edge` möglich.

```sh
npm install --no-save --package-lock=false playwright@1.59.1
npx playwright install chromium
node Plan-Rust/Roadmap/Test.cjs
node Plan-Rust/Test/REN-02/Vergleich.cjs
```

Halte die Ergebnisse beim jeweiligen Paket unter `Plan-Rust/Test/` fest. Eine offene fachliche oder gerätespezifische Abnahme bleibt **In Prüfung**. Unterscheide bestandene Regressionen und offene Praxistests. Die Startbefehle und Prüfgrenzen stehen im [README](README.md).

## Daten und Grenzen

Nur eigene oder ausdrücklich freigegebene KIONOV-Quellen und synthetische Beispiele versionieren. Prüfe vor jedem Push die vorgemerkten Dateien, einschließlich Metadaten von Bildern und Protokollen. Keine Projektbestände, Konto- oder Gerätedaten, lokalen Modellgewichte, Binärpakete oder kompletten Testausgaben einchecken. Externe Dienste bleiben bei Standardtests ausgeschaltet.
