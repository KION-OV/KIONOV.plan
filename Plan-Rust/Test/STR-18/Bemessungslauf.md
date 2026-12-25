# STR-18 · Bemessungslauf über alle tragenden Bauteile

Stand 25. Dezember 2026 · Paket STR-18 · nur synthetische Daten

**Prüfstand:** Die letzte Typprüfung am 25. Dezember 2026 gilt für `ca4b92d`, ohne Fehler und Warnungen. Alles danach ist noch nicht typgeprüft: Umzugszweig, Decken, Lasten und Fundamente. Die Tests sind geschrieben und noch nicht gelaufen. Beides übernimmt die Koordination nach dem Zusammenführen. Die Oberfläche wurde nicht am Bildschirm geprüft.

**Auf diesem Zweig schlägt der Lauf noch nichts vor.** Die Suchen für Beton, Holz, Stahl, Mauerwerk und Gründung kommen aus STR-07 und STR-08. Bis dahin steht jedes tragende Bauteil als „Offen · Kein Fach ist zuständig“ in der Übersicht. Die Tests verwenden erfundene Suchen.

## Ablauf

1. Im Nachweisplan „Alle tragenden Bauteile bemessen“ wählen. Dafür braucht es ein bestätigtes und gerechnetes Gesamtmodell.
2. Der Lauf fragt im Hintergrund für jedes tragende Bauteil alle Fächer. Durchlauf und Bauteil werden angezeigt, Abbrechen ist jederzeit möglich.
3. Annehmbare Vorschläge setzt er in einer Kopie ein, rechnet das Gebäude neu und sucht erneut. Das wiederholt er, bis sich kein Maß mehr ändert, höchstens 8 Mal. Modell und Fachstand bleiben dabei unverändert.
   Nennt ein Fach in einem späteren Durchlauf einen anderen Nachweis, etwa nach dem Stab den Anschluss, bleiben beide Ergebnisse im Bericht. Das frühere trägt den Hinweis „aus Durchlauf 1“ und ist nach der Neuberechnung erneut zu prüfen.
4. Die Übersicht ist die vorhandene Bauteilliste. Je Bauteil kommen Nachweis, Maß vorher und nachher, Ausnutzung, maßgebender Fall, Status und offene Angaben dazu. Die Filter heißen Alle, Offen, Überschritten und Vorschlag.
5. Vorschläge einzeln oder gesammelt prüfen. Die Vorschau zeigt Maße, Änderungsauftrag, Facheingaben und Hinweise. Erst „Vorschläge annehmen“ ändert etwas.
6. Danach ist der Gesamtlauf veraltet: Modell bestätigen, rechnen und den Bemessungslauf wiederholen. „Rückgängig“ nimmt eine Annahme in einem Schritt zurück, auch eine gesammelte.

## Wie der Lauf endet

| Ausgang | Bedeutung | Annahme |
| --- | --- | --- |
| Ruhe | Kein Maß ändert sich mehr | möglich |
| Wechsel | Ein Bauteil springt zu einem früheren Maß zurück. Bauteil und Werte werden genannt. | gesperrt |
| Obergrenze | Nach 8 Durchläufen ändert sich noch etwas. Die Bauteile werden genannt. | gesperrt |
| Rechenfehler | Das Gebäude ließ sich mit den neuen Maßen nicht rechnen, etwa weil der Erdbebenansatz an die alten Maße gebunden ist | möglich, mit den Vorschlägen aus dem bestätigten Lauf |

Die 8 ist eine Rechengrenze und kein Normwert. Der Verlauf der Maße bleibt mit der Annahme im Entwurf. So fällt ein Wechsel auch auf, wenn er sich erst über zwei Annahmen zeigt. Er beginnt neu, sobald jemand ein Maß von Hand ändert oder sich Lasten, Lager oder andere Randbedingungen ändern.

## Was nicht annehmbar ist

- Bauteile ohne zuständiges Fach, mit fehlenden Angaben, mit überschrittener Ausnutzung oder mit Sperre. Sie bleiben sichtbar.
- Zwei Fächer schlagen für dasselbe Maß Verschiedenes vor.
- Das Modell oder der Fachstand hat sich seit dem Lauf geändert.
- Regelwerk oder Quelle weichen von den vorhandenen Eingaben desselben Fachs ab.
- Schnittgrößen von Hand.
- Die Dicke gehört zu einem Schichtaufbau, oder das Profil ist in Einzelteile zerlegt.

