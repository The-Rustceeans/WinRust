<p align="center"><img src="assets/logo.svg" alt="WinRust" width="120"></p>

<h1 align="center">WinRust</h1>

<p align="center"><b>Il tuo Windows, senza zavorra.</b><br>La barra delle applicazioni, Esplora file, la ricerca dei file e Gestione attività riscritti in Rust per essere veloci e leggeri.</p>

<p align="center">
  <a href="https://github.com/HuhDept/WinRust/releases/latest"><img src="https://img.shields.io/github/v/release/HuhDept/WinRust?style=for-the-badge&logo=github&label=release&color=B7410E" alt="Ultima release"></a>
  <a href="https://github.com/HuhDept/WinRust/releases"><img src="https://img.shields.io/github/downloads/HuhDept/WinRust/total?style=for-the-badge&label=downloads&color=0078D4" alt="Download"></a>
  <a href="https://trendshift.io/repositories/364300?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-364300"><picture><source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/364300/daily?language=Rust&amp;theme=dark"><img src="https://trendshift.io/api/badge/trendshift/repositories/364300/daily?language=Rust" alt="WinRust | Trendshift" width="127" height="28"></picture></a>
  <a href="https://github.com/HuhDept/WinRust/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/HuhDept/WinRust/build.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=build" alt="Build"></a>
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-join-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord"></a>
</p>
<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?style=flat-square" alt="Windows 10 | 11 x64">
  <img src="https://img.shields.io/badge/made%20with-Rust-B7410E?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/no-.NET%20%C2%B7%20Electron-6E5494?style=flat-square" alt="Niente .NET, niente Electron">
  <img src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-555?style=flat-square" alt="Licenza">
  <a href="https://github.com/HuhDept/WinRust/stargazers"><img src="https://img.shields.io/github/stars/HuhDept/WinRust?style=flat-square&logo=github&color=E3B341" alt="Stelle"></a>
</p>

<p align="center">
  <a href="https://github.com/HuhDept/WinRust/releases/latest"><b>Scarica WinRust.exe</b></a> ·
  <a href="#installazione">Installazione</a> ·
  <a href="#cosa-viene-installato">Cosa contiene</a> ·
  <a href="#benchmark">Benchmark</a> ·
  <a href="#community">Community</a> ·
  <a href="https://discord.gg/5H4r7kBsxP">Discord</a> ·
  <a href="CODE_SIGNING.md">Policy di firma del codice</a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.tr.md">Türkçe</a> · <b>Italiano</b></p>

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Desktop WinRust con lo stile Normale: Rust Explorer e Impostazioni sopra uno sfondo blu e arancione, con la barra lungo il bordo inferiore che mostra le icone delle app, CPU e memoria" width="100%"></p>

