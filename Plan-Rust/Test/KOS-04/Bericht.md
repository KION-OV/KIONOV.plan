# KOS-04 · Preise ohne Zutun

Stand 29. Dezember 2026 · Paket KOS-04

Baukosten stehen beim Zeichnen sofort in der Leiste. Bisher musste jemand das Richtpreisverzeichnis von Hand laden, und viele Bauteile blieben ohne Preisvorschlag.

## Umgesetzt

| Teil | Inhalt |
| --- | --- |
| [Beilage](../../src/richtpreise/beilage.rs) | Liegen die beiden amtlichen Dateien im Ordner `Richtpreise` neben dem Programm, liest PLAN sie beim ersten Start im Hintergrund ein und legt den Katalog im Benutzerkonto ab. Weitere Ausgaben liegen in Unterordnern. Unveränderte Dateien werden nicht noch einmal gelesen. |
| [Vorausgabe](../../src/richtpreise/vorausgabe.rs) | Nennt die Ausgabe 2026 für eine Position keinen Preis, gilt der Preis der Vorausgabe zuzüglich 1,75 %. Grundlage ist das Rundschreiben Nr. 2 der AOV vom 9. Juli 2026. Die Quelle am Preis nennt Ausgabe und Zuschlag. Ohne geladene Vorausgabe bleibt der Preis offen. |
| [Vorschläge](../../src/mitrechnung/kosten/zuordnung.rs) | Neue Vorschläge für Bodenbelag, Trittschalldämmung, Stufenbelag, Wandfuß, Gefälle- und Holzfaserdämmung, Lattung, Dachbegrünung, Attika, Stützen aus Stahlbeton, Balkonanschluss, Rückbau, Aufzug und Photovoltaikmodule |
| Annahmen | Fehlt im Modell eine Angabe, rechnet der Vorschlag mit einem genannten Wert. Er steht in der Leistung, etwa „Betonstahl, angenommen 80 kg je m³“, und in den Annahmen der Leiste. |

Die amtlichen Dateien gehören nicht ins Repository. PLAN lädt nichts aus dem Netz.

## Angenommene Werte

Eigene Ansätze für den Überschlag. Sie ersetzen keine Statik und lassen sich im Bereich „Baukosten“ überschreiben oder durch eine andere Position ersetzen.

| Bauteil | Annahme |
| --- | --- |
| Betonstahl je m³ Beton | Wand 70 kg, Decke 100 kg, Bodenplatte 80 kg, Streifenfundament 50 kg, Einzelfundament 80 kg, Treppe 120 kg, Balkon 130 kg, Stütze 150 kg |
| Sparren | 8 cm breit, 70 cm Abstand, Höhe wie die Dämmlage, sonst 20 cm |
| Stufenbelag | 29 cm Auftritt, also 3,4 m Stufe je m² Trittfläche |
| Rückbau | 1,8 m² je Fenster, 2,0 m² je Tür |
| Wandfuß | Stahlbetonwand 20 cm dick, Innenputz 15 mm |
| Ausführung | Bodenbelag Fliesen 30 × 30 cm, Teppich als Webteppich, Trittschalldämmung aus Mineralwolle, Attika mit 670 mm Zuschnitt, Dachrinne mit 330 mm Zuschnitt, Aufzug 630 kg mit 6 Haltestellen, Modul mit 370 bis 400 Wp |

## Handrechnung

Der [Prüfraum aus KOS-02](../KOS-02/Pruefblatt.md) enthält den Betonstahl jetzt von Anfang an: 5,52568 m³ × 80 kg × 2,00 EUR = 884,11 EUR, zusammen 12.585,26 EUR. Mit eigenen 100 kg je m³ kommen 5,52568 × 20 × 2,00 = 221,03 EUR hinzu.

Ersatz aus der Vorausgabe mit einem erfundenen Preis: 187,33 EUR/m³ × 1,0175 = 190,61 EUR/m³, bei 20 cm Dicke 38,12 EUR/m².

## Prüfstand

29. Dezember 2026, Linux, Testprofil: bestanden im gemeinsamen Lauf mit [KOS-05](../KOS-05/Bericht.md). Anteil der Bauteile mit Preisvorschlag:

| Gebäude | Mit Vorschlag |
| --- | --- |
| Wohnhaus | 56 von 61 |
| Umbau | 119 von 125 |
| Hotel | 879 von 889 |
| Büro | 737 von 748 |
| Mehrfamilienhaus | 555 von 582 |

Ein Vorschlag enthält nicht immer einen Preis, weil das Verzeichnis 2026 Lücken hat.

## Offen

- Die Ausgabe 2025/1 liegt noch nicht bei. Bis dahin bleiben in der Ausgabe 2026 unter anderem Innenputz, Holzbau und Trittschalldämmung ohne Preis.
- Der Zuschlag von 1,14 % für Infrastrukturen ist nicht umgesetzt. PLAN rechnet mit dem Satz für den Hochbau.
- Ohne Vorschlag bleiben unter anderem Dachfenster, Plattenbeläge auf Balkonen, Sockelputz, einfache Dachlattung und Haustechnik.
- Bei Photovoltaik fehlen Unterkonstruktion, Wechselrichter und Leitungen.
- Prüfung der angenommenen Werte durch eine Fachperson und Praxistest an einem echten Vorhaben.
