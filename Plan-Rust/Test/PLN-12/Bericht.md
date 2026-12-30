# PLN-12 · Übergabepakete für Genehmigung, Ausführung und Bestand

**Stand 30. Dezember 2026:** Umgesetzt. Die App ist übersetzt. Die 10 neuen Tests und die Tests der berührten Bereiche sind unter Linux bestanden, zusammen 380. Der volle Lauf und ein Windows-Build folgen mit dem gemeinsamen Block. Prüfbilder am laufenden Programm fehlen noch.

Alle Namen, Maße, Auflagen und Freigaben in den Tests sind erfunden. Aufbau und Prüfung der Dateien beschreibt der [Bericht zu KOD-07](../KOD-07/Bericht.md).

## Was neu ist

Für jeden Zweck gibt es ein Paket, in dem Pläne, Mengen, Kosten und Freigaben zum selben Stand gehören. „Übergabepakete …“ steht im Projektbrowser unter „Pläne“ und in der Befehlssuche.

1. **Zusammenstellen.** Zweck wählen, Blätter anhaken und einen Kostenstand wählen. PLAN schlägt die üblichen Blätter und den jüngsten Kostenstand vor.
2. **Prüfen.** PLAN nennt jeden Punkt, der die Ausgabe verhindert, dazu den Ort, an dem er sich erledigen lässt. „Dort öffnen“ führt hin.
3. **Ausgeben.** Eine Person trägt ihren Namen ein und wählt den Ordner der letzten Planbuch-Ausgabe und den Zielordner. PLAN prüft vorher erneut.

Im Projekt stehen nur die Zusammenstellung und das Register der ausgegebenen Pakete. Blätter, Indizes und Prüfer kommen aus der letzten Ausgabe des Planbuchs, Beträge aus der Kostenfortschreibung und Freigaben aus den Fächern. Nichts davon wird zweimal geführt.

## Was welches Paket braucht

| | Genehmigung | Ausführung | Bestand |
|---|---|---|---|
| Vorgeschlagene Blätter | Entwurfsblätter | Ausführungspläne | alle |
| Letzte Ausgabe des Planbuchs entspricht dem Projekt | ja | ja | ja |
| Kostenstand passt zum Modell | ja | ja | ja |
| Freigegebene Hauslage auf dem geprüften Grundstück | ja | | |
| Gewählte Ausführungspläne zur Ausführung freigegeben | | ja | ja |
| Entwurfsblätter zulässig | ja | nein | ja |
| Jedes Fach des Tragwerksstands gültig freigegeben | | ja | ja |
| Jede Durchbruchsanfrage zugestimmt und hergestellt | | ja | ja |
| Keine veraltete Freigabe an Anschlussdetails | | ja | ja |

Bei der Genehmigung zählt die Lage des gezeichneten Gebäudes. Gibt es nur Studien, genügt eine freigegebene.

Fehlende Preise verhindern die Ausgabe nicht. Sie stehen als Hinweis in der Übersicht und als „offen“ in der Kostenliste.

## Abnahme

| Prüfung | Erwartet |
|---|---|
| X-01 ausgegeben, aber nicht zur Ausführung freigegeben | Genau ein Punkt, der Zielordner bleibt leer |
| Kein Tragwerksstand, danach Stand ohne Freigabe | Meldung mit dem Weg „Freigaben und Import“ |
| Wand nach der Tragwerksfreigabe dicker | Freigabe gilt nicht mehr, Pläne, Mengen und Kosten weichen ab. Nach Strg+Z passt alles wieder |
| Offene Durchbruchsanfrage | DB-01 mit Zustand und nächstem Schritt |
| Entwurfsblatt im Ausführungspaket | Abgelehnt, im Bestandspaket zulässig |
| Genehmigung ohne Grundstück, mit freigegebener Studie, nach geänderter Auflage | Gesperrt, ausgegeben, wieder gesperrt |
| Haus gezeichnet, freigegeben ist nur eine Studie | Gesperrt, das gezeichnete Gebäude braucht eine eigene Freigabe |
| Anderer Einzelpreis bei gleicher Menge | Kostenstand gilt weiter |
| Von Hand und über den KI-Agenten | Gleiches Ergebnis, je ein Schritt für Strg+Z |
| Name „KI-Agent“ oder leer | Keine Ausgabe |
| Projekt ohne Pakete | Datei bleibt Byte für Byte gleich |
| Fenster | Breit und schmal gezeichnet, mit und ohne Ergebnis |

Die Tests stehen in `src/uebergabe/tests.rs`.

## KI-Agent

Der Fachauftrag „Übergabepakete“ stellt ein Paket mit derselben Operation zusammen wie das Fenster und erklärt, was der Ausgabe entgegensteht. Ausgeben und freigeben kann er nicht. Namen von Personen gehen nicht in seine Anfrage ein.

## Grenzen

- **Keine fachliche Abnahme.** PLAN vergleicht Stände und vorhandene Freigaben. Ob ein Plan richtig ist oder einer Behörde genügt, entscheidet weiter eine Person.
- **Keine elektronische Signatur.** Namen und Daten sind Angaben aus dem Projekt.
- **Alle Blätter zählen.** Auch ein nicht gewähltes Blatt, das vom Planbuch abweicht, verhindert die Ausgabe, denn die beigelegte Projektkopie enthält das ganze Planbuch.
- **Änderung ohne geändertes Blatt.** Hat sich ein Bauteil geändert, ohne dass ein Blatt es zeigt, muss das Planbuch neu ausgegeben werden. Dafür den Index eines Blatts von Hand weitersetzen.
- **Elektro.** Freigaben der Elektroplanung haben noch keine Oberfläche. Das Paket verlangt sie deshalb nicht.
- **Fach entfällt.** Ein Gebäude ohne Tragwerksstand lässt sich nicht als Ausführungspaket ausgeben. Ob ein Fach mit Begründung entfallen darf, ist noch zu entscheiden.
- **Mehrere Häuser.** Ein Paket gilt für das Haus in der Zeichnung.
- **Bestand.** Das Bestandspaket enthält den Projektstand. Aufmaß und Originalaufnahmen liegen nicht bei.