Ein nicht annehmbares Bauteil sperrt eine Sammelannahme ganz. Es gibt keine halbe Annahme.

## Wohin die Annahme geht

**Fachstand.** Die Eingabe ersetzt nur die Einträge des Bauteils. Bestätigungen werden geleert. Zusagen wie „ausgesteift“ gelten nur weiter, wenn eine Person sie für dieses Bauteil schon gegeben hatte. Welche Felder als Zusage zählen, steht in `fachbuch.rs`. Neue Fächer müssen dort ergänzt werden. Je Bauteil wird festgehalten, wer angenommen hat, aus welchem Lauf und mit welchem Vorschlag.

**Eigenes Tragwerk.** Gibt es das Bauteil nur im Tragwerk, gilt das neue Maß dort sofort.

**PLAN-Modell.** Stammt das Bauteil aus PLAN, entsteht ein Änderungsauftrag. Das Maß im Tragwerk bleibt, bis PLAN eine neue Revision liefert. Der Auftrag zeigt offene Maße an und lässt sich zurückziehen. Abrufbar ist er über `Arbeitsplatz::aenderungsauftrag()`, im Bericht steht er als `modelChanges`. Er trägt immer `freigabe: false`.

**Fundamente.** Ein neues oder geändertes Fundament aus Nachweis 9 geht in die Gründung und zusätzlich mit Art, Maßen, Sohlenmitte und Drehung in denselben Änderungsauftrag, im Feld `fundamente`. Es bleibt dort, bis jemand den Auftrag zurückzieht. Ob PLAN das Fundament angelegt hat, erkennt der Auftrag nicht. Den Höhenbezug (Geschoss, Rohplatte oder Bodenplatte) kennt die Suche nicht. Er steht im Auftrag als offen und ist in PLAN zu wählen. Hat ein Vorschlag offene Punkte, entsteht kein Auftrag.

## Decken und Wände mit Flächenbewehrung

Eine Fläche in der Bewehrung enthält die Schnittgrößen des Laufs, aus dem sie übernommen wurde. Ändert der Bemessungslauf ein Maß, rechnet er das Gebäude vollständig und erneuert die Flächen in seiner Kopie. Er verwendet denselben Auszug und denselben Import wie „Gesamtberechnung zuordnen“. Eingaben bleiben, Bestätigungen verfallen. Dasselbe geschieht zu Beginn, wenn die Flächen nach einer Annahme noch zum vorigen Lauf gehören. `Auftrag` ist dafür nicht erweitert.

Der wirkliche Entwurf bleibt unverändert. Ein Hinweis nennt die erneuerten Flächen, ihre Zuordnung in der Bewehrung bleibt Handarbeit. Gelingt der Import nicht, bleibt die Fläche offen und der Hinweis nennt den Grund.

## Grenzen

- **PLAN führt den Änderungsauftrag noch nicht aus.** Es fehlt der Schritt, der die Maße im Modell ändert und danach den Abgleich aus STR-13 anstößt. Bis dahin muss man sie in PLAN von Hand ändern.
- Flächenbewehrung (Nachweis 34) und weitere Nachweise ohne Platz in `fachbuch.rs` lassen sich nicht in den Fachstand übernehmen. Ihre Maße sind annehmbar, die übrigen Angaben nennt die Vorschau zum Eintragen von Hand.
- **Decken werden damit nicht von selbst annehmbar.** Eine Decke braucht die bestätigte Angabe „Durchstanzen nicht erforderlich“ mit Begründung und Beleg und alle übrigen Angaben. Mit geführtem Durchstanznachweis, Brandpflicht oder Brandangabe bleibt sie offen. Angenommen wird nur die Dicke, die Bewehrung ist von Hand einzutragen. Der Hinweis auf den ungeprüften Lauf zählt nur bei Flächen, die der Bemessungslauf selbst erneuert hat, als Grenze. Für den endgültigen Lauf und die Freigabe bleibt er offen.
- **Lastansatz:** Nach einer Annahme mit neuen Maßen muss ihn ein Mensch erneuern und bestätigen. Ändern sich dabei die Lasten, beginnt auch der gespeicherte Verlauf neu. Ein Hin und Her über mehrere Annahmen erkennt der Lauf dann nicht.
- **Querdruck bei Holz:** Der belegte Verzicht auf den örtlichen Querdruck ist nur ein Hinweis und sperrt nicht. Ein gerechneter Querdruck über 100 % zählt weiter als Überschreitung, und ohne Beleg rechnet das Holzmodul nicht.
- **Überschneidungen neuer Fundamente** prüft dieser Zweig nicht. `lage::lagepruefung` und `lage::bilanz` aus STR-08 fehlen hier noch.
- Schichtaufbauten und Grundrissmaße, etwa die Länge eines Fundaments, ändert der Lauf nicht.
- Der Lauf endet, sobald sich kein Maß mehr ändert. Liefert ein Fach je Durchlauf nur einen Nachweis, können weitere Details erst beim nächsten Bemessungslauf erscheinen.
- Die Zwischenläufe rechnen ohne feineres Kontrollnetz. Es läuft erst beim nächsten bestätigten Gesamtlauf wieder mit. Ausnahme: Müssen Flächen erneuert werden, rechnet der Zwischenlauf vollständig und dauert entsprechend länger.
- Die Rechenzeit großer Gebäude ist nicht gemessen. Jeder Durchlauf enthält eine vollständige Gebäuderechnung.
- Der Lauf prüft nicht, ob eine Suche fachlich richtig ist. Es gibt keine fachliche Freigabe, die unabhängige Gegenprobe ist offen.

