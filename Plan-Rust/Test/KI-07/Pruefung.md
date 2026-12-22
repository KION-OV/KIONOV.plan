# KI-07 · Konto und geprüfte Änderung

**Die manuelle Arbeit und die lokale KI bleiben ohne Anmeldung nutzbar.** Der Browser öffnet sich erst nach einer Aktion im Konto. Das Konto gehört zur Person am Gerät. Es wird weder im Projekt noch in der Übergabemappe gespeichert.

## Persönlicher Test ohne Gebäudedaten

1. Im Einstieg **KI und Konto** öffnen. Im Plan führt auch **Strg+K → KI und Konto** dorthin. Bei einem neuen Profil steht der Assistent auf **Auf diesem Gerät**.
2. **Mit ChatGPT anmelden** wählen. Im Systembrowser die angezeigte App und die Nutzung des ChatGPT-Plans prüfen. Bei Abbruch bleibt die Zeichnung lokal bedienbar. Zugangsdaten ausschließlich im Anmeldefenster von OpenAI eingeben.
3. **Modelle abrufen**. Nur die vom Dienst gelieferten Modelle sind auswählbar. Falls Astra oder Sol fehlen, ist der Zugriff auf diese Modelle in diesem Durchlauf ungeklärt.
4. Ein Modell wählen, **Testdaten und Anweisung ansehen** und die Kontoeinstellungen für Nutzung und Credits prüfen. Der Test beansprucht Kontingent. Der Prüfauftrag arbeitet ausschließlich mit einem synthetischen Fenster. **Testauftrag an ChatGPT senden** startet den Aufruf.
5. Die Anwendung muss die Änderung am Objekt 21 auf genau 125 mm prüfen. Eine zusätzliche Änderung oder ein abweichendes Ergebnis sperrt die Aktivierung. Erst nach Erfolg lässt sich **ChatGPT für die Planungs-KI wählen**.
6. Im Beispiel **Haus am Hof** ein Fenster wählen. Den Befehl für eine Änderung frei formulieren. Wenn die Oberfläche **Direkte Vorschau** zeigt, erkennt der lokale Maßparser die Aufgabe bereits vollständig. Für den Kontotest einen frei formulierten Auftrag wählen, der **Daten prüfen** anzeigt.
7. Eingabe und Modellausschnitt prüfen. Abbrechen muss ohne Modellaufruf zurückkehren. Bei **Einmal an ChatGPT senden** ausschließlich für diesen Versuch freigegebene synthetische Daten verwenden. Das Ergebnis im Plan mit dem Original vergleichen, einmal verwerfen und dann mit einer Korrektur übernehmen. **Strg+Z** muss das Original wiederherstellen.
8. Auf das Gerät zurückschalten, abmelden und den lokalen Neustart prüfen. Bei einem Fehler beim Widerruf auch die Verbindungen im Konto prüfen. Bei Kontowechsel die Modellfreigabe erneut testen.

## Prüfung vom 14. Dezember 2026

21 Kontotests bestanden. Die simulierten Antworten prüfen unter anderem Modellzuordnung, Verschiebung um 125 mm, Ablehnung zusätzlicher Änderungen, Kontowechsel, Abbruch, fehlende Nutzungsdaten und die beiden Fehlermeldungen für Nutzungslimits und vorübergehend nicht prüfbare Plannutzung.

Der getrennte Online-Test hat die öffentlichen OpenAI-Signaturschlüssel abgerufen. Der Modellendpunkt meldete ohne Anmeldung HTTP 401. Das bestätigt die Erreichbarkeit, aber noch keine persönliche Berechtigung. Die persönliche Abnahme der beiden erfolgreichen Aufrufe ist im folgenden Abschnitt dokumentiert.

## Live-Prüfung mit GPT-6.3-Astra am 14. Dezember 2026

KIONOV.plan unter Windows bestätigte die freigegebene Plannutzung und rief den persönlichen Modellkatalog ab. Der erste Auftrag erreichte das Antwortmodell `gpt-6.3-astra`. Der CAD-Kern bestätigte die Verschiebung um 125 mm nach rechts an der Testkopie. Der Dienst meldete für diesen Test 110 Eingabe- und 17 Ausgabetokens.

