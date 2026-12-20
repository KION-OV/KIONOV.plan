# Bildprüfung im Bestand

**Prüfstand 0.9.9 · Windows, synthetische Wohnung mit Nische**

Über [Bildprüfung](Bildpruefung.md) lässt sich derselbe Ablauf von Hand durchführen. Der Test untersucht die Grenze zwischen lokalem Foto, Agentenauftrag und bearbeitbarer Öffnung. Nur die beiden hier beschriebenen Aufträge stammen aus diesem Versuch. Es gab keine Anmeldung, Übertragung an OpenAI oder Aufnahme eines echten Gebäudes.

## Ergebnis am Fenster des ersten Raums

| Weg | Übergabe | Befund | Übernahme |
|---|---|---|---|
| Kanten direkt | Neu kodierter Ausschnitt innerhalb der App | Fenster | Liefert einen Hinweis zur manuellen Kontrolle |
| Simulierte Modellantwort | Fest eingebauter Testfall | Verdeckung | Zu Fenster korrigiert |
| Lokaler Dienst | Drei Maße, Kontrastkanten und Helligkeitsmerkmale | Fenster | Fenster gewählt |
| Manuell | Klasse und Maße der Öffnung | Fenster | Gleiche Bauteilgeometrie |

Der lokale Lauf hat einschließlich Dienststart 111,697 s benötigt. Der Dienst meldete sich als `kionov-local`. Das lokale Sprachmodell bewertete die Maße und Kanten, es sah kein Foto. Der Dienst vermutete eine Rahmenstruktur und regte an, die beiden senkrechten Kontrastkanten bei 52 und 942 Promille der Ausschnittbreite auf Rahmen oder Pfosten zu prüfen. Aus den Messwerten allein geht die konkrete Bauart nicht hervor.

Das Fenster **#132** gehört nach dem erneuten Öffnen zu Wand **#131**. Breite 2.100 mm, Höhe 1.250 mm, Brüstung 850 mm. Die Gegenprobe liest die Projektdatei separat mit SQLite, verknüpft den Beleg mit der stabilen Kennung des Modells und misst die Strecke zwischen beiden Endpunkten erneut. Die Wahl der Klasse bleibt vom ursprünglichen Vorschlag unterscheidbar. Die Vorhersage und die Herkunft werden beim Korrigieren erhalten.

## Prüfung der Bildgrenze

Zwei Bilder mit 900 × 510 Pixeln unterscheiden sich in 11.640 Farbkanalwerten außerhalb des freigegebenen Bereichs. Der Vergleich prüft alle 228.160 Pixel des 620 × 368 Pixel großen Ausschnitts und vergleicht die neu kodierten Dateien.

`45683aef7c008a5f2472e070d221ad34de9cc59c93adb00a0ac16c970a9ce6de` ist die SHA-256-Prüfsumme des Ausschnitts.

Der Test kontrolliert zusätzlich, dass die lokale Nachricht weder Bilddaten noch Dateihashes enthält. Die Rust-Tests prüfen die Zusammenstellung der externen Anfrage mit einer Testantwort, den Kontowechsel, die erforderliche aktive Freigabe und geänderte Ausgangswerte. Ein authentifizierter Bildauftrag mit einem zulässigen ChatGPT-Modell steht noch aus. Das gilt auch für Aufnahmen mit Spiegelungen, Gardinen, schrägen Laibungen und schwachem Licht.

## Reproduzieren

Im Projektordner mit einer lokalen Programmversion die Option `--bildbefund-test` verwenden. `--bildbefund-ki-test` startet zusätzlich den lokalen Sprachdienst. Die Gegenprüfung erwartet Python mit NumPy und OpenCV. Im Aufruf `python Test/AUF-13/Pruefen.py Lokal` liest sie den letzten erfolgreichen lokalen Lauf. `Bild` wählt den Kontrolllauf. Ein Ordnername wählt eine bestimmte Wiederholung.

- Antwort und Prüfwerte des lokalen Dienstes (`0.9.9-Lokal-01/Gegenprobe.json`, lokal) und Eingabe, Merkmale und gespeicherter Vorschlag (`0.9.9-Lokal-01/Ergebnis.json`, lokal)
- Lokales Aufnahmebeispiel mit Bauteilbezug (`0.9.9-Lokal-01/Bildpruefung.kplan`, lokal) zusammen mit dem benachbarten Ordner `Bildpruefung.kplan.Daten` kopieren
- Korrigierte Kontrollantwort (`0.9.9-Bild-01/Gegenprobe.json`, lokal) und [separate Auswertung](Pruefen.py)

Beide Versuche wurden mit dem Entwicklungsstand Schritte-1 ausgeführt. Der Versuch mit dem Sprachdienst ist eine Einzelbeobachtung. Die Antwort kann bei erneutem Start variieren.

Die optimierte Version 0.9.9-Fenster mit SHA-256 `BED4BE3E5C9586AB44F2F6FEB774E904E446881CF1282F3531E27037A968CEB4` wiederholte den Kontrolllauf (`0.9.9-Bild-02/Gegenprobe.json`, lokal). Der Ausschnitt, die korrigierte Klasse und das gespeicherte Fenster stimmten mit dem ersten Versuch überein.
