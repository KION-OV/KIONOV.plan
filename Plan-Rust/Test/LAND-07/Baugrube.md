# Baugrube und Erdmassen

28. Dezember 2026 · [Roadmap](../../Roadmap.md) · [Prüfblatt mit Handrechnung](Keller-Anbau.md) · [Prüfgrundstück](Grundstueck.csv) · [unabhängiges Raster](Keller-Anbau.cjs) · [Bauphasen am Hang](Bauphasen.md) · [Baugrund](../LAND-06/Baugrund.md)

Alle Maße und Bodenprofile sind synthetisch. Die Planung ist für einen realen Aushub nicht freigegeben.

## So geht es am eigenen Projekt

1. Unter **Gelände in 3D bearbeiten → Baugrube** auf **Grube aus Bauwerk zeichnen** klicken. Die Ecken des Bauwerks setzen, dann Arbeitsraum, Höhe der Sohle, Ausladung und Bauphase angeben. Die Sohle entsteht daraus. Freie Sohlen lassen sich weiterhin direkt zeichnen und bekommen ihr Bauwerk danach.
2. Unter **Kante der Sohle** jede Seite als Böschung, Verbau oder am Bauwerk festlegen. Verbau und Bauwerk stehen senkrecht.
3. Unter **Hinterfüllung** Phase und Material eintragen. Sie reicht bis zum Endgelände oder bis zu einer Höhe. Das Bauwerk bleibt frei.
4. Unter **Gefordertes Maß im Arbeitsraum** das Mindestmaß mit seiner Quelle hinterlegen. Das Programm gibt keinen Normwert vor.
5. Unter **Stützmauer** die Bauphase wählen. Ab dieser Phase steht die Mauer im Bild des Aushubs.
6. Unter **Bauphasen** Wiedereinbau und Abfuhr je Bodenklasse sowie die Zufuhr planen. **Noch offen** listet auf, was fehlt.

## Bilanz

Jede Phase rechnet zuerst den Aushub und danach die Hinterfüllung. Der Aushub geht vom Endgelände aus. Überschneiden sich zwei Gruben, zählt gewachsener Boden nur einmal. Wieder ausgehobene Hinterfüllung steht als eigenes Material in der Liste und zählt zur Klasse Boden. Oberboden deckt keine Hinterfüllung ab. Alle Mengen sind feste Masse ohne Auflockerung und Verdichtung.

| Phase | Oberboden | Kies | Fels | Hinterfüllung ausgehoben | Aushub | Hinterfüllung eingebaut |
|---|---:|---:|---:|---:|---:|---:|
| 1 Keller | 50,793 | 245,554 | 113,573 | 0 | 409,920 | 0 |
| 2 | 0 | 0 | 0 | 0 | 0 | 169,920 |
| 3 Anbau | 11,891 | 42,840 | 0 | 18,124 | 72,855 | 0 |
| 4 | 0 | 0 | 0 | 0 | 0 | 27,855 |

Das sind Sollwerte in m³ aus dem [Prüfblatt](Keller-Anbau.md). Das [Raster](Keller-Anbau.cjs) mit 1 cm Zellweite rechnet die Volumen ohne das Rust-Programm nach. Alle elf Vergleichswerte weichen um weniger als 0,05 m³ ab. Bleibt die Kellergrube offen, ergeben beide Gruben zusammen 464,651 m³.

Mengen ohne Bodenklasse aus älteren Projekten bleiben gültig. Das Lager je Klasse ist dann nur eine Obergrenze und wird so benannt.

## Was offen bleibt

Das Programm rechnet Geometrie und Mengen. Es bemisst weder Verbau noch Stützmauern. Folgende Punkte erscheinen im Editor, im Prüfblatt und beim KI-Agenten, solange sie zutreffen:

- Aushub ohne Bodenwerte und Schichten ohne Einstufung
- Grundwasser in der Sohle nicht gemessen oder über der Sohle gemessen
- Standsicherheit der Böschung ungeprüft oder nur vorgeprüft
- Verbau mit Ansichtsfläche, Stützmauer und benachbarter Bestand ohne Nachweis
- Arbeitsraum ohne Mindestmaß oder kleiner als gefordert
- Hinterfüllung ohne Herkunft, ohne geklärte Eignung oder neben einer offenen Grube
- Aushub aus einer belasteten Fläche

Ein Aushub unter einem bereits errichteten Bauwerk wird abgewiesen. Eine Unterfangung gehört ins Tragwerk.

## Tests

In [erdtest.rs](../../src/gelaende/erdarbeit/hanghaus/formen/erdtest.rs):

- `baugrube_keller_und_anbau_ueberschneiden_sich` · Abnahmefall mit Volumen je Phase und Material, Lager je Klasse, Belastungsfläche und offener Kellergrube
- `baugrube_verbau_und_grenzfaelle` · eine und alle Seiten verbaut, abgewiesene Eingaben
- `baugrube_mauer_mit_bauphase`
- `erdbau_speichern_und_ruecknahme`, `erdbau_alte_dateien_bleiben_gleich`
- `erdbau_agent_und_hand_mit_gleicher_wirkung` · Fachauftrag **Baugrube planen**
- `erdbau_bedienung_am_eigenen_projekt` · mit Maus in vier Fenstergrößen

## Stand der Prüfung

Das unabhängige Raster ist gelaufen. Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Bilder `Baugrube-Phase-1` bis `Baugrube-Phase-4` und `Baugrube-Pruefen` sind aufgenommen und angesehen.

## Offen

- fachliche Abnahme an einem echten Projekt
- Bemessung von Verbau, Stützmauer und Unterfangung im Tragwerk
- Auflockerung, Verdichtung und Einbau in Lagen
- unterschiedliche Böschungsneigung je Seite, Bermen und Rampen
- Übernahme des Bauwerks aus dem Gebäudemodell, der Umriss wird gezeichnet
