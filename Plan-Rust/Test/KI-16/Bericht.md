# KI-16 · Offenliste bis zum Werkplan

**Stand 30. Dezember 2026:** Umgesetzt, Abnahme noch nicht vollständig bestätigt. Im letzten Lauf bestanden 328 Tests, zwei Tests der Offenliste schlugen fehl. Die Korrektur dafür ist enthalten, aber noch nicht übersetzt und geprüft.

Die Sollwerte stehen in der [Handrechnung](Handrechnung.md). Sie lagen vor dem ersten Lauf fest.

## Was neu ist

PLAN leitet aus dem Modell ab, was je Bauteil und Blatt bis zum Werkplan noch fehlt. Das geschieht ohne Sprachmodell und ohne neue Fachregeln: Die Liste übersetzt die Ergebnisse der vorhandenen Prüfungen. Sie speichert nichts im Projekt und ändert das Modell nie.

**Eintrag.** Jeder Eintrag nennt Rolle, Stelle, was fehlt, worauf er wartet und welche Blätter er sperrt. Der Schlüssel besteht aus der dauerhaften Kennung des Bauteils und der Angabe. Er bleibt gleich, wenn sich Maße oder Blattnummern ändern. Manche Zeichner melden nur einen Satz ohne Stelle. Dann entsteht der Schlüssel aus dem Satz ohne seine Zahlen.

**Zusammenfassen.** Fehlt derselbe Wandaufbau auf drei Blättern, ist das ein Eintrag mit drei Blättern.

**Reihenfolge.** Was andere brauchen, kommt zuerst. Danach entscheiden Rolle und Geschoss. Ein Ring aus Abhängigkeiten wird an einer Stelle geöffnet, kein Eintrag geht verloren.

**Entscheidungen durch Menschen.** Standsicherheit, Brandschutz, Abdichtung und Planfreigabe sind eigens gekennzeichnet.

**Anteil.** Erledigte durch nötige Angaben, abgerundet, gesamt sowie je Rolle und Blatt. Was sich nicht prüfen lässt, zählt als nötig und nie als erledigt. Der Anteil eines Blatts zählt seine Freigabe nicht mit: 100 % heißt „bereit zur Prüfung“.

**Blätter.** Die Liste prüft mit der Prüfung vor der Ausgabe aus PLN-18, am heutigen Modell und am Stand, den das Blatt zeigt. Ist eine Angabe im Modell ergänzt und das Blatt noch alt, bleibt nur „Blatt nachführen“ offen. Fehlt ein Blatt des Plansatzes, prüft die Liste seine Zeichnung trotzdem.

**Rechnen nach Änderungen.** Die Liste vergleicht den neuen Modellstand mit dem vorigen und fragt nur betroffene Quellen und Geschosse neu. Blätter prüft sie nach jeder Änderung am Modell alle. Gerechnet wird im Hintergrund auf einer Kopie, solange die Ansicht offen ist oder der Agent mitliest. Zuerst erscheinen die Angaben am Modell, danach die Blätter. Eine neue Änderung bricht den Lauf ab.

**Ansicht.** „Offenliste“ steht im Projektbrowser und in der Befehlssuche. Links Rollen und Blätter mit ihrem Anteil, rechts die Einträge. „Zeigen“ öffnet Geschoss und Bauteil oder das Planblatt.

## Angebundene Quellen

