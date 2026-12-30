# BIM-47 · Zusammenspiel der neuen Bauteile

**Stand 29. Dezember 2026:** Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein. Die Prüfbilder sind aufgenommen und angesehen.

Dachöffnungen, Wintergarten, mehrere Häuser, Glastrennwände, Schornsteine und Balkone entstanden in getrennten Paketen. BIM-47 schließt die neun Lücken zwischen ihnen. Die Sollwerte stehen in der [Handrechnung](Handrechnung.md), die Nummern sind dieselben.

## Was sich ändert

| Nr. | Bisher | Jetzt |
|---|---|---|
| 1 | Der Brandschutz sah das Dach als geschlossene Fläche. | Lichtkuppel, Dachausstieg, Lüfter und Dachfenster gehen von der Grenzfläche ab. Jeder Einbau braucht einen eigenen Beleg. Ohne Beleg oder über zwei Abschnitten steht ein Hinweis da. |
| 2 | Eine Leitung in der Öffnung einer Dachplatte galt als Kollision. | Öffnungen von Dacheinbauten und Lufträume sind frei, auch runde und schräge. |
| 3 | Ein später angelegtes Dach überdeckte den Wintergarten. | Platten und Dach enden an der Hauswand. Reicht ein von Hand gezeichnetes Dach darüber, nennt ein Hinweis die Fläche. |
| 4 | Gelände und Leitungen im Außenbereich ließen sich an jedem Haus eintragen, die Gartenbilanz kannte nur eines. | Der Außenbereich gehört zu Haus 1. Hand und KI-Agent erhalten dieselbe Meldung. Die Bilanz zählt jedes Haus an seiner Lage. |
| 5 | Ein gleichnamiger Wandtyp mit anderem Aufbau wurde still übernommen. | Eine Meldung nennt die Unterschiede. Der vorhandene Typ gilt weiter. |
| 6 | Das Glasraster fehlte im Raumtyp und in Kopien. | Raum- und Geschosstypen führen es, auch gespiegelt. Gruppen- und Geschosskopien nehmen es mit. |
| 7 | Ein Schornsteinzug änderte die Raumfläche nicht. | Er geht in jedem Geschoss ab, durch das er läuft. Raumtabelle, Raumbuch, Energiezonen, Brandabschnitte und IFC-Flächen folgen derselben Regel. Für die Wohnfläche gelten die Grenzen aus § 3 Abs. 3 Nr. 1 WoFlV. |
| 8 | Umbauphasen kannten keine Balkone. | Balkone stehen als Bestand, Rückbau oder Neubau in Plan, Liste, Umbauakte, Export und Mengenliste. |
| 9 | Unter „Raumluft“ standen Heizlast und Verluste in W/K. | „Raumluft“ nennt nur Luftmengen. Heizlast und Wärmeverlust je Raum stehen unter „Energie“. |

## Balkone im Umbau

- Verglichen wird über die Kennung, etwa BK-01. Eine andere Form, Höhe, Dicke oder Schicht gilt wie bei Wänden als Rückbau und Neubau. Name, Lasten und das Ziel der Entwässerung zählen nicht als Umbau, ebenso wenig eine nachgetragene Angabe.
- Die Mengenliste führt den Rückbau mit dem Beton der Platte und der Fläche als „Balkon abbrechen“. Einen Preisvorschlag gibt es dafür nicht, der Posten bleibt bis zur Wahl eines Preises offen.
- Der Export der Umbauphasen enthält zusätzlich `Balkone.csv`, sobald es Balkone gibt.
- Gemerkte Stände und Varianten bringen ihre Balkone mit.

## Ältere Projekte

- Alle neuen Felder sind freiwillig. Dateien ohne sie öffnen sich wie bisher.
- Ein Bestand aus einer älteren Datei nennt keine Balkone. Sie erscheinen dann als offen, nie als neu. „Bestand neu festlegen“ schließt die Lücke. Übernimmt jemand einen älteren Stand, bleiben die heutigen Balkone stehen.
- Angaben zum Außenbereich an einem anderen Haus bleiben erhalten und lassen sich dort weiter bearbeiten. Die Prüfung der Häuser weist darauf hin.
- Hatte ein Raumtyp schon eine Glastrennwand, zeigt er das Raster nach der nächsten Änderung als Abweichung.

## Tests

Je Punkt gibt es einen kleinen Fall mit Handrechnung oder erwarteter Meldung. Die Fälle mit einer Änderung am Projekt prüfen auch Rücknahme, Speichern und Öffnen.

| Nr. | Datei unter `src` |
|---|---|
| 1 | `brandschutz/tests/dach.rs`, `dacheinbau/tests/platte.rs` |
| 2 | `netze/koordination/tests.rs` |
| 3 | `vorbau/tests/dachlage.rs` |
| 4 | `gelaende/erdarbeit/hanghaus/formen/garten/tests.rs`, `hausgruppe/tests.rs` |
| 5 | `typen/zuweisen.rs` |
| 6 | `raumtypen/tests/glasraster.rs` |
| 7 | `schornstein/tests/raumflaeche.rs`, `einheiten/tests.rs`, `raumdaten/tests.rs`, `analyse/tests.rs` |
| 8 | `phasen/balkone.rs`, `mitrechnung/mengenliste/tests.rs` |
| 9 | `mitrechnung/energie/tests.rs` |

