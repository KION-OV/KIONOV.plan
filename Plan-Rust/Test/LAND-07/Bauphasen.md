# Wohnhaus am Hang mit Anbau

14. Dezember 2026 · [Roadmap](../../Roadmap.md) · [Vorgängerfall mit zwei getrennten Gruben](../LAND-02/Freies-Gelaende.md) · [Rust-Modell](../../src/gelaende/erdarbeit/hanghaus/formen.rs)

Alle Maße, Bodenprofile und Kennwerte sind synthetisch. Der Fall prüft die Software. Die Planung ist für einen realen Aushub nicht freigegeben.

## Das Beispiel öffnen

1. Im Startfenster **Wohnhaus am Hang** wählen. Rechts **Gelände in 3D bearbeiten** öffnen. Unter **Höhenpunkt** auf **Bauphasen am Hang** klicken. Die Vorlage ersetzt die aktuelle Vorschau. Die Messdaten des Bestands bleiben erhalten.
2. **Phase 1** zeigt die sechseckige Hauptgrube mit 102 m² Sohle auf 636,60 m. In **Phase 2** kommt eine 5 × 4 m große, teilweise überlappende Vertiefung auf 636,20 m dazu. Ziehen dreht die Ansicht. Mit dem Mausrad lässt sich der Ausschnitt ändern.
3. **Baugrund** zeigt die fünf einzelnen Messstellen. Unter **Schichten** zwischen **Körper** und **Profilschnitt** wechseln. Den Schnitt beispielsweise auf X = 6 m durch B1 legen und zwischen den Phasen wechseln. Die dunkle Linie zeigt den jeweiligen Geländeanschnitt. Die Schichten beziehen sich auf den gemessenen Bestand. Die Bohrungen erfassen keine flächige Grundwasseroberfläche.
4. Unter **Nachweis** zuerst **Grube 1** ansehen. Quelle, Annahmen und Ergebnis gehören zusammen. **Grube 2** besitzt absichtlich keine Kennwerte. Unter **Kennwerte erfassen** können eigene Eingaben geprüft werden. Der Eintrag bleibt bei fehlenden Angaben unvollständig.
5. Unter **Bauphasen** die geplanten Bewegungen ändern. **Prüfblatt speichern** schreibt die aktuelle Vorschau oder den Projektstand als lokale Textdatei mit Revision, Bohrprofilen, Mengen und Berechnungsansatz. Vorhandene Dateien bleiben geschützt.
6. **Änderungen prüfen** zeigt den Unterschied zum Projektstand. **Gelände übernehmen** schreibt alle Änderungen gemeinsam ins Modell. Strg+Z nimmt diesen Schritt zurück. Beim Speichern als `.kplan` bleiben die Eingaben erhalten. Abgeleitete Ergebnisse werden beim Öffnen neu berechnet.

## Eine eigene Sohle zeichnen

Im unveränderten Projekt **Baugrube → Freie Sohle zeichnen** wählen. Nacheinander drei bis 64 Punkte auf die Geländeoberfläche setzen. Über **Kontur schließen** abschließen. Jede Ecke lässt sich als Griff oder numerisch bearbeiten. Das Werkzeug erlaubt auch einspringende Ecken. Im Modell sind bis zu 16 Gruben und 16 Phasennummern möglich. Die Böschung hat je Grube ein einheitliches Verhältnis von horizontaler Ausladung zu Höhe. Die Eckanschlüsse werden auf Gehrung berechnet.

Die Sohle muss vollständig unter dem Ausgangsgelände bleiben. Selbstüberschneidungen, sehr spitze Winkel und Anschnitte der Grundstücksgrenze können eine Korrektur erfordern. Gleichzeitige Gruben dürfen sich nicht im Aushubvolumen überschneiden. Zeitlich gestaffelte Gruben werden vom jeweils verbleibenden Gelände abgezogen. Bei zu aufwendigen Verschneidungen fordert der Editor eine Vereinfachung an. Innere Aussparungen sind offen. Verbau, Arbeitsraum und Hinterfüllung beschreibt [Baugrube und Erdmassen](Baugrube.md).