| Quelle | Rolle | Grundlage |
|---|---|---|
| Wandaufbau und Baustoff der Schichten | Konstruktion | `ausfuehrung/kennung.rs` |
| Breite und Höhe der Öffnungen | Konstruktion | `ausfuehrung/oeffnung.rs` |
| Fenster- und Türanschlüsse mit Freigabe | Konstruktion | `anschlussdetail` |
| Detailaufträge nach Änderungen | Konstruktion | `detailauftrag.rs` |
| Treppen, Teilgeschosse, Balkone, Rampen und Schächte, Hallen, Dacheinbauten, Absturzsicherung | Konstruktion | `Befund` des jeweiligen Moduls |
| Tragfunktion | Tragwerk | `tragangaben` |
| Durchbruchsanfragen | Tragwerk, Konstruktion oder Technik, je nach Stand | `durchbruch` |
| Kollisionen und Wartungsräume | Koordination | `kollision/pruefung.rs` |
| Brandabschnitte, Lücken, Eigenschaften, Abschottungen | Koordination und Technik | `brandschutz` |
| Raumname und offene Zuordnungen im Raumbuch | Ausbau | `raumdaten` |
| Aufbau für Boden, Wände und Decke je Raum | Ausbau | Ausführungsgrundriss über `blattangaben.rs` |
| Platz an Schiebetüren und Toren | Ausbau | `tuer/pruefung.rs` |
| Leitungen im Außenbereich | Technik | `aussenleitungen` |
| Preise je Bauteiltyp | Kosten | `mitrechnung/kosten.rs` |
| Maße, Verweise, Schrift, Plankopf, fehlende und veraltete Blätter, Freigabe | Pläne | `planbuch/vorpruefung.rs` |
| Gründung, Dach und vier Installationen ohne Inhalt im Modell | Konstruktion und Technik | `planbuch/blattarten.rs`, nicht prüfbar |

Eine weitere Quelle braucht eine `static … : Quelle` und einen Eintrag in `QUELLEN`. Die Anleitung steht am Anfang von [`quellen.rs`](../../src/offenliste/quellen.rs).

## Noch nicht angebunden

| Modul | Grund |
|---|---|
| `barrierefrei`, `brandschutz/fluchtwege`, `grundstueck/auflagen` | Die Prüfung gilt nur bei gewählter Regel oder Nutzung. Ob sie nötig ist, sagt das Modell nicht. |
| `elektro/wege`, `trinkwasser`, `regenwasser`, `lueftung`, `zonen` | Eigene Befunde ohne gemeinsamen Stand „nötig“ und „erledigt“ |
| `anschlusskante`, `hanghaus/verkehr`, `werkbereich`, `referenzen/staende` | Hinweise zur Eingabe, keine dauerhafte Angabe am Bauteil |
| `ausbau` | Hat keinen eigenen Befund. Beläge und Aufbauten erscheinen über die Räume. |

## Dateien

| Datei | Aufgabe |
|---|---|
| [`offenliste.rs`](../../src/offenliste.rs) | Eintrag, Anteil, Zusammenfassen, Schlüssel |
| [`offenliste/quellen.rs`](../../src/offenliste/quellen.rs) | Verzeichnis der Quellen |
| [`offenliste/rechnen.rs`](../../src/offenliste/rechnen.rs) | Berechnung nach Änderungen |
| [`offenliste/ordnung.rs`](../../src/offenliste/ordnung.rs) | Reihenfolge ohne Ringe |
| [`offenliste/dienst.rs`](../../src/offenliste/dienst.rs) | Hintergrund |
| [`offenliste/fenster.rs`](../../src/offenliste/fenster.rs) | Ansicht und Sprung zur Stelle |
| [`planbuch/offenliste.rs`](../../src/planbuch/offenliste.rs) | Blätter als Quelle |

## Abnahme

| Soll | Test | Letzter Lauf |
|---|---|---|
| Rohhaus wie von Hand gezählt | `rohhaus_zaehlt_wie_von_hand` | bestanden |
| Eine Angabe schließt genau ihre Einträge, Zurücknehmen öffnet sie | `eine_angabe_schliesst_genau_ihre_eintraege` | **fehlgeschlagen**, Korrektur ungeprüft |
| Referenzwohnhaus weiter als das Rohhaus | `referenzwohnhaus_ist_weiter_als_das_rohhaus` | **fehlgeschlagen**, Korrektur ungeprüft |
| Kein Widerspruch zur Prüfung vor der Ausgabe | `liste_und_pruefung_vor_der_ausgabe_stimmen_ueberein` | bestanden |
| Schlüssel überstehen neue Maße und Blattnummern | `schluessel_ueberstehen_neue_masse_und_blattnummern` | bestanden |
| Zusammenfassen, Anteil, Ringe | drei Tests | bestanden |
| Teilweise gerechnet gleich wie von vorn | `nach_jedem_schritt_gleich_wie_von_vorn` | bestanden |
| Nur Betroffenes, Abbruch, Hintergrund und Ansicht | drei Tests | bestanden |

