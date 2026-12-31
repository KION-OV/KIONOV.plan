# KIONOV.plan · CAD NG

[Fachmodell in 3D öffnen und mit den anderen KIONOV-Anwendungen vergleichen](Plan-Rust/Test/GPU-01/Ansicht3D.md)

Rust-Desktopanwendung für die Gebäudeplanung. Am synthetischen Wohnhaus lassen sich unter anderem Bauteile ändern, die Gründung im Schnitt prüfen und Fassadenvarianten aus derselben Kamera vergleichen.

**[Roadmap und Arbeitsjournal](Plan-Rust/Roadmap.md)** · [Parallel entwickeln](CONTRIBUTING.md) · [App-Standard](KIONOV-Design/Standard.md) · [Bedienung](Plan-Rust/Liesmich.md) · [Abnahmen](Plan-Rust/Freigabematrix.md)

![Wohnhaus mit gestaltetem Fassadenfeld, Cycles-Vergleich am Referenzmodell](Plan-Rust/Test/REN-04/0.9.9-Feld-Cycles-01/Renderbild-002/Ansicht.png)

## LAND-01 · [Wohnhaus am Hang](Plan-Rust/Test/LAND-01/Hanghaus.md)

Im Startfenster **Wohnhaus am Hang** wählen. Alternativ im Verzeichnis Plan-Rust mit `cargo run --locked -- --hanghaus` starten. In 3D lassen sich zwei Blickrichtungen, eine um 30 cm angehobene Variante und der lokale Vorschlag zum Erdmassenausgleich prüfen. [Messdaten und Gegenrechnung](Plan-Rust/Test/LAND-01/Pruefbericht.md).

Im 3D-Fenster rechts **Gelände in 3D bearbeiten** wählen. Über **Hangvariante vorschlagen** lassen sich Höhenpunkt, Böschung, Stützmauer und Baugrube direkt miteinander ausprobieren. [Werkzeuge und Prüfstand](Plan-Rust/Test/LAND-02/Pruefbericht.md).

Unter **Bauphasen am Hang** zeigt der Editor den Aushub von Haus und Anbau, ein Schichtmodell aus fünf Bohrungen und eine lokale Vorprüfung der Böschung. [Beispiel ausprobieren und Mengen kontrollieren](Plan-Rust/Test/LAND-07/Bauphasen.md).

Die Vorlage **Hof mit zwei Gruben** ergänzt eine zweite Baugrube, zwei Böschungen, zwei Mauern, eine Bruchkante und eine synthetische Bohrung. Der 3D-Editor ist auch für eigene Grundstücke über die Befehlssuche erreichbar. [Anleitung und L-förmiges Testgrundstück](Plan-Rust/Test/LAND-02/Freies-Gelaende.md).

## ENT-01 · Gebäudeentwurf

[Gebäude aus Text, Handskizze oder Bestandsplan entwerfen](Plan-Rust/Test/ENT-01/Entwurf.md). Im Startfenster **Gebäude entwerfen** wählen oder im Verzeichnis Plan-Rust mit `cargo run --locked -- --entwurf` starten. Ein synthetisches [Grundstück](Plan-Rust/Test/ENT-01/Grundstueck.json) ist für den lokalen Test dabei.

## Lokal starten

Du brauchst Git, eine aktuelle stabile Rust-Toolchain mit Cargo und eine native C-Buildumgebung. Für die grafische Anwendung werden die Fenster- und Grafiktreiber des Zielsystems benötigt. Der erste Build lädt die Abhängigkeiten aus dem Lockfile. Klone das ganze Repository, damit die Bauteilbibliothek neben dem Rust-Workspace liegt.

```sh
git clone https://github.com/KION-OV/KIONOV.plan.git
cd KIONOV.plan/Plan-Rust
cargo run --locked --release -- --wohnhaus
```

Für den direkten Einstieg ins Renderstudio und für die Regression im selben Ordner

```sh
cargo run --locked --release -- --rendern
cargo test --workspace --locked --release
```

Die manuelle Arbeit am Beispielhaus braucht kein KI-Konto. Lokale Modellgewichte und Blender für Cycles werden separat eingerichtet. Der Kontozugang und die Modellberechtigungen brauchen einen eigenen Praxistest. Im Repository liegen weder Anmeldedaten noch Installer.

## Was lässt sich prüfen?

| Einstieg | Prüffrage |
|---|---|
| [Gründung](Plan-Rust/Test/BIM-09/Gruendung.md) | Stimmen Höhen und Mengen im Schnitt und im Export überein? |
| [Fassadenfeld](Plan-Rust/Test/REN-04/Pruefbericht.md) | Bleiben Fenster und Geometrie beim Materialwechsel erhalten? |
| [Aufmaß](Plan-Rust/Mobil/Lesen.md) | Wie gelangen mobile Aufnahmen in die lokale Prüfung? |
| [Wandformen](Plan-Rust/Test/BIM-10/Entwurf.md) | Wie werden Neigungen, Wandstärken und Öffnungen gemeinsam beschrieben? |

Nach dem Klonen direkt im Browser öffnen

- [Interaktive Roadmap](Plan-Rust/Roadmap.html) mit Suche, Abhängigkeiten und Statusfiltern
- [Sechs Rendervergleiche](Plan-Rust/Test/REN-02/Vergleich.html)
- [Mobiler Aufmaßprototyp](Plan-Rust/Mobil/Aufmass.html)

GitHub zeigt HTML-Dateien als Quelltext. Für die Planung auf GitHub genügt die [Markdown-Roadmap](Plan-Rust/Roadmap.md).

## Geltungsbereich

Entwicklungsstand **0.10.0**. Die Nachweise beziehen sich auf die jeweils beschriebenen synthetischen Fälle. Die Freigabe für reale Bauvorhaben, Geräte und Länderprofile ist offen. Historische Protokolle enthalten lokale Dateinamen für umfangreiche Testausgaben und ältere Windows-Pakete. Diese werden im Entwicklungsarchiv aufbewahrt.

`Plan-Rust/` enthält Anwendung, Geometrie-, Aufmaß- und Bildkern. `Bibliothek/` enthält den für diesen Stand getesteten Ausschnitt der KIONOV-Bauteilbibliothek. Änderungen an dieser Kopie werden im selben Pull Request geprüft. Andere KIONOV-Produkte bleiben eigenständig.

## Mitmachen

Fehler, Fragen und Vorschläge bitte als [Issue](https://github.com/KION-OV/KIONOV.plan/issues) melden. Wie ein Arbeitspaket übernommen, getestet und als Pull Request eingereicht wird, steht in den [Beitragsregeln](CONTRIBUTING.md). Die Planung liegt in der [Roadmap](Plan-Rust/Roadmap.md).

## Lizenz

Die Anwendung steht unter der [GNU Affero General Public License 3.0 only](LICENSE), die [Bauteilbibliothek](Bibliothek) unter der [Apache License 2.0](Bibliothek/LICENSE). Schriften, Symbole und Abhängigkeiten behalten ihre eigenen Lizenzen. Name und Logo „KIONOV“ sind davon ausgenommen. Die Übersicht steht in [LIZENZEN.md](LIZENZEN.md).