## Bilanz in Kubikmetern

| Phase | Oberboden | Kies | Schluff | Unbekannt | Neuer Aushub | Restvorrat |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 34,572 | 280,124 | 109,235 | 5,394 | 429,326 | 279,326 |
| 2 | 12,179 | 46,991 | 18,604 | 11,641 | 89,415 | 333,740 |

Insgesamt sind es 518,740 m³. Die Summen verwenden ungerundete Werte. Phase 1 führt 150 m³ ab. Phase 2 verbucht 35 m³ Wiedereinbau. Die 8 m³ externe Zufuhr werden separat erfasst. Der Vorrat bezieht sich ausschließlich auf das ausgehobene Material. Umrechnungen für Auflockerung und Verdichtung sowie die stoffliche Eignung für den Wiedereinbau sind offen. Die Bilanz des Endgeländes bleibt vom temporären Aushub getrennt.

Die Schichtgrenzen beruhen auf linear interpolierten Tiefen innerhalb von Bohrdreiecken mit gleich benannten Schichten in gleicher Reihenfolge. Gebiete außerhalb der Abdeckung, unter der letzten Sondierung und oberhalb der Bestandsoberfläche bleiben unbekannt. Auch widersprüchliche Profile erzeugen Lücken. Aus den Profilen folgt kein automatischer Ansatz für Scherfestigkeit oder Porenwasserdruck.

## Was die Böschungsrechnung aussagt