Für die Sichtprüfung ist „Balkone-Umbau“ neu vorbereitet. „Kennzahlen-Energie“ und „Kennzahlen-Raumluft“ aus LIVE-03 zeigen Punkt 9.

## Kollisionsprüfung vom 30. Dezember 2026 · in Prüfung

KOD-06 hatte bereits eigene Grundkörper. KOD-01 und KOD-05 schneiden jetzt die Leitungsfläche gegen die geneigten Körper und die verbleibende Platte. Die Prüfung umfasst auch Podeste, Handläufe, Pfosten, Reinigungstüren, Schachtwände, Kabine, Fahrraum und Grube. Eine Zustimmung gilt nur für die zugehörige Strecke. Änderungen an geführten Öffnungen oder Abstandsquellen erfordern eine neue Prüfung.

Unter **Koordination → Kollisionen & Wartungsräume** einen Befund auswählen, im Grundriss zeigen oder den Prüfbericht kopieren. Der Bericht unterscheidet Kollision, Abstand, Wartungsbereich, offene Angaben und hergestellte Durchbrüche.

| Synthetischer Fall | Handrechnung und Soll |
|---|---|
| Rampe mit 10 % Steigung und 200 mm Dicke | Bei X 4,00 ± 0,05 m beginnt die Unterseite bei 3,95 × 0,10 − 0,20 = 0,195 m. Ein 100 mm hoher Kanal auf 0,145 m berührt sie, auf 0,146 m schneidet er sie. |
| Aufzug | Wand bei Y 6,80 m, Kabel bis 6,70 + 0,05 m. 50 mm frei bei 100 mm Prüfvorgabe. Die Sohle reicht 1,20 + 0,25 = 1,45 m unter den Halt. Ein 100 mm hoher Kanal auf −1,40 m trifft sie, auf −1,51 m bleibt er frei. |
| Schornstein | Außenkante bei 0,10 + 0,12 = 0,22 m, Öffnung bis 0,24 m. Ein 10 mm breiter Strang bei 0,230 m passt, bei 0,224 m trifft er den Zug, bei 0,236 m die Platte. 60 mm über der Mündung bleibt ein 100 mm hoher Kanal frei. |

**Lokal bestanden** sind vier isolierte Rust-Prüfungen mit PLAN-Geometrie und synthetischen Modelldaten, darunter der Viergeschossfall und zwei bestehende Öffnungsfälle. Die Modellanbindung war im isolierten Lauf vereinfacht. Die Ergebnisse vom 29. Dezember gelten nur für den damaligen Stand.

**Offen** bleiben der integrierte Lauf einschließlich Referenzhotel, Ausnahmen, Rücknahme, Speichern und Wiederöffnen, die Sichtprüfung am Programmeinstieg, große Netze und die Fachabnahme. Der Vorplatz hat nur eine Grundfläche. Ohne Höhenangabe entsteht dort kein zusätzliches Schutzvolumen. Ohne Dachfläche gilt die Höhe ab Dachplatte vorläufig. Separate mehrschichtige Decken und Rauchrohre sind keine eigenen Prüfkörper.

## Grenzen

- **Kollisionen, früherer Stand vor KOD-06:** Schornstein, Aufzug und Rampe füllen ihre Öffnung. Sie haben in der Prüfung keinen eigenen Körper, deshalb bleibt die Platte dort ein Hindernis.
- **Brandschutz:** Flachdächer über einem niedrigeren Geschoss sind weiterhin nicht erfasst.
- **Wintergarten:** Beim Kopieren eines Geschosses gehen seine Wände weiter mit. Dächer anderer Geschosse werden nicht verglichen.
- **Glasraster:** Beim Teilen einer Glastrennwand im Umbau geht das Raster nicht auf beide Stücke über.
- **Schornstein:** Der Zug ändert die Mengen von Estrich und Belag nicht. Im IFC-Export stimmen Nettofläche und Nettovolumen, der Raumkörper selbst hat keine Aussparung. Hängt der Zug im untersten Geschoss höchstens 1,50 m unter der Decke, geht dort nichts ab.
- **Balkone im Umbau:** Die Menge ist der Beton der Platte. Anschluss, Belag, Abdichtung und Geländer eines Rückbaus fehlen in der Mengenliste. In der Umbauakte lassen sich zu Balkonen noch keine Entscheidungen festhalten. Die Wandschnitte der Umbauphasen zeigen sie nicht.
- **Energie:** Die Heizlasten der Räume ergeben zusammen mehr als der Verlust des Gebäudes, weil im Raum ein höherer Mindestluftwechsel gilt. Im Variantenvergleich zählt nur das Gebäude, Raumwerte stehen dort ohne Urteil.