Nach Aktivierung des geprüften Modells wurde im synthetischen Beispiel **Haus am Hof** das Fenster 21 im Gästezimmer ausgewählt. Der zweite Auftrag lautete „Kannst du das markierte Fenster bitte 150 mm nach links schieben?“ Die Freigabe zeigte 116 Byte Nutzdaten für Auftrag und Auswahl, dazu die Werkzeuganweisung. Die Vorschau wies ChatGPT und GPT-6.3-Astra aus. Nach Prüfung wurde genau eine Öffnung geändert und das Ergebnis separat gespeichert.

| Kontrolle | Ausgangslage | Gespeicherter Stand |
|---|---|---|
| X-Koordinaten beider Kanten | 2,80 und 0,80 m | 2,65 und 0,65 m |
| Mitte ab Wandanfang | 10,20 m | 10,35 m |
| Breite × Höhe | 2,00 × 1,50 m | 2,00 × 1,50 m |
| Brüstung | 0,90 m | 0,90 m |

Die Wandachse läuft nach links. Deshalb steigt die Station. Die separat gelesene Projektdatenbank bestätigte die Endpunkte und die Station. Die SQLite-Integritätsprüfung war erfolgreich. ChatGPT zeigte die App als freigegeben. Die zusätzliche Nutzung von Credits war deaktiviert. Der angezeigte Kreditstand blieb gleich. Der genaue Anteil des Wochenkontingents je Auftrag war nicht ablesbar. Die Tokenzahlen des ersten Tests gelten ausschließlich für die Testkopie.

## Nachweise und Grenzen

- Lokale Modellläufe (`lokal.json`, lokal) betreffen das lokale Sprachmodell am synthetischen Büropark. Sie belegen keine Verbindung mit einem ChatGPT-Konto.
- Der [signierte Testfall](Pruefsignatur.json) enthält ausschließlich öffentliche Prüfwerte für die automatischen Tests. Eigene Tests prüfen unter anderem die Bindung an den Anmeldevorgang, manipulierte Antworten, Streaming, den verschlüsselten Speicher, Freigaben, Rücknahme und den Gleichlauf zur direkten CAD-Bearbeitung.
- Abbruch, Verbrauchslimit, Kontowechsel und Abmeldung unter realen Bedingungen bleiben offen. In diesem Ordner keine Zugangsdaten, Kontokennungen oder Rücksprungadressen protokollieren.
- Es gibt keinen automatischen Wechsel auf einen bezahlten API-Schlüssel. Für den Gebäudeentwurf verlangt die App ein geprüftes Astra-Modell. Ohne dieses bleiben lokale Vorschläge verfügbar.

## Welcher Weg arbeitet an meinem Entwurf?

| Bedienung | Verarbeitung | Nachweis |
|---|---|---|
| Lokal entwerfen | Rust erzeugt Aufteilungen aus Flächen, Lage, Nachbarschaft und Fensterzielen | Varianten und berechnete Abweichungen |
| Direkte Vorschau | Die lokale Befehlserkennung übersetzt eine eindeutige Maßangabe | Vorschau der CAD-Operation |
| Diktat | Lokale Transkription bei installiertem Sprachmodell | Korrigierbarer Text vor dem Auftrag |
| KI-Auftrag prüfen | Nach Freigabe gehen Raumprogramm, gewählte Geometrie und gegebenenfalls das gezeigte Bild an das geprüfte Kontomodell | CAD prüft den strukturierten Vorschlag vor der Übernahme |
| Testauftrag an ChatGPT senden | Die Anwendung nutzt den freigegebenen ChatGPT-Plan für einen synthetischen Auftrag | Bestätigtes Stream-Ende, CAD-Gegenprobe und verfügbare Antwortmetadaten |

