# CAD NG · Guida rapida per la prova locale

[Torna alla cartella di prova](Start.md) · [Kurzhandbuch auf Deutsch](Handbuch-DE.md)

## 1. Iniziare su una copia

Avvia l'applicazione Windows fornita senza parametri. **Leeres Blatt** apre un foglio vuoto. **Letzte Datei** richiama l'ultimo file. **Haus am Hof** apre l'esempio integrato. Per la prova di studio copia Hof.json (`Beispiel/Hof.json`, lokal) in una cartella di lavoro locale e apri la copia con **Ctrl+O**. Questa versione contiene anche quattro tavole già impaginate.

Con **Ctrl+Maiusc+S** salva in un nuovo file di progetto. **Ctrl+S** salva il modello confermato. Le proposte ancora da valutare restano separate. Per confrontare le revisioni della ristrutturazione, conserva gli identificatori IFC del progetto originale.

## 2. Disegnare, controllare e correggere

Premi **F1** in pianta e scegli **IT**. Con **Ctrl+K** cerca un comando usando il nome tedesco, ad esempio “Wand”. Seleziona un risultato con le frecce e premi **Invio**. I tasti rapidi funzionano fuori dai campi di testo.

| Obiettivo | Procedura |
|---|---|
| Parete orizzontale | Premi **W**. Digita `=0;0`, poi **Invio**. Digita `4m<0` e premi **Invio**. Termina con **Esc**. **Home** inquadra il disegno. |
| Finestra | Premi **F**, digita `90 cm` e premi **Invio**. Porta il puntatore al centro della parete. Fai clic quando compare “Mittelpunkt”. Con **V** seleziona l'elemento. |
| Coordinate | `=2;3` indica X e Y assolute in metri. `2;3` indica lo spostamento dall'ultimo punto. La Y in pianta cresce verso il basso. |
| Ripensamento | **Ctrl+Z** annulla l'ultima modifica confermata. **Ctrl+Y** la ripristina. **Esc** scarta una proposta geometrica aperta. |
| Verifica | **S** apre la sezione, **D** il dettaglio e **J** la serie di dettagli. Nel menu **Bibliothek** trovi i locali. Fasi e tavole sono nella navigazione a sinistra. |

### Architettura

Al piano terra, indicato con **EG**, seleziona con **V** la finestra sud-ovest F-21 sulla parete W-05. Nelle proprietà a destra porta la larghezza **Breite** a 1,80 m lasciando fisso il centro. Controlla l'unità riportata nel campo e verifica le aperture vicine. Premi **P** e apri **Öffnungen** per la lista delle aperture.

### Impianti

In **Elektro** seleziona la luce **L-31** al piano terra. Verifica il gruppo e la potenza. Fai clic su **Leistung**, imposta 30 W e controlla l'anteprima. **Übernehmen** applica la modifica. **CSV-Liste** salva separatamente i dati impiantistici di tutti i piani. In **Luft** verifica le bocchette A-35 e A-36.

## 3. Comandi vocali e serie di dettagli

Apri **Datei → Sprachbefehle** e scegli **IT**. Adatta una frase d'esempio oppure premi **Detta** per una singola registrazione di massimo otto secondi. Il riconoscimento richiede il modulo locale facoltativo. È sempre possibile scrivere il comando.

- “Seleziona la finestra 21” mostra l'oggetto in pianta. Premi **Seleziona** per confermare.
- “Questa finestra larga 1,80 m” richiede una finestra selezionata. Controlla ID, piano, parete e variazione. Correggi o scarta una proposta errata. **Verifica in pianta** apre la proposta geometrica. Solo la conferma successiva cambia il modello.
- “Dettagli per le finestre 21 e 57” prepara una selezione. Apri la serie, imposta quote e modello, poi scegli l'inserimento manuale o l'agente locale. Controlla le differenze per ogni finestra.
- “Tavola in italiano A2 1:50” prepara l'anteprima senza scrivere un file.

Il vocabolario supportato è limitato. Per modificare una quota specifica la proprietà, il numero e l'unità. Correggi direttamente il testo trascritto se non è chiaro. Controlla l'oggetto anche quando il numero sembra corretto.

## 4. Profilo, tavole e modelli esterni

**Bibliothek → Bürovorlagen** offre due modelli per l'Alto Adige. Scegli **IT** per il dialogo. Imposta separatamente territorio, lingua delle tavole, unità degli obiettivi e cartiglio. Il modello geometrico rimane in metri. Un modello di studio memorizza le impostazioni riutilizzabili e gli obiettivi. Per proporre anche i valori di un modello importato occorre selezionarli espressamente. Prima di applicare verifica il confronto. Le fonti inserite restano appunti da validare. I confronti riguardano obiettivi di progetto, senza valore di attestazione normativa.