> [!WARNING]
> **Leggi prima questo.** WinRust disattiva Windows Search, nasconde la barra delle applicazioni e può disattivare Explorer come shell. L'exe non è firmato digitalmente, quindi SmartScreen mostrerà un avviso. L'installer prova prima a creare un punto di ripristino (Windows lo crea solo con Protezione sistema attiva, al massimo una volta ogni 24 ore), quindi provalo prima su una macchina di riserva o in una VM.
>
> Scarica il programma solo da [GitHub Releases](https://github.com/HuhDept/WinRust/releases). Il sito `winrust.com` non appartiene al progetto.

> [!IMPORTANT]
> **Avviso sull'addestramento di IA.** Non consentiamo ad Anthropic di addestrare modelli su WinRust né su qualsiasi cosa produciamo. Questo vale per codice, documentazione, issue, pull request e commenti. Leggi la dichiarazione completa in [ANTHROPIC-AI-TRAINING-REFUSAL.md](ANTHROPIC-AI-TRAINING-REFUSAL.md).

<details>
<summary><b>Indice</b></summary>

- [Perché WinRust](#perché-winrust)
- [Guardalo](#guardalo)
- [Installazione](#installazione)
- [Avvisi dell'antivirus](#avvisi-dellantivirus)
- [Rimozione](#rimozione)
- [Cosa viene installato](#cosa-viene-installato)
- [Stili](#stili)
- [Benchmark](#benchmark)
- [Community](#community)
- [Cronologia delle stelle](#cronologia-delle-stelle)
- [Contributori](#contributori)
- [Per gli sviluppatori](#per-gli-sviluppatori)
- [WinRust Store](#winrust-store)
- [Licenza](#licenza)

</details>

## Perché WinRust

<p align="center">ricerca <b>185×</b> più veloce · <b>46 MB</b> di memoria per la shell · <b>13</b> stili · <b>15</b> lingue</p>

<table>
<tr>
<td width="33%" valign="top"><b>Veloce</b><br>Una finestra di cartella si apre in 60 ms invece di 420 ms; una ricerca sull'intero disco C: richiede 45 ms (<a href="#benchmark">misurazioni</a>).</td>
<td width="33%" valign="top"><b>Leggero</b><br>L'intera shell occupa 46 MB di memoria; explorer.exe ne occupava 366 MB.</td>
<td width="33%" valign="top"><b>Nativo</b><br>Piccoli programmi Win32: niente .NET, niente Electron.</td>
</tr>
<tr>
<td width="33%" valign="top"><b>Reversibile</b><br>Ogni valore viene salvato prima di essere modificato e ripristinato alla disinstallazione. Un solo pulsante rimuove tutto.</td>
<td width="33%" valign="top"><b>Tuo</b><br>Tredici stili più gli aspetti salvati, compreso il dock Liquid Glass Oxid (BETA), qualsiasi colore, la barra su qualsiasi bordo, 15 lingue.</td>
<td width="33%" valign="top"><b>Insieme</b><br>Aiuto, idee e configurazioni in inglese e russo su <a href="https://discord.gg/5H4r7kBsxP">Discord</a>.</td>
</tr>
</table>

## Guardalo

<table>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/explorer.webp" alt="Rust Explorer con il tema Normale: schede, Accesso rapido, unità e la cartella WinRustDemo"><br><sub><b>Rust Explorer</b> · Schede, Accesso rapido e una cartella di progetto ordinata</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/task-manager.webp" alt="Pagina Prestazioni di Gestione attività di WinRust con grafico della CPU, memoria, dischi, Ethernet e GPU nel tema Normale"><br><sub><b>Gestione attività</b> · Pagina Prestazioni con CPU, memoria, dischi, Ethernet e GPU</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/settings.webp" alt="Panoramica Schermo e sistema delle Impostazioni di WinRust con navigazione laterale e schede per Schermo, Audio, Alimentazione e archiviazione, Rete, Windows Update e Sicurezza"><br><sub><b>Impostazioni</b> · Navigazione laterale e panoramica Schermo e sistema</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/personalization.webp" alt="La pagina Personalizzazione delle Impostazioni di WinRust con le anteprime di tutti i 13 stili"><br><sub><b>Personalizzazione</b> · Tutti i 13 stili, i tuoi colori, la lingua</sub></td>
</tr>
</table>

## Installazione

1. Scarica `WinRust.exe` dall'[ultima release](https://github.com/HuhDept/WinRust/releases/latest) (Windows 10/11, x64).
2. Eseguilo come amministratore.
3. La finestra è un piccolo desktop: ogni finestra al suo interno, e la barra delle applicazioni, è un componente. Fai clic su quelli che vuoi e premi **Installa**. Su un sistema senza WinRust, l'analisi del disco, il visualizzatore di foto e Settings sono già selezionati: non sostituiscono né rimuovono nulla di Windows. Fai clic su un componente installato per rimuoverlo. Prima che qualcosa in Windows venga sostituito o rimosso, l'installer dice cosa cambierà e chiede conferma. I componenti vengono installati nell'ordine corretto; uno che fallisce o viene saltato non ferma gli altri, e alla fine ogni finestra mostra il proprio esito.

**Prima prova:** se non è installato nulla, la finestra offre **Prova per 15 minuti senza installare**: la barra, Start e le impostazioni rapide vengono eseguiti da una cartella temporanea, poi si chiudono e torna la barra delle applicazioni di Windows. Non viene installato nulla.

<details>
<summary><b>Aggiornamenti, lingua e altre note sull'installazione</b></summary>

Windows Search è facoltativo: su un Windows ridotto all'osso (per esempio un'immagine LTSC alleggerita, senza il servizio Windows Search) quel passaggio viene saltato con un avviso invece di far fallire l'installazione.

Se il controllo dell'account utente (UAC) chiede la password di **un altro amministratore**, le impostazioni per utente (voci di avvio, attività pianificate, profilo PowerShell, autorizzazioni di ricerca) vanno comunque all'utente che ha effettuato l'accesso, non all'amministratore di cui hai digitato le credenziali. Se l'installer non riesce a capire chi sia, si ferma prima di modificare qualsiasi cosa.

**Aggiornamenti automatici:** dopo la prima installazione, un'attività pianificata `WinRust-update` (eseguita come SYSTEM, senza richiesta UAC) controlla l'ultima release all'avvio e ogni ora quando c'è connessione (e avvia in background la pulizia della quarantena a 30 giorni di `rs-du`). Scarica il nuovo `WinRust.exe` (e qualsiasi programma che una release distribuisce separatamente), verifica ogni file rispetto a un manifest firmato con la chiave del progetto (una release manomessa o non firmata viene rifiutata); il nuovo `WinRust.exe` sostituisce poi i programmi installati che differiscono da quelli che contiene. Vengono sostituiti solo i file già installati. Un programma in esecuzione passa alla nuova versione al successivo avvio (accesso o riavvio). Log: `%ProgramData%\plugin-launcher\install.log` (righe `autoupdate:`). Per disattivarli, disabilita l'attività `WinRust-update` in Utilità di pianificazione; **Rimuovi WinRust** la elimina.

**Ultime build integrate:** ogni push su `main` carica gli artifact **`WinRust`** (x64) e **`WinRust-arm64`** sotto **Actions → `build`**, se vuoi le correzioni prima della prossima release.

**Aggiornamento manuale:** scarica il nuovo `WinRust.exe` dalla pagina delle release, eseguilo come amministratore e premi **Aggiorna…** nella prima pagina (compare quando almeno un componente installato differisce dall'installer): i componenti che differiscono sono spuntati, togli la spunta a ciò che deve restare com'è e premi **Aggiorna**. Le tue impostazioni e i valori originali di Windows salvati restano.

Il programma di installazione usa la lingua di Windows, se disponibile. Per passare all'italiano, scegli **Italiano** nel menu della lingua nell'angolo della finestra. Puoi cambiarla anche da **Impostazioni della barra → Lingua** o da **Personalizzazione → Lingua dell'interfaccia** in rust-settings.

Le lingue disponibili sono English, Русский, 日本語, Português (Brasil), 简体中文, Čeština, Español, Deutsch, Français, Türkçe, 繁體中文（台灣）, 한국어, Українська, العربية e Italiano. I testi senza traduzione appaiono in inglese. La scelta viene salvata in `%ProgramData%\WinRust\lang.txt` (`en`, `ru`, `ja`, `pt`, `zh`, `cs`, `es`, `de`, `fr`, `tr`, `zh-TW`, `ko`, `uk`, `ar`, `it`). I programmi WinRust in esecuzione cambiano lingua entro un secondo, senza riavvio. Per aggiornare alcuni testi, come le voci dei menu e le intestazioni delle colonne, basta riaprire il menu o la finestra.

</details>

## Avvisi dell'antivirus

Alcuni antivirus (Kaspersky, ESET, qualche motore su VirusTotal) segnalano `WinRust.exe` o eliminano uno dei programmi che estrae. Sono ipotesi euristiche, non la firma di un malware noto. WinRust appare loro sospetto perché:

- l'exe non è ancora firmato digitalmente;
- contiene i suoi programmi in un unico file e li estrae durante l'installazione;
- fa ciò che un sostituto della shell deve fare: avvia i suoi programmi all'accesso tramite attività pianificate, resta in ascolto delle scorciatoie con il tasto Win, arresta Explorer e Windows Search.

Per verificare ciò che hai scaricato:

- `Get-FileHash WinRust.exe` deve corrispondere all'hash nel `manifest.txt` della stessa release (firmato con la chiave del progetto; l'aggiornamento automatico controlla lo stesso file);
- tutto il codice sorgente è in questo repository, e la CI compila e testa ogni push.

Se l'installer dice che un file è stato rimosso, lo ha preso il tuo antivirus: ripristinalo dalla quarantena e, per favore, segnalalo al produttore come falso positivo (la maggior parte ha un modulo web apposito).

## Rimozione

- **Rimuovi WinRust** nella prima pagina dell'installer annulla tutto: tornano Windows Search, la barra delle applicazioni, Explorer e i servizi.
- Senza l'installer (per esempio se l'antivirus lo ha eliminato): **Impostazioni → App → App installate → WinRust → Disinstalla** fa lo stesso di Rimuovi WinRust.
- Un plugin alla volta: `plugin-launcher uninstall <plugin>` (vedi [Riga di comando](#riga-di-comando)).
- **Se lo schermo resta senza barra delle applicazioni o senza desktop:** premi Ctrl+Alt+Canc → Gestione attività → Esegui nuova attività → `explorer.exe`, poi esegui l'installer e premi Rimuovi WinRust.

Alla disinstallazione, `rust-explorer` ripristina i valori di avvio dei servizi e la soglia di raggruppamento di svchost salvati prima dell'installazione. Anche i servizi le cui impostazioni di avvio sono state modificate tornano allo stato, in esecuzione o arrestato, registrato prima della modifica. Le installazioni più vecchie possono ripristinare solo i valori che avevano salvato.

## Cosa viene installato

<details>
<summary><b>rust-search</b> · Ricerca di file su tutte le unità NTFS, Alt+Space</summary>
<br>

Con topbar, Win+R apre la sua modalità Esegui: cronologia, completamento delle cartelle (Tab), Ctrl+Shift+Enter esegue come amministratore. Anche Win+S e Win+Q aprono la ricerca. Righe istantanee sopra i file: una calcolatrice (`2+2*2`, Enter copia), strumenti e impostazioni di Windows per nome, `kill <nome>` termina un programma, i comandi delle tue mod. Lo **store delle mod** è fissato in cima a Start (oppure digita `mods`): mod della community nel linguaggio per mod di WinRust (tasti di scelta rapida, comandi di ricerca, timer, reazioni a finestre / batteria / appunti, widget sulla barra, espansioni di testo; in sandbox, con le autorizzazioni mostrate prima dell'installazione), contrassegnate **✓ Verificata da un moderatore** quando sono state revisionate e firmate ([crea la tua](mods/README.md)). Per escludere delle cartelle dai risultati, elencale in `%APPDATA%\WinRust\search-exclude.txt`, una per riga: `D:\Builds` (quella cartella e tutto ciò che contiene), `W:` (l'intera unità) oppure `node_modules` (file o cartelle con quel nome ovunque); la ricerca successiva usa il file. Per smettere di indicizzare un'unità, disabilita la sua attività `rs-search-<lettera>` in Utilità di pianificazione (admin): reinstallazione e aggiornamento la lasciano disabilitata. Cerca dentro i file con `text:frase *.rs C:\cartella` (estensioni e cartella sono facoltative; predefinito: il tuo profilo utente): legge testo semplice, PDF e documenti Office, prima i file modificati di recente. Non c'è indicizzazione in background: la prima ricerca legge i file e può richiedere minuti (l'antivirus analizza ciascuno mentre viene aperto), le successive richiedono secondi. Ciò che ha appreso è conservato in `%LOCALAPPDATA%\rs-search\content.bin` (qualche centinaio di MB per centinaia di migliaia di file).

**Cosa modifica in Windows:** Disabilita il servizio Windows Search, blocca SearchHost.exe, nasconde la casella di ricerca della barra delle applicazioni

</details>

<details>
<summary><b>rtaskmgr-win32</b> · Gestione attività (Ctrl+Shift+Esc)</summary>
<br>

**Cosa modifica in Windows:** `taskmgr.exe` viene reindirizzato a questo programma (il file di sistema non viene toccato). Installa anche il pulitore di dischi **rs-du** (la sua quarantena a 30 giorni viene svuotata in background dall'attività di aggiornamento oraria, e `--restore` / `--purge` senza lettera di unità coprono tutte le unità). Settings permette anche di disattivare la conferma prima di terminare più processi o un albero di processi. La pagina **Velocità** ha interruttori facoltativi e reversibili: profili Gioco / Lavoro (arrestano i servizi in background, chiudono launcher o app di sincronizzazione, li riavviano; mentre Gioco è attivo, i programmi in background che tengono occupato un core della CPU passano in modalità efficienza), svuotamento della cache standby della memoria (subito, oppure automaticamente mentre topbar è in esecuzione), tenere tranquilli i programmi ridotti a icona (modalità efficienza e priorità di memoria più bassa mentre topbar è in esecuzione, piena velocità appena una finestra viene ripristinata), blocco dei processi del menu Start di Windows, dei widget e di Collegamento al telefono, un solo `winget upgrade` settimanale al posto degli updater di terze parti, esclusioni di Defender per le cache di build e le librerie di giochi, NTFS più veloce (niente data di ultimo accesso, niente nomi 8.3), un file hosts che blocca la pubblicità, meno lavoro in background (app dello Store tenute fuori dal background, nessuna condivisione peer-to-peer degli aggiornamenti, nessun ritardo all'avvio, analisi pianificate di Defender a bassa priorità) e la disattivazione della sicurezza basata su virtualizzazione / integrità della memoria (giochi più veloci, protezione del kernel più debole; chiede prima). **Avvio** elenca anche le attività di accesso/avvio e i servizi di terze parti ad avvio automatico, con quanto ciascuno ha rallentato gli ultimi avvii (il log di avvio di Windows stesso). **Cosa rallenta** mostra il tempo dei driver (DPC/interrupt), le finestre bloccate, i dischi lenti e i tempi di avvio. La disinstallazione riporta tutto com'era

</details>

<details>
<summary><b>topbar</b> · Una barra in stile Windows 11: finestre, orologio, volume, menu</summary>
<br>

Notifiche pop-up senza Explorer; Ricerca, Visualizzazione attività e l'ingranaggio si possono nascondere; un campo di ricerca largo, dimensione del testo e un pulsante per la tastiera touch. Nuove opzioni: la riga delle app centrata; ogni barra che mostra solo le finestre del proprio monitor; anteprime al clic quando ci sono più finestre; Stamp che cattura una regione; niente passaggio del mouse in Alt+Tab né banner dello store. Un clic su una notifica ne mostra il testo completo, e l'elenco delle reti ha un pulsante VPN. Dalla v0.8.7: anteprima di ancoraggio durante il trascinamento, Win+frecce senza Explorer, desktop virtuali dal pulsante Visualizzazione attività, jump list delle app, i file rilasciati sul pulsante di un'app si aprono in quell'app, riquadro VPN e mixer del volume nelle impostazioni rapide, un calendario sotto la data dell'isola, una domanda prima di bloccare, sospendere o arrestare, pulsante Cestino e widget GPU facoltativi, dimensione delle icone dell'area di notifica e spaziatura delle icone. Win+Shift+S apre una barra degli strumenti: cattura un'area, una finestra o lo schermo intero, come screenshot o come video; Win+Shift+R avvia e termina una registrazione (MP4 con l'audio del computer e, se lo attivi, il microfono, in `Videos\Screen Recordings`).

**Cosa modifica in Windows:** Nasconde la barra delle applicazioni originale. Installa anche **reshell** (tasti di scelta rapida: Win+Ctrl+1/2/3 e Win+\` cambiano desktop (Win+1..9 aprono i pulsanti delle app sulla barra), Win+D mostra il desktop, Win+I apre Settings, Win+E il gestore di file; riporta la barra delle applicazioni se la barra muore), **rs-du** e un blocco nel tuo profilo PowerShell (`zoxide`, `grep`=rg, `ll`=eza, `cat`=bat; non fa nulla se mancano). Quando è installato anche **rust-settings**, **Impostazioni della barra** apre la pagina **Topbar** dentro le Impostazioni di WinRust (layout a 8 schede, anteprime dal vivo, editor nativo del menu della barra e interruttori per la visibilità dell'orologio e dell'icona dell'audio). Senza **rust-settings**, l'ingranaggio (o **Impostazioni della barra** nel menu del tasto destro della barra) apre la finestra delle impostazioni autonoma, con le sezioni a sinistra: Tema e colori (lo stile, qualsiasi colore per la barra e le finestre di WinRust, l'opacità della barra), Aspetti salvati (salva i tuoi aspetti e passa dall'uno all'altro), Posizione e dimensione (bordo inferiore / superiore / sinistro / destro, nascondi automaticamente, dimensione di barra, icone e testo), Pulsanti sulla barra (centrati o all'estremità sinistra come in Windows 10, Start nell'angolo all'estrema sinistra, quali pulsanti mostrare), Finestre e notifiche (ancoraggio, affiancamento, una barra su ogni monitor, Alt+Tab), Lingua e Reimposta; le modifiche si applicano subito, funziona anche la tastiera (frecce, Enter, Tab, Esc). I pulsanti delle app si riordinano trascinandoli. Inoltre: Start raggruppa le app in base alla loro cartella del menu Start (le app fissate restano in cima, le altre restano in elenco); con il campo di ricerca largo attivo, scrivi direttamente al suo interno e i risultati si aprono sopra di esso; widget integrati di CPU e memoria; la barra di ogni monitor aggiuntivo può mostrare le proprie icone dell'area di notifica; un clic con il pulsante centrale mentre trascini una finestra la sposta sul monitor successivo. Topbar installa anche [View Bar Spotify](plugins/view-bar-spotify/README.md), un widget che mostra sulla barra il brano in riproduzione. Usa `viewbar` per aprirlo e `viewbar off` per chiuderlo.

</details>

<details>
<summary><b>rust-explorer</b> · Un gestore di file con schede, e il desktop</summary>
<br>

Cestino, WSL e OneDrive nel riquadro sinistro; Apri nel Terminale / VS Code; facoltativamente tutte le cartelle in un'unica finestra; copia di file da e verso i telefoni. F11 schermo intero, Ctrl+Y ripeti, eliminazione nel Cestino in background, elenchi delle condivisioni `\\server`, cartelle di rete fissabili, salvataggio e ripristino della disposizione delle icone del desktop, menu di trascinamento con il tasto destro (con conferma per il Cestino e gli eseguibili) e richieste di sblocco BitLocker per le unità bloccate.

**Cosa modifica in Windows:** Cartelle e unità si aprono in questo programma; **Explorer smette di essere la shell** (torna da solo se topbar fallisce). Nelle nuove installazioni modifica l'avvio di InventorySvc e la soglia di raggruppamento di svchost solo se può salvare i valori precedenti. Un suo motore di copia (più file alla volta sugli SSD, senza buffer per i file grandi, avanzamento nella riga di stato) e, con il tasto destro, **Comprimi in ZIP** (tutti i core) / **Estrai qui** (ZIP e 7z), con il nostro motore ZIP; un `.zip` si apre come una cartella (sfoglia, copia fuori, apri i file al suo interno). "Mostra nella cartella" da altri programmi seleziona il file (per le cartelle comuni: Download, Documenti, Desktop, Immagini, Musica, Video e quelle fissate, anche quando non c'è nessuna finestra aperta); i pulsanti avanti / indietro del mouse funzionano; fai clic destro sul desktop per nascondere o ridimensionare icone e testo, oppure per Impostazioni schermo e Personalizza; i menu del desktop e delle cartelle aprono anche cmd o PowerShell come amministratore in quella cartella; telefoni e fotocamere compaiono sotto Dispositivi portatili (sfoglia, apri file). Richiede topbar

</details>

<details>
<summary><b>rust-explorer-app</b> · Solo il gestore di file rust-explorer, accanto alla normale barra delle applicazioni di Windows ("WinRust Explorer" in Start); topbar non è necessario</summary>
<br>

**Cosa modifica in Windows:** Nulla, a parte il file e un collegamento

</details>

<details>
<summary><b>wiztree</b> · Una mappa dell'uso del disco ("WinRust Disk" in Start)</summary>
<br>

**Cosa modifica in Windows:** Nulla, a parte il file e un collegamento

</details>

<details>
<summary><b>photoview</b> · Un visualizzatore di foto veloce</summary>
<br>

**Cosa modifica in Windows:** Lo aggiunge a "Apri con" (non diventa il programma predefinito)

</details>

<details>
<summary><b>wintools</b> · Notepad, Calcolatrice, Editor del Registro di sistema, Visualizzatore eventi, Gestione dispositivi, Gestione disco, lettore multimediale e popup di notifica propri</summary>
<br>

Gestione disco formatta, ridimensiona, crea ed elimina solo volumi non di sistema; le notifiche mostrano solo le proprie

**Cosa modifica in Windows:** Seguono lo stile WinRust scelto. Sostituisce Blocco note, Calcolatrice, regedit, Visualizzatore eventi, Gestione dispositivi, Gestione disco e Windows Media Player tramite IFEO; la disinstallazione li ripristina

</details>

<details>
<summary><b>rust-settings</b> · Impostazioni in Rust</summary>
<br>

Impostazioni in Rust: schermo (risoluzione, frequenza di aggiornamento), audio (volume), combinazione per il risparmio di energia e spazio sulle unità, volume e scelta del dispositivo per singola app, luce notturna, impostazioni **Topbar** (quando `topbar` è installato), disposizione degli schermi tramite trascinamento, schede di rete, Wi-Fi su ogni scheda (password o 802.1X), VPN e proxy, hotspot mobile (nome, password), Bluetooth, app, Windows Update, pulizia del disco, tema, panoramica delle scorciatoie, informazioni. La pagina **Menu del tasto destro** disattiva ciò che i programmi aggiungono a quel menu (reversibile, ha effetto dopo il riavvio del gestore di file). Trasferimento file via Bluetooth, dati ricevuti e inviati per scheda, e programmi con dimensione e data di installazione. La pagina **Sicurezza** mostra lo stato di antivirus e firewall, esegue un'analisi rapida, completa o di una cartella, aggiorna le definizioni dei virus, elenca i rilevamenti recenti e lo stato di SmartScreen, integrità della memoria, Secure Boot e TPM; la disattivazione della protezione apre la finestra di Windows. **Sfondi animati:** la pagina Personalizzazione elenca le tue sottoscrizioni video di Wallpaper Engine e ne riproduce una dietro le icone del desktop (per schermo, con volume, velocità, riempi o adatta, pausa nei giochi e a schermo intero); le scene e gli sfondi web non vengono riprodotti. Anche i tuoi video (**Aggiungi un video…**).

**Terminale con l'aspetto WinRust:** un interruttore in Personalizzazione dà a cmd e PowerShell nel Terminale Windows i colori del tuo stile e fa aprire cmd con il logo e un riepilogo del sistema (tramite il suo valore AutoRun; disattivando l'interruttore viene rimosso).

**Cosa modifica in Windows:** Nulla, a parte il file e un collegamento. Win+I e i menu della barra aprono questa finestra al posto delle Impostazioni di Windows (solo poche pagine rare aprono ancora quelle di sistema)

</details>

<details>
<summary><b>rust-shortcuts</b> · Impostazioni delle scorciatoie (<code>WinRust Shortcuts</code> nel menu Start)</summary>
<br>

Impostazioni delle scorciatoie (`WinRust Shortcuts` nel menu Start): visualizza e personalizza le scorciatoie globali e interne alle finestre per i 6 strumenti WinRust presenti nel registro (`rust-search`, `topbar`, `rust-explorer`, `rtaskmgr-win32`, `photoview`, `wiztree`), con registrazione dei tasti, controllo dei conflitti, ricaricamento dal vivo e ripristino dei valori predefiniti. Esclusi intenzionalmente da `%APPDATA%\WinRust\shortcuts.txt`: i tasti standard di Windows / delle finestre di dialogo / della shell del sistema (`Ctrl+C`/`X`/`V`/`A`, `Esc`, `Shift+Delete`, `Alt+Tab`, `Win+1..9`, ecc.), `wintools`, `rust-settings` e i tasti di scelta rapida delle mod di `rust-search`.

**Cosa modifica in Windows:** Nulla, a parte il file, un collegamento e `%APPDATA%\WinRust\shortcuts.txt`.

</details>

<details>
<summary><b>debloat</b> · Disattivati: telemetria (comprese le sue attività pianificate), diagnostica, Copilot, Recall, pubblicità in Start, Edge in background</summary>
<br>

**Cosa modifica in Windows:** Servizi, attività pianificate e criteri del registro; i vecchi valori vengono salvati e ripristinati alla disinstallazione. **Solo da riga di comando:** `install debloat --yes`

</details>

<details>
<summary><b>purge</b> · Rimuove le app preinstallate come fa Tiny11 · <b>IRREVERSIBILE, non si può annullare</b></summary>
<br>

Rimuove le app preinstallate come fa Tiny11: Clipchamp, Notizie, Meteo, overlay Xbox, Cortana, Widget, Skype e altro, più le attività di telemetria

**Cosa modifica in Windows:** **IRREVERSIBILE, non si può annullare.** Le app vengono rimosse per tutti gli utenti e dall'immagine; lo Store, le Impostazioni, Start e i runtime restano. Esegui prima `purge.exe`: si limita a elencare. **Solo da riga di comando:** `install purge --yes` (OneDrive, Edge e le app di uso quotidiano come Outlook e Teams: `purge.exe --apply --onedrive --edge --all`)

</details>

Sul desktop di WinRust, fai clic destro su uno spazio vuoto e attiva **Usa il tema WinRust per i menu delle icone** per adeguare all'aspetto attivo il primo livello dei menu contestuali delle icone. L'opzione è disattivata per impostazione predefinita e ha effetto la volta successiva che apri un menu. I comandi della shell e i sottomenu delle estensioni mantengono il loro comportamento nativo; le estensioni che disegnano da sé le proprie voci continuano a disegnarle.

Ogni modifica tranne `purge` è reversibile: la disinstallazione rimette i valori che c'erano prima.

## Stili

L'ingranaggio all'estremità sinistra della barra apre **Impostazioni della barra**; uno stile scelto nella pagina **Tema e colori** si applica subito alla barra, al gestore di file (rust-explorer) e alla finestra di ricerca (Alt+Space):

<table>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/normal.webp" alt="Normale"><br><b>Normale</b><br><sub>Blu di Windows 11, la barra in basso</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/terminal.webp" alt="Terminale"><br><b>Terminale</b><br><sub>Verde su nero, Consolas, angoli squadrati</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/dock.webp" alt="Dock flottante"><br><b>Dock flottante</b><br><sub>Una barra a forma di pillola al centro; le finestre ingrandite occupano tutto lo schermo, il dock scivola via sopra di esse e ritorna sul bordo inferiore</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/tiling.webp" alt="Affiancamento"><br><b>Affiancamento</b><br><sub>Una barra sottile in alto, accento ambra, arrotondata come Normale; "Affianca le finestre aperte" dispone le finestre aperte una accanto all'altra</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/road.webp" alt="Strada bianca"><br><b>Strada bianca</b><br><sub>Avorio chiaro con oro: tenui triangoli low-poly, alcuni tracciati in oro, dietro la barra, i suoi pannelli e rust-settings</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/ruby.webp" alt="Rubino"><br><b>Rubino</b><br><sub>Granato intenso con un accento rubino brillante: una sfumatura morbida dall'alto verso il basso con una leggera lucentezza, dietro la barra e i suoi pannelli</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win98.webp" alt="Windows 98"><br><b>Windows 98</b> (BETA)<br><sub>Grigio classico con accento blu navy, angoli squadrati, Tahoma. Smussi 3D sulla barra e su Explorer</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win7.webp" alt="Windows 7"><br><b>Windows 7</b><br><sub>Blu vetro in stile Aero con testo bianco</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-light.webp" alt="Windows 11 chiaro"><br><b>Windows 11 chiaro</b><br><sub>I grigi chiari di Windows 11 con un accento blu</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-dark.webp" alt="Windows 11 scuro"><br><b>Windows 11 scuro</b><br><sub>I grigi scuri di Windows 11 con un accento azzurro</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/oxid.webp" alt="Oxid"><br><b>Oxid</b> (BETA; di <a href="https://github.com/bloodyhill">@bloodyhill</a>)<br><sub>Dock e pannelli Liquid Glass renderizzati sulla GPU; il vetro si può disattivare</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/sakura.webp" alt="Sakura"><br><b>Sakura</b><br><sub>Rosa pallido con una sfumatura morbida dal rosa al lilla</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/lagoon.webp" alt="Laguna"><br><b>Laguna</b><br><sub>Verde acqua intenso con una sfumatura dal verde al blu</sub></td>
</tr>
</table>

<details>
<summary><b>Aspetti salvati, file dei temi e trasparenza delle anteprime</b></summary>

La finestra delle impostazioni definisce anche la posizione della barra (in basso, in alto, a sinistra o a destra: una barra laterale mostra solo le icone e i pannelli si aprono accanto a essa), la dimensione delle icone e il nascondimento automatico. Win+Alt+T affianca le finestre aperte.

Per cambiare aspetto insieme a Windows, apri **Aspetti salvati → Segui Windows** e scegli un aspetto salvato sia per **Chiaro** sia per **Scuro**. WinRust usa la modalità delle **app** di Windows, anche quando Windows usa modalità diverse per app e sistema. **Usa l'aspetto fisso** ripristina le tue precedenti impostazioni manuali. Anche scegliere un tema o applicare direttamente un aspetto fa uscire dal cambio automatico.

Il file facoltativo `%ProgramData%\WinRust\windows-looks.txt` contiene `light=<nome dell'aspetto salvato>` e `dark=<nome dell'aspetto salvato>`, uno per riga. Una coppia incompleta o un aspetto eliminato lasciano in uso l'aspetto fisso. Il cambio di modalità di Windows non scrive né gli aspetti salvati né i file dell'aspetto manuale.

La scelta è salvata in `%ProgramData%\WinRust\style.txt`.

Per un dock flottante color verde acqua, aggiungi le due righe di [Mist Teal](assets/themes/mist-teal.txt) in fondo a `%ProgramData%\WinRust\themes.txt` (un file di testo UTF-8). Apri **Impostazioni della barra → Aspetti salvati** e scegli **Mist Teal Light** o **Mist Teal Dark**.

[Resource colors](assets/themes/resource-colors.txt) ne aggiunge altri dieci allo stesso modo: **Resource Blue**, **Purple**, **Green**, **Amber** e **Red**, ciascuno in versione Light e Dark. C'è un colore per ogni risorsa di un PC: CPU, memoria, disco, rete e GPU. Colorano la barra, il file manager, la ricerca e strumenti come Blocco note e Calcolatrice; Gestione attività mantiene i propri colori. Per un aspetto tutto tuo, copia una riga e cambiane il nome e i valori `RRGGBB`.

Attiva **Sfondo trasparente delle anteprime** nelle impostazioni della barra (sezione trasparenza) per rendere traslucidi i bordi delle anteprime delle finestre di Alt+Tab e della barra delle applicazioni. Le schede delle finestre, i titoli e le miniature dal vivo restano opachi. L'opzione è disattivata per impostazione predefinita ed è indipendente da **Opacità della barra**.

</details>

## Benchmark

Misurazioni una tantum su una sola macchina (Windows 11 IoT Enterprise 10.0.26300, RTX 4060 Laptop, NTFS). Considerale ordini di grandezza, non numeri da laboratorio.

<p align="center"><img src="docs/screenshots/benchmark.webp" alt="Grafico dei benchmark di WinRust: ricerca di file 185× più veloce, compressione ZIP 64× più veloce, memoria della shell 8× inferiore e finestre di cartella 7× più veloci rispetto a Windows" width="100%"></p>

| Cosa | Windows | WinRust | Differenza |
|---|---:|---:|---:|
| Ricerca di file su tutto C: (`dir /s` contro rust-search) | 8.340 ms | 45 ms | **185×** |
| Apertura di una finestra di cartella | 420 ms | 60 ms | **7×** |
| Memoria della shell (quattro processi della shell contro explorer.exe) | 366 MB | 46 MB | **8×** |
| Compressione di 5.000 file in uno ZIP | 48,4 s | 0,75 s | **64×** |

In breve: **dal 61 al 99% più veloce o più piccolo nei test di dimensione/velocità, alla pari sulla CPU a riposo e sulla copia di un singolo file grande.**

<details>
<summary><b>Tutte le righe dei benchmark, avvertenze e carico in background</b></summary>

| Cosa | Windows | WinRust | Differenza |
|---|---|---|---|
| Ricerca di file (rust-search su tutto C: contro `dir /s` su una sola cartella) | 8.340 ms | 45 ms | **185×** · 99,5% più veloce |
| Lo stesso contro `Get-ChildItem -Recurse` | 16.200 – 28.600 ms | 45 ms | **360–636×** · 99,7–99,8% più veloce |
| Apertura di una finestra di cartella (rust-explorer, mediana di 5 esecuzioni) | 420 ms | 60 ms | **7×** · 86% più veloce |
| Memoria della shell (topbar + rust-explorer + rs-shell + reshell contro explorer.exe) | 366 MB | 46 MB | **8×** · 87% in meno |
| Lo stesso, più l'indice di ricerca (53 MB) | 366 MB | 99 MB | **3,7×** · 73% in meno |
| Dimensione del binario del gestore di file (ora con ZIP e 7z inclusi) | 3.280 KB | 1.284 KB | **2,6×** · 61% più piccolo |
| Dimensione del binario di Gestione attività | 5.791 KB | 1.186 KB | **4,9×** · 80% più piccolo |
| CPU a riposo della barra (topbar dopo l'ottimizzazione, % di un core) | 0,00–0,10% (explorer) | 0,05–0,10% | alla pari con Explorer |
| Copia di 5.000 file piccoli, ~160 MB (rust-explorer: IFileOperation, il motore di Explorer, contro il proprio motore di copia) | 16,3 s | 2,3 s | **7×** · 86% più veloce |
| Copia di un file da 1 GB (idem) | 0,58 s | 0,60 s | uguale |
| Compressione degli stessi 5.000 file in ZIP (`Compress-Archive` contro Compress to ZIP di rust-explorer) | 48,4 s | 0,75 s | **64×** · 98% più veloce |

In breve: **dal 61 al 99% più veloce o più piccolo nei test di dimensione/velocità, alla pari sulla CPU a riposo e sulla copia di un singolo file grande.** Avvertenze: rs cerca in un indice MFT già pronto (e lo paga con 53 MB di memoria), mentre `dir` e PowerShell percorrono il disco da zero; durante il test explorer.exe era ancora in esecuzione con le sue finestre, quindi il guadagno di memoria è leggermente sovrastimato; Windows Search e Gestione attività di Windows non sono stati confrontati. Le prove di copia e ZIP (`cargo test -p rust-explorer --release bench -- --ignored`) sono esecuzioni singole su dati appena scritti, quindi entrambe le parti leggevano dalla cache in memoria; il nostro ZIP era leggermente più grande (0,9 MB contro 0,7 MB) perché ogni file viene compresso su un proprio core.

### Carico in background

I programmi che restano in esecuzione, prima e dopo la riscrittura a eventi della v0.5.7, sulla stessa macchina: tempo di CPU usato in 60 s di desktop a riposo (il `TotalProcessorTime` del processo), memoria privata e handle aperti. "Prima" è la build installata subito prima della riscrittura.

| Programma | CPU a riposo prima | CPU a riposo dopo | Memoria privata prima | dopo | Handle prima | dopo |
|---|---|---|---|---|---|---|
| topbar | 6,3 ms/s (0,63% di un core) | 0,5 ms/s (0,05%) | 9,2 MB | 7,7 MB | 459 | 426 |
| rs-launcher (Alt+Space, nascosto) | 6,3 ms/s (0,63%) | 0 | 12,7 MB | 1,4 MB | 800 | 110 |
| rs-shell | 2,1 ms/s (0,21%) | 0 | 1,2 MB | 1,3 MB | 95 | 102 |
| rs (servizio dell'indice di ricerca) | 0 | 0,26 ms/s | 59,6 MB | 56,7 MB | 70 | 70 |

Cosa è cambiato: la barra segue gli eventi delle finestre invece di elencare tutte le finestre due volte al secondo, e disegna il suo sfondo una volta sola invece che a ogni frame; rs-launcher non aggiorna più l'intero elenco dei processi ogni 2 s; rs-shell ha smesso di avviare reg.exe e di acquisire snapshot dei processi. La riga sulla CPU a riposo della tabella precedente è stata misurata in un altro modo, prima di questo lavoro.

</details>

## Community

<p align="center">
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-WinRust%20community-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord" height="42"></a>
</p>
<p align="center">Domande, aiuto, idee e le tue configurazioni: chatta con gli altri utenti e con lo sviluppatore, in inglese e russo.</p>

- **Hai trovato un bug o vuoi una funzionalità?** [Apri una issue](https://github.com/HuhDept/WinRust/issues/new). Indica la tua versione di Windows e quali plugin sono installati; se è coinvolto l'installer, allega la parte finale di `%ProgramData%\plugin-launcher\install.log`. Vanno bene sia l'inglese sia il russo.
- **Le pull request sono benvenute.** Una correzione o una funzionalità per PR, compilata e testata (`cargo test --workspace`). Le PR grandi che mescolano molte modifiche sono difficili da revisionare e vengono chiuse.
- **Traduzioni.** WinRust usa le macro `t!` e `tf!` definite in `common/`. Per aggiungere una lingua, registrala in `Lang` e traducine tutti i testi.

## Cronologia delle stelle

<p align="center">
  <a href="https://star-history.com/#HuhDept/WinRust&amp;Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date&amp;theme=dark">
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date">
      <img alt="Grafico della cronologia delle stelle di HuhDept/WinRust" src="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date" width="100%">
    </picture>
  </a>
</p>

## Contributori

<p align="center">Grazie a tutti coloro che aiutano a costruire WinRust.</p>
<p align="center">
  <a href="https://github.com/HuhDept/WinRust/graphs/contributors">
    <img src="https://contrib.rocks/image?repo=HuhDept/WinRust" alt="Contributori di WinRust">
  </a>
</p>

## Per gli sviluppatori

### Architettura

```mermaid
flowchart LR
  installer["WinRust.exe<br/>plugin-launcher"]

  subgraph shell["Shell"]
    topbar["topbar"]
    reshell["ReShell"]
    explorer["rust-explorer"]
    rsshell["rs-shell"]
    search["rust-search"]
    launcher["rs-launcher"]
    oxid["oxid-settings"]
    spotify["view-bar-spotify"]
  end

  subgraph tools["App e strumenti"]
    taskmgr["rtaskmgr-win32"]
    rsdu["rs-du"]
    wiztree["wiztree"]
    photoview["photoview"]
    wintools["wintools"]
    settings["rust-settings"]
    wallpaper["rs-wallpaper"]
    shortcuts["rust-shortcuts"]
  end

  installer --> topbar
  installer --> explorer
  installer --> search
  installer --> taskmgr
  installer --> wintools
  installer --> settings
  installer --> shortcuts
  installer --> wiztree
  installer --> photoview

  topbar --> reshell
  topbar --> rsdu
  topbar --> oxid
  topbar --> spotify
  explorer --> rsshell
  search --> launcher
  taskmgr --> rsdu
  settings --> wallpaper
```

Ogni componente è incorporato nell'unico installer e viene installato in ordine di dipendenza. Ogni plugin salva i valori di Windows che modifica, così la disinstallazione può ripristinarli.

### Struttura

```
src/            l'installer (plugin-launcher.exe)
  main.rs         la tabella dei plugin PLUGINS: nome, testi, coppia install/uninstall, icona
  install/        cosa modifica ogni plugin e come viene annullato (un file per plugin)
  cli.rs, ui.rs   la riga di comando e la finestra; entrambe chiamano le stesse funzioni di installazione
common/         winrust-common: cambio di lingua (t!/tf!: 15 lingue), stili e palette dell'interfaccia, parser dell'output di reg.exe, lettore della MFT di NTFS
plugins/        sorgenti di ogni plugin, ciascuno un crate a sé
ReShell/        reshell (tasti di scelta rapida del desktop, rete di sicurezza per topbar), distribuito con topbar
payload.txt     gli exe incorporati nell'installer, e dove li mette la build
payload/        quegli exe una volta compilati (non in git)
scripts/        build, aggiornamento, release
```
Tutto è un unico workspace cargo (un solo `Cargo.lock`, ogni exe in `target\release`). `plugins/rust-search` viene compilato separatamente perché richiede `panic = "unwind"` (vedi `Cargo.toml`).

### Aggiungere una lingua

`t!("русский", "english", ja: "日本語", pt: "português", zh: "中文", ko: "한국어", uk: "українська")` e `tf!(…)` restituiscono ogni testo nella lingua corrente. Russo e inglese sono obbligatori; le altre sono facoltative (`ja:`, `pt:`, `zh:`, `cs:`, `es:`, `de:`, `fr:`, `tr:`, `tw:`, `ko:`, `uk:`, `ar:`, `it:`) e, quando mancano, mostrano il testo inglese. Le lingue sono l'enum `Lang` in `common/src/i18n.rs`.

### Build

Servono Windows x64 e Rust stable (1.95+) con la toolchain MSVC.
```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```
Risultato: `target\release\plugin-launcher.exe`, con tutti i plugin all'interno. Prima chiudi un eventuale installer in esecuzione. Test: `cargo test --workspace` (e `cargo test` in `plugins\rust-search`). La CI esegue le stesse cose a ogni push sia per x64 sia per ARM64 (`.github/workflows/build.yml`).

| Script | Cosa fa |
|---|---|
| `build-all.ps1` | tutto: plugin → `payload\` → installer |
| `build-plugins.ps1` | solo i plugin → `payload\` (senza ricompilare l'installer) |
| `update-plugin.ps1 <plugin>` | ricompila e reinstalla un plugin installato senza ricompilare l'installer (chiede i privilegi di amministratore tramite UAC) |
| `user-mode.ps1`, `dev-update.ps1` | modalità sviluppatore: esegue topbar, rust-explorer, rs-shell e reshell da `%LOCALAPPDATA%` sopra Explorer, e li sostituisce senza privilegi di amministratore |
| `check.ps1` | clippy e test di tutti e tre i progetti; le note per gli agenti di coding sono in [AGENTS.md](AGENTS.md) |
| `bench.ps1` | il benchmark della ricerca e di Gestione attività |
| `publish.ps1`, `release.ps1` | commit e push; release su GitHub con `WinRust.exe` |

### Riga di comando

Da un terminale **con diritti di amministratore**:
```
plugin-launcher list
plugin-launcher install <plugin>... --yes (uno o più nomi, oppure `all` per i componenti predefiniti; senza --yes stampa solo gli avvisi)
plugin-launcher install <plugin>...|all --dry-run --json
plugin-launcher update <plugin>|all        (reinstalla da payload\ in una build cargo target\release)
plugin-launcher uninstall <plugin>
plugin-launcher rollback --yes           (rimuove tutto)
plugin-launcher try [minuti]             (la barra per 15 min da una cartella temporanea, poi tutto torna com'era)
plugin-launcher autoupdate               (un controllo degli aggiornamenti adesso: ciò che esegue l'attività WinRust-update)
```

Prima di installare, esegui `plugin-launcher install rust-explorer topbar --dry-run --json`. Stampa su stdout un oggetto JSON con un array `components`. Ogni voce ha un `order` che parte da uno, un `name` e un `warning`. Per esempio, `topbar` è elencato prima di `rust-explorer` anche se lo indichi per secondo. Questo è l'ordine in cui `install` considera i componenti selezionati. Un'installazione reale salta i componenti già installati. L'anteprima non tocca impostazioni e file, compresa la lingua dell'installer. Usa entrambi i flag senza `--yes` né `--lang`.

Per includere `rust-explorer` in una nuova installazione in blocco, esegui `plugin-launcher install all rust-explorer --yes`. Se `topbar` è già installato, puoi installare `rust-explorer` da solo.
Più plugin in un unico comando vengono installati nell'ordine della tabella (topbar prima di rust-explorer); uno che fallisce non ferma gli altri. Codici di uscita: 0 successo, 1 errore (almeno un plugin è fallito), 2 argomenti errati o `--yes` mancante. Senza argomenti si apre la finestra. Log di installazione: `%ProgramData%\plugin-launcher\install.log`.

### Compatibilità con il desktop nativo

Per i motori di sfondi e gli organizzatori del desktop che hanno bisogno del desktop di Esplora risorse di Windows,
l'overlay supporta una [modalità desktop nativo](docs/native-desktop.md) facoltativa.
Mantiene la barra delle applicazioni e gli strumenti di WinRust, mentre Windows gestisce le icone e i menu del desktop.

### Aggiungere un plugin

1. Un crate in `plugins/<nome>`, aggiunto a `members` nel `Cargo.toml` radice.
2. Una riga in `payload.txt`.
3. `src/install/<nome>.rs` con una coppia install/uninstall (e una riga `mod` in `src/install/mod.rs`). Salva i valori originali prima di modificare qualsiasi cosa, così la disinstallazione può ripristinarli.
4. Una voce in `PLUGINS` (`src/main.rs`). La finestra, la sua altezza e la riga di comando la rilevano da sole.

## WinRust Store

WinRust non conserva i dati dei progetti: ogni progetto distribuisce il proprio `winrust.toml`, i propri contenuti multimediali e i propri download, e WinRust tiene soltanto un indice dei progetti approvati e degli hash dei file. Le approvazioni sono vincolate a un commit più un hash SHA-256 (immagini comprese). L'installazione avviene per utente, mai come amministratore. Vedi `docs/store.md` per la specifica completa e `docs/examples/winrust.toml` per un manifest di esempio.

## Licenza

Distribuito, a tua scelta, sotto licenza [MIT](LICENSE-MIT) oppure [Apache-2.0](LICENSE-APACHE).

---

<p align="center">
  <img src="assets/logo.svg" alt="" width="42"><br>
  <sub>Fatto con Rust · <a href="https://discord.gg/5H4r7kBsxP">Discord</a> · <a href="https://github.com/HuhDept/WinRust/issues/new">Segnala un bug</a> · Metti una stella al repo se WinRust ti è utile</sub>
</p>
