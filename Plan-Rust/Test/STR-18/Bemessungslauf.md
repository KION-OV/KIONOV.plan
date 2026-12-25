# STR-18 · Bemessungslauf über alle tragenden Bauteile

Stand 25. Dezember 2026 · Paket STR-18 · nur synthetische Daten

**Prüfstand:** Typprüfung von `tragwerk` samt Tests am 25. Dezember 2026 ohne Fehler und Warnungen. Die Tests sind geschrieben und noch nicht gelaufen, das übernimmt die Koordination. Die Oberfläche wurde nicht am Bildschirm geprüft.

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

## Grenzen

- **PLAN führt den Änderungsauftrag noch nicht aus.** Es fehlt der Schritt, der die Maße im Modell ändert und danach den Abgleich aus STR-13 anstößt. Bis dahin muss man sie in PLAN von Hand ändern.
- Flächenbewehrung (Nachweis 34) und weitere Nachweise ohne Platz in `fachbuch.rs` lassen sich nicht in den Fachstand übernehmen. Ihre Maße sind annehmbar, die übrigen Angaben nennt die Vorschau zum Eintragen von Hand.
- Schichtaufbauten und Grundrissmaße, etwa die Länge eines Fundaments, ändert der Lauf nicht.
- Der Lauf endet, sobald sich kein Maß mehr ändert. Liefert ein Fach je Durchlauf nur einen Nachweis, können weitere Details erst beim nächsten Bemessungslauf erscheinen.
- Die Zwischenläufe rechnen ohne feineres Kontrollnetz. Es läuft erst beim nächsten bestätigten Gesamtlauf wieder mit.
- Die Rechenzeit großer Gebäude ist nicht gemessen. Jeder Durchlauf enthält eine vollständige Gebäuderechnung.
- Der Lauf prüft nicht, ob eine Suche fachlich richtig ist. Es gibt keine fachliche Freigabe, die unabhängige Gegenprobe ist offen.

## Tests

| Datei | Inhalt |
| --- | --- |
| `bemessung/verlauf.rs` | Schreibweise von Maßen, Ruhe, Wechsel, Eingriff von Hand |
| `bemessung/probe.rs` | Zuständigkeit, Sperren, Annahme einzeln und gesammelt, veralteter Lauf, Wechsel, Obergrenze, Abbruch, wechselnder Nachweis, mehrere Anschlüsse eines Bauteils, Änderungsauftrag, Speichern und Lesen, Zusagen, Profilwechsel mit wirklichem Gebäudelauf |
| `bemessung/lauf.rs` | Verwerfen beendet den Hintergrundlauf |
| `nachweisplan/bemessung.rs` | Bedientest vom Start über Filter, Sprung und Vorschau bis zur Annahme |
| `app.rs` | Gesammelte Annahme und Rücknahme als ein Schritt |

Filter für den Lauf in der Koordination: `bemessung::`, `nachweisplan::` und `gesammelte_annahme`. Weil `Ergebnis` geändert ist, gehören auch `arbeit::` und `bauwerkslauf::` dazu.

## Beim Zusammenführen

- **STR-07, STR-08:** Die Schnittstelle in `bemessung.rs` ist unverändert. Neu sind dort nur Modulzeilen und eine Ausnahme für ungenutzte Felder in `Auftrag`. Diese Ausnahme entfällt, sobald die Suchen da sind.
- **STR-13:** `entwurf::Stand` hat das neue Feld `bemessung`. `app/sicherung/faecher.rs::eingaben` zerlegt `Stand` vollständig und braucht dafür eine Zeile, sonst übersetzt es nicht.
- **STR-11, STR-14:** `Ergebnis.m` und `Ergebnis.l` sind jetzt `Arc`, damit der Hintergrundlauf keine Kopie braucht. Überschneidungen sind in `arbeit.rs` möglich, bei STR-11, STR-12 und STR-13 auch in `app/einbau.rs`.
- **Lesbarkeit älterer Entwürfe:** Ohne Annahme wird das neue Feld nicht geschrieben. Entwürfe mit Annahmen kann ein älterer Stand nicht öffnen, auch KIONOV.struct nicht.
- **Roadmap:** Ein Eintrag für STR-18 fehlt noch. An `Cargo.toml`, `Cargo.lock` und `LIZENZEN` ist nichts nötig.
