# Was verbirgt sich in der Lücke?

Ein rechteckiger Bereich ohne Messpunkte kann eine Fensteröffnung oder eine vor der Wand stehende Verdeckung sein. Ein Foto und der Abstand zum Boden helfen bei der Zuordnung. Prüfe zuerst, ob du auf dem Foto die richtige Wand und dieselbe Öffnung siehst.

## Vom Scan zum Bild

1. Im unveränderten Beispielwohnhaus **Aufmaß → Laserscans → Wohnung mit Nische → Punktwolke → Flächen → Flächen suchen → Raum ableiten** wählen.
2. Unter **Wandansicht** eine Lücke auswählen. Im schmalen Fenster zeigt **Maße** die Eingabefelder. Du kannst sie direkt als **Fenster**, **Tür**, **Verdeckt** oder **Ungeklärt** einstufen.
3. **Mit Bild prüfen** öffnet die lokale Zuordnung. Für die Übung **Fensterbeispiel** wählen. Das Bild ist eine synthetische Testfläche. Für eigene freigegebene Aufnahmen kannst du **Foto wählen …** verwenden. Bei einer übernommenen Kameraorientierung gelten die Pixelkoordinaten im aufrecht angezeigten Foto.
4. Über der Öffnung einen Rahmen aufziehen. Menschen, private Gegenstände, Beschriftungen und andere Grundstücke aussparen. **Ausschnitt prüfen** zeigt genau den neu kodierten Bildbereich. Bei schmalem Fenster öffnet **Prüfart wählen** die Werkzeuge. **Anderer Ausschnitt** verwirft den Bildvorschlag und führt zur Auswahl zurück.

![Ausschnitt im Beispielbild](../Fenster/0.9.9/1280/Bildrahmen.png)

## Drei Prüfwege

**Kanten auswerten** sucht lokal deutliche senkrechte und waagrechte Kontraste. Bei einer erkennbaren Rahmenstruktur mit Mittelsteg und einer Brüstung kommt ein Fenster in Betracht. In anderen Fällen bleibt die Entscheidung oft offen. Eine glatte Tür, Schatten oder senkrechte Fugen können das Verfahren täuschen.

**Lokale KI beauftragen** verwendet die drei Maße, Kantenpositionen, Abdeckung und Helligkeit. Das lokale Sprachmodell erhält keine Bildpixel. Seine Antwort nennt die vermutete Klasse, eine Beobachtung und die nötige Kontrolle. Die vorhandene lokale Modellkonfiguration muss verfügbar sein.

**ChatGPT-Freigabe prüfen** benötigt ein in **KI und Konto** angemeldetes und getestetes Modell. Prüfe den Empfänger, das ausgewählte Modell, Bild, Maße und die Anweisung. Erst nach deiner ausdrücklichen Bestätigung und **Jetzt senden** beginnt die Übertragung an OpenAI. Die Originalaufnahme, ihr Dateipfad, weitere Bauteile sowie Audio und Video bleiben lokal. Das Modell muss Bildeingaben akzeptieren. Ein Texttest bestätigt diese Fähigkeit noch nicht. Die [Vorgaben für die ChatGPT-Plannutzung](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) unterscheiden je nach Modell zwischen den unterstützten Eingaben. Ein bereits ausgelöster Auftrag kann auch nach Abbruch das Kontingent oder aktivierte Credits belasten. Es gibt keinen automatischen Wechsel auf einen API-Schlüssel.

## Die Entscheidung bleibt bei dir

Prüfe **Vorschlag**, **Noch zu prüfen** und den Schritt im Entwurf. Mit **Verdeckt** oder **Ungeklärt** bleibt die Wand geschlossen. Eine bodengleiche Tür setzt die Brüstung auf null und bewahrt die Oberkante. Dabei kann sich die Höhe ändern. Kontrolliere vor allem diesen Übergang.

![Korrigierte Einordnung aus einer simulierten Antwort](../Fenster/0.9.9/1280/Bildkorrektur.png)

**Vorschlag verwerfen** lässt die bisherige Zuordnung stehen. **In den Entwurf** übernimmt ausschließlich die ausgewählte Zeile. Danach sind alle vier Klassen und Maße weiterhin manuell bearbeitbar. Die Wandvorschau enthält frühere und gewählte Klasse sowie den Hinweis auf nachträgliche Änderungen. Erst nach der gemeinsamen Prüfung der Wände und Platten gelangt der Entwurf in das Modell.

Der Beleg in der Projektdatei enthält die Prüfsummen von Original, Ausschnitt und Bildpixeln, die Pixelgrenzen, die Bildmerkmale, den Auftragstyp, die damaligen Maße, die Antwort und die Entscheidung. Der Bildinhalt wird in diesem Arbeitsschritt nicht als Projektmedium kopiert. Bewahre die Originalaufnahme gesondert auf. Ein Beispiel oder Modellvorschlag bestätigt weder die tatsächliche Lage noch die Maßhaltigkeit eines Bauteils. Technische und verdeckte Schichten müssen unabhängig geprüft werden.

Nach dem erneuten Öffnen erreichst du den Beleg über **Quellen am Bauteil → Mit Scan prüfen**. Wähle die erfasste Öffnung im Scanvergleich. Bei schmalem Fenster auf **Maße** wechseln. **Originalfoto prüfen …** vergleicht die ausgewählte lokale Datei mit den gespeicherten Prüfsummen und zeigt den neu erzeugten Ausschnitt. Bei der Übung reicht **Beispielbild prüfen**. Falls die Stelle geschlossen blieb, findest du sie im Nachweis der betroffenen Wand.