**Planausgabe → Planbuch** apre le tavole collegate. In **Sprachen und Druck** imposta **Bedienung** su IT. In **Lingue e stampa** scegli termini, data, numeri ed eventuale seconda lingua dei titoli delle viste. I testi liberi, i nomi dei locali e i titoli manuali restano come scritti. Puoi trascinare le viste. Se una vista o un'aggiunta appare in rosso, controlla il riferimento e i margini. **Tavole PDF** esporta la bozza. **Applica tavole** salva l'impaginazione nel progetto.

**Nuova emissione …** mostra fogli interessati, cambiamenti e indici. **Conferma e scegli cartella …** crea una cartella separata dopo la verifica. Salva il progetto di lavoro con **Ctrl+S**. In **Registro uscite → Verifica pacchetto …** scegli la cartella corrispondente. Il progetto di lavoro contiene il valore di controllo atteso. Il pacchetto comprende PDF, copia del progetto, modifiche, licenza del carattere e manifesto. Senza variazioni nelle tavole non viene generato un nuovo indice.

**P → IFC-Abgleich** apre il confronto IFC. Ruota il riferimento 3D, ingrandisci e seleziona una ID. I file di prova usano metri (`Beispiel/Raum-m.ifc`, lokal) e millimetri con rotazione (`Beispiel/Raum-mm-gedreht.ifc`, lokal). Verifica unità, posizione, quote e avvisi sui corpi mancanti. L'inquadratura automatica può nascondere un errore di scala. Mantieni il progetto modificabile separato dall'IFC.

## 5. Ripristino, migrazione e diagnosi

All'avvio normale l'applicazione conserva le copie di sessione e l'ultimo percorso usato nella sottocartella `Lokal/Arbeitsstaende` accanto all'eseguibile. Prima della prova verifica che la cartella sia scrivibile e accessibile solo alle persone autorizzate. Queste copie temporanee non sostituiscono il salvataggio separato del progetto.

| Situazione | Procedura |
|---|---|
| Sessione interrotta | Riavvia l'applicazione. Se disponibile, scegli **Arbeitsstand wiederherstellen**. Controlla le modifiche e gli incarichi di dettaglio ancora aperti. Un calcolo interrotto rimane da completare. Salva con un nuovo nome via **Ctrl+Maiusc+S**. Se manca il recupero, usa l'ultima copia verificata. |
| Revisione precedente | Salva il lavoro attuale e verifica l'emissione precedente nel registro del progetto corrente. Copia soltanto `Projekt.kionov.json` in una cartella di lavoro nuova. Apri la copia e confrontala con il PDF della stessa emissione. Lascia intatto l'archivio. |
| Formato precedente | Conserva il file originale e la versione che l'ha generato. Apri una copia. Confronta piani, ID, aperture, solai, dettagli, totali e tavole. Salva con un nuovo nome e riapri. In caso di differenze conserva entrambi i file e torna all'originale nella sua versione. La compatibilità all'indietro resta da provare. |
| Conflitto o errore di salvataggio | Controlla percorso, spazio libero e permessi. Se il file è stato modificato altrove, salva con un altro nome e confronta le copie. Non intervenire sui file di blocco o di recupero. |
| Carattere mancante, margini o stampa errata | Annota messaggio e foglio. Controlla caratteri, scala, posizione e formato. Nella finestra di stampa usa **Dimensioni effettive / 100 %** senza adattamento. Misura la barra di A-01 sulla carta. |
| Riprodurre un problema | Ripeti la sequenza minima sulla stessa versione con una copia nuova. Riporta ID, piano, comando, risultato previsto e osservato e ripetibilità nel [registro](Befunde.md). In caso di perdita dati, associazione errata o scostamento non segnalato, sospendi la procedura interessata. |

## Limiti della prova

Parte dell'interfaccia resta in tedesco. Gli elaborati di **P** e del **Planbuch** hanno contenuti diversi. Prospetti, computi, percorsi, disegni di dettaglio e calcoli richiedono la verifica di un tecnico. Una potenza modificata va controllata nella lista degli impianti anche se il simbolo è identico. Il trasferimento di una parete IFC è limitato a determinati corpi semplici. I codici di controllo rilevano modifiche dei file, senza certificare autore o correttezza tecnica. Importazioni esterne, scala su carta, secondo dispositivo, nuovi utenti e convalida professionale richiedono prove separate.