## Tests

| Datei | Inhalt |
| --- | --- |
| `bemessung/verlauf.rs` | Schreibweise von Maßen, Ruhe, Wechsel, Eingriff von Hand |
| `bemessung/probe.rs` | Zuständigkeit, Sperren, Annahme einzeln und gesammelt, veralteter Lauf, Wechsel, Obergrenze, Abbruch, wechselnder Nachweis, mehrere Anschlüsse eines Bauteils, Änderungsauftrag für Maße und Fundamente, Speichern und Lesen, Zusagen, Profilwechsel mit wirklichem Gebäudelauf |
| `wand_test.rs` | Bewehrungsfläche folgt nach einer Maßänderung dem neuen Gebäudelauf |
| `bemessung/lauf.rs` | Verwerfen beendet den Hintergrundlauf |
| `nachweisplan/bemessung.rs` | Bedientest vom Start über Filter, Sprung und Vorschau bis zur Annahme |
| `app.rs` | Gesammelte Annahme und Rücknahme als ein Schritt |

Filter für den Lauf in der Koordination: `bemessung::`, `nachweisplan::`, `gesammelte_annahme` und `bewehrungsflaeche_folgt`. Weil `Ergebnis` geändert ist, gehören auch `arbeit::` und `bauwerkslauf::` dazu.

## Beim Zusammenführen

- **STR-07, STR-08:** Die Schnittstelle in `bemessung.rs` ist unverändert. Neu sind dort nur Modulzeilen und eine Ausnahme für ungenutzte Felder in `Auftrag`. Diese Ausnahme entfällt, sobald die Suchen da sind.
- **Umzugszweig:** `feature/str-11-umzug-struct` (58a0235) ist übernommen, ohne Textkonflikte. `app/sicherung/faecher.rs::eingaben` hat die nötige Zeile für das neue Feld `Stand.bemessung`. `Ergebnis.m` und `Ergebnis.l` sind jetzt `Arc`.
- **STR-04:** 9f3a173 ist übernommen. Nach jeder Maßänderung ruft der Lauf `lastansatz::nachfuehren` auf. Neuere Stände dieses Zweigs, etwa die Überlagerung linearer Kombinationen (ab0e7d3), sind nicht enthalten. Einen eigenen Test für den Lauf mit Lastansatz gibt es noch nicht, nur den Test der Funktion bei STR-04.
- **STR-08:** In `bemessung/lauf.rs::suchen` nach der Schleife über alle Bauteile `lage::lagepruefung` und `lage::bilanz` aufrufen und betroffene Vorschläge sperren. Beide liegen nur auf dem Zweig von STR-08.
- **STR-15:** 0d89177 ist übernommen, der Lauf verwendet dessen `flaechen_erneuern`. Der Hinweis „ungeprüft gekennzeichnet“ gehört nicht in die Liste `FEST`, die Einordnung übernimmt `zwischenlauf` in `bemessung/lauf.rs`.
- **Lesbarkeit älterer Entwürfe:** Ohne Annahme wird das neue Feld nicht geschrieben. Entwürfe mit Annahmen kann ein älterer Stand nicht öffnen, auch KIONOV.struct nicht.
- **Roadmap:** STR-18 ist seit 189070f eingetragen. An `Cargo.toml`, `Cargo.lock` und `LIZENZEN` ist nichts nötig.