Die [lokale Rechnung](../../src/gelaende/erdarbeit/hanghaus/formen/nachweis.rs) betrachtet eine unendlich lange, homogene Böschung unter Eigengewicht mit paralleler Gleitfuge. Siehe [USACE EM 1110-2-1902, Anhang C](https://www.publications.usace.army.mil/Portals/76/Publications/EngineerManuals/EM_1110-2-1902.pdf#page=85). Für den Einzelversuch gilt eine horizontale Ausladung von 0,65 m pro Meter Höhe. Angenommen sind φ′ = 30°, c′ = 3 kPa, γ = 20 kN/m³, vertikale Tiefe z = 0,50 m und u = 2 kPa.

Mit β = arctan(1 / 0,65) ergibt sich σ = γ z cos² β = 2,970 kPa. Nach Abzug von u verbleiben 0,970 kPa wirksame Normalspannung. τ = γ z sin β cos β beträgt 4,569 kPa. Der Faktor F = (c′ + (σ − u) tan φ′) / τ beträgt **0,7791**. Er unterschreitet das frei angenommene Vergleichsziel 1,3. Dieser Zielwert ist keine nationale oder regionale Normvorgabe.

Bei fehlenden Eingaben oder nicht positiver wirksamer Normalspannung wird kein Faktor ausgewiesen. Der Ansatz erfasst weder endliche Grubenecken noch Schichtwechsel, Bauzustandswechselwirkungen, Grundwasserströmung, Auflasten, Verbau, Stützwände oder die Gesamtstandsicherheit. Auch das Überschreiten eines Vergleichsziels ersetzt keine geotechnische Fachprüfung. Für das tatsächliche mehrschichtige Gelände ist das homogene Rechenbeispiel kein vollständiger Nachweis.

## Prüfstand

Der Windows-Entwicklungsbuild von KIONOV.plan 0.9.9 öffnete das Hanghaus über den Projekteinstieg. Im 3D-Editor wurden beide Phasen, der Schichtkörper, der Profilschnitt und die hervorgehobene Unterschreitung geprüft. Das [Prüfblatt der Vorschau](Beispiel.txt) stammt direkt aus dem Windows-Speicherdialog. Die gespeicherte Datei wurde wieder eingelesen. Im Arbeitsfenster bleibt diese Vorschau in Phase 2 ohne Übernahme geöffnet.

Der [Rastervergleich](Pruefen.cjs) liest das [Zielnetz vor dem Aushub](Zielnetz.json) und das gespeicherte Prüfblatt. Er berechnet in 3,96 Millionen Zellen von 1 cm Seitenlänge die beiden Sohlen, den Verschnitt und die Schichttiefen aus fünf Bohrungen. Gegenüber dem Rust-Verfahren verwendet er eine eigene Berechnung für Grubenschnitt und Schichtmengen. Das Eingangsgelände teilen sich beide Verfahren. Das Ergebnis ist ein numerischer Vergleich am selben Modell, keine unabhängige Vermessung.

| Prüfung | Rust | Kontrollrechnung |
|---|---:|---:|
| Aushub Phase 1 in m³ | 429,325613 | 429,325399 |
| Aushub Phase 2 in m³ | 89,414507 | 89,414467 |
| Unbekannt Phase 1 in m³ | 5,394052 | 5,394000 |
| Unbekannt Phase 2 in m³ | 11,641022 | 11,641010 |
| Faktor der lokalen Vorprüfung | 0,7791 | 0,779114 |

Die Gegenrechnung prüft zusätzlich jede Materialzeile und jeden Vorrat mit einer Toleranz von 0,01 m³ gegenüber der gerundeten Ausgabe. In drei Fehlerversuchen wurden nur im Speicher die Kiesmenge der ersten Phase, der Endvorrat und der Böschungsfaktor einzeln verfälscht. Alle drei Abweichungen wurden erkannt. Der [ebene Referenzfall](../LAND-02/L-Hof.cjs) liefert für zwei zeitlich versetzte Gruben 249,5002 m³ im Raster und 249,5000 m³ analytisch. Eine konkave L-Sohle, ein schiefwinkliger Rand, eine bereits ausgehobene Folgephase, fehlerhafte Zuordnungen, zu hohe Abfuhr, widersprüchliche Profile und unwirksame Normalspannungen haben eigene Rust-Tests.

### Prüfung wiederholen

Im Ordner `Plan-Rust` mit vorbereitetem Rust-Werkzeugsatz und lokal verfügbaren Abhängigkeiten ausführen.

```powershell
cargo test --workspace --locked --offline -- --test-threads=3
cargo test --locked --offline -p kionov-plan -- hanghaus gelaende:: einstieg:: --test-threads=3
node Test/LAND-07/Pruefen.cjs
node Test/LAND-02/L-Hof.cjs
node Test/LAND-02/Pruefen.cjs
node Test/LAND-01/Pruefen.cjs
node Roadmap/Bauen.cjs
node Roadmap/Test.cjs --edge
```

Zum erneuten Abgleich des Eingangsnetzes im Test `hanghaus_phasen_mengen_profil_und_datei` die Umgebungsvariable `KIONOV_H1_TIN=1` setzen und mit `--nocapture` ausführen. Die Zeile mit dem Präfix `H1_TIN ` enthält die 126 Dreiecke vor dem Aushub als JSON. Für einen neuen Export das unveränderte Beispiel als Vorschau laden und unter einem freien Dateinamen speichern.

Beide vollständigen Testläufe, einschließlich der Wiederholung nach den Anzeigekorrekturen, bestanden jeweils 893 Tests, davon 779 für die Anwendung, 46 für das Aufmaß, 18 für die Bildverarbeitung und 50 für den Geometriekern. Der gezielte Durchlauf bestand 59 Tests. Die Eingabetests mit 1440 × 900, 1280 × 720 und 720 × 640 prüfen den Wechsel zwischen den Werkzeugen, die gemeinsame Übernahme und die Rücknahme. Weitere Tests prüfen das Zeichnen per Maus, Altdaten, Konflikte, Speichern und Wiederöffnen einer `.kplan`-Datei. Die Offline-Roadmap bestand den Edge-Test bei fünf Breiten.

Offen bleiben Linux und Grat, ein optimierter Release-Build, die Prüfung an realen Bohrungen und eine unabhängige fachliche Abnahme. Auf kleinen Fenstern erfordern die rechten Eingabebereiche Scrollen. Der Geländeeditor bleibt eine separate Arbeitsansicht mit einer horizontalen Werkzeugleiste. Die durchgängige Fachnavigation und vollständige italienische Fassung stehen noch aus.