Die Schaltfläche „Mit ChatGPT anmelden“ öffnet den Systembrowser. Ist die Plannutzung nicht freigegeben, im Konto erneut autorisieren. Bei einem Modellwechsel ist ein neuer Test nötig. Die Testanzeige gilt nur für die gewählte Sitzung. Das Antwortmodell und die Tokenzahlen stammen aus der bestätigten Antwort, soweit der Dienst sie liefert. Sie belegen weder ein Restkontingent noch die Verrechnung mit Inklusivnutzung oder Credits. Dafür [Nutzung in ChatGPT](https://chatgpt.com/settings/usage) prüfen.

Ein gemeldetes Limit kann die App betreffen. Ist die Kontingentprüfung vorübergehend nicht verfügbar, bleibt die Anmeldung erhalten. In beiden Fällen endet der Auftrag ohne Übernahme. Keine automatische Wiederholung eines kostenpflichtigen Auftrags. [Fehlerbehandlung bei OpenAI](https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery)

Für den separaten öffentlichen Verbindungstest ohne Anmeldung im Ordner Plan-Rust `cargo test --locked --offline -p kionov-plan -- oeffentliche_anmeldung_erreichbar --ignored` starten. Cargo verwendet lokale Abhängigkeiten. Nur der explizit gewählte Test fragt die öffentlichen Signaturschlüssel ab und prüft, dass der Modellzugang ohne Anmeldung abgelehnt wird. Es findet kein Modellaufruf statt.

[Offizieller Anmeldeablauf](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) · [Modelle und Inferenz](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference) · [Einschränkungen der Vorschau](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) · [Nutzung des ChatGPT-Plans](https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites)

## Kontowahl im Direktmodus

Unter „Agenten“ den Einstieg „KI-Agent direkt“ oder „Nur Gespräch“ wählen. Bei mehreren Registrierungen ohne gemerkte Auswahl öffnet sich die Kontoverwaltung. Die Nummer vor dem Anzeigenamen dient nur zur Orientierung. „Konto 1 für den KI-Agenten merken“ bindet die gewählte Registrierung an die aktuelle Anmeldung. Die Schaltfläche „Auswahl aufheben“ entfernt die Zuordnung. Öffnen und Schließen allein speichern keine Wahl. Bei nur einer gültigen Registrierung ohne frühere Zuordnung entfällt die Auswahl.

Der geschützte lokale Speicher enthält zusätzlich den Schlüssel der gewählten Registrierung mit Anmeldegeneration. Beim Öffnen und vor der Zugriffsfreigabe eines neuen KI-Auftrags wird die Zuordnung geprüft. Der Direktmodus darf nach einer Abmeldung, nach einer neuen Anmeldegeneration oder bei fehlender Plannutzung nicht automatisch auf eine andere Registrierung wechseln. Eine laufende Anfrage wird durch einen Profilwechsel in einer anderen Instanz nicht rückwirkend zurückgeholt. Die normale Modellprüfung für den Planungsassistenten bleibt getrennt.

Die Tests mit Filter `astra_auswahl` verwenden ausschließlich synthetische Profile. Sie prüfen Altformat, Neustart über Serialisierung, gleiche Anzeigenamen, geänderte Listenreihenfolge, Aufhebung, Widerruf, erneute Anmeldung, Profilverlust, die Schaltflächen im Kontofenster und den Erhalt der Modellprüfung für dasselbe Konto. Bei einem Kontowechsel darf die bisherige Modellprüfung nicht übernommen werden.

### Windows-Prüfung am 15. Dezember 2026

Im Wohnhaus am Hang mit geteiltem Grundriss und Schnitt über „Agenten“ und „Astra direkt“ die Kontoverwaltung geöffnet und Konto 1 gemerkt. Anschließend die Anwendung in einem neuen Prozess mit `--hanghaus --geteilt` gestartet. Ohne vorherigen Aufruf der Kontoverwaltung zeigte die Gesprächsleiste „Konto 1“ und „Warte auf nächste Wand“. Das Mikrofon blieb aus. Diese Prüfung umfasst weder einen neuen Modellaufruf noch eine Aussage über das verfügbare Kontingent.