Beide Fehler haben dieselbe Ursache. Boden- und Deckenplan des Erdgeschosses nennen Räume mit Namen und Fläche, und die Liste ordnete diese Sätze nicht dem Raum zu. Ein neuer Raumname änderte deshalb drei Schlüssel. Die Aufbauten an den Wänden 1 bis 4 und das Zurücknehmen von Wand 1 hatte der erste Test vorher schon bestanden. Bauherrschaft und Nordrichtung kommen erst nach der Fehlerstelle und sind in diesem Test noch nicht bestätigt.

Von den Schlusszahlen im Vergleich: Das Rohhaus stand bei 15 von 86 Angaben (17 %), das Referenzwohnhaus ohne Plansatz bei 203 von 677 (29 %). Die Korrektur kann diese Zahlen leicht ändern.

## Abweichung von der Handrechnung

Der erste Wandaufbau öffnet zwei Einträge, die von Hand nicht vorgesehen waren: „Blatt anlegen“ und „Blatt freigeben“ für das Blatt „Aufbauten“. Vorher gibt es dort nichts zu zeichnen, der Plansatz bietet das Blatt erst mit dem ersten Aufbau an. Die Handrechnung blieb unverändert, der Test nennt die Ausnahme.

## Zeiten

Gemessen in der ausgelieferten Bauart auf dem Baurechner, vor den letzten beiden Korrekturen an den Schlüsseln. Mit ihnen lesen Boden- und Deckenplan zusätzlich die Räume, die Zeiten sind also noch einmal zu messen.

| Fall | Wohnhaus | Hotel |
|---|---:|---:|
| Von vorn, ohne Plansatz | 36 ms | 188 ms |
| Von vorn, mit Plansatz | 75 ms | 433 ms |
| Ohne Änderung, mit Plansatz | 6 ms | 20 ms |
| Ein Wandaufbau, mit Plansatz | 46 ms | 206 ms |
| Davon Angaben am Modell | 4 ms | 48 ms |
| Plankopf geändert, mit Plansatz | 175 ms | 409 ms |
| Kopie auf der Oberfläche | unter 1 ms | unter 1 ms |

Bei den Quellen am Modell rechnet nur Betroffenes neu. **Bei den Blättern ist das nicht erreicht:** Jede Änderung am Modell prüft alle Blätter neu, 34 am Wohnhaus und 42 am Hotel. Welche Bauteile eine Zeichnung liest, ist heute nicht bekannt. Wiederverwendet werden Blätter nur, wenn das Modell gleich bleibt.

## Prüfstand

- Gezielte Tests unter Linux: Offenliste, Planbuch, Anschlussdetails, Einstieg, Werkblätter und Bedienung. Ergebnis: 328 bestanden, 2 fehlgeschlagen, 2 ausgelassen.
- Danach geändert und noch nicht übersetzt: die Zuordnung des Geschosses in `planbuch/offenliste.rs` und die Sichtbarkeit von `geschoss` in `ausfuehrung/geruest.rs`.
- Die Ansicht ist nur über ihre Texte im Test geprüft, in zwei Fenstergrößen. Am laufenden Programm hat sie noch niemand angesehen.
- Kein Gesamtlauf aller Tests und kein Bau unter Windows.

## Offene Punkte

1. Letzte Korrektur übersetzen, die Tests `offenliste` wiederholen und die Zeiten neu messen.
2. Nach einer Änderung am Modell nur die betroffenen Blätter prüfen.
3. Ändern sich die Maße eines Fensters, legt „Ausführungssatz“ ein weiteres Fensterblatt an. Die Offenliste verlangt dagegen nur, das vorhandene nachzuführen. Das Anlegen vergleicht die Prüfzahl der Maße mit.
4. Ändern sich nur Nordrichtung oder ±0,00, lehnt das Nachführen aus PLN-18 ab, weil sich keine Zeichnung geändert hat. Der offene Punkt bleibt dann auf dem Blatt stehen.
5. „Keine Brandabschnitte nötig“ lässt sich nicht festhalten. Der Eintrag bleibt deshalb nicht prüfbar, und das Projekt erreicht insgesamt keine 100 %.
6. Einige Zeichner melden Angaben, die das Modell gar nicht aufnehmen kann, etwa Werkstoff und Profil des Fensterrahmens. Auch diese Einträge bleiben offen.
7. Die Quellen unter „Noch nicht angebunden“ fehlen.
