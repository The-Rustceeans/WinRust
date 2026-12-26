<p align="center"><img src="assets/logo.svg" alt="WinRust" width="120"></p>

<h1 align="center">WinRust</h1>

<p align="center"><b>Ihr Windows, ohne den Ballast.</b><br>Die Taskleiste, der Datei-Explorer, die Dateisuche und der Task-Manager in Rust neu geschrieben: nativ, winzig und schnell.</p>

<p align="center">
  <a href="https://github.com/HuhDept/WinRust/releases/latest"><img src="https://img.shields.io/github/v/release/HuhDept/WinRust?style=for-the-badge&logo=github&label=release&color=B7410E" alt="Latest release"></a>
  <a href="https://github.com/HuhDept/WinRust/releases"><img src="https://img.shields.io/github/downloads/HuhDept/WinRust/total?style=for-the-badge&label=downloads&color=0078D4" alt="Downloads"></a>
  <a href="https://trendshift.io/repositories/364300?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-364300"><picture><source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/364300/daily?language=Rust&amp;theme=dark"><img src="https://trendshift.io/api/badge/trendshift/repositories/364300/daily?language=Rust" alt="WinRust | Trendshift" width="127" height="28"></picture></a>
  <a href="https://github.com/HuhDept/WinRust/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/HuhDept/WinRust/build.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=build" alt="Build"></a>
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-join-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord"></a>
</p>
<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?style=flat-square" alt="Windows 10 | 11 x64">
  <img src="https://img.shields.io/badge/made%20with-Rust-B7410E?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/no-.NET%20%C2%B7%20Electron-6E5494?style=flat-square" alt="No .NET, no Electron">
  <img src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-555?style=flat-square" alt="License">
  <a href="https://github.com/HuhDept/WinRust/stargazers"><img src="https://img.shields.io/github/stars/HuhDept/WinRust?style=flat-square&logo=github&color=E3B341" alt="Stars"></a>
</p>

<p align="center">
  <a href="https://github.com/HuhDept/WinRust/releases/latest"><b>WinRust.exe herunterladen</b></a> ·
  <a href="#installation">Installation</a> ·
  <a href="#was-installiert-wird">Was drin ist</a> ·
  <a href="#benchmark">Benchmarks</a> ·
  <a href="#community">Community</a> ·
  <a href="https://discord.gg/5H4r7kBsxP">Discord</a> ·
  <a href="CODE_SIGNING.md">Code-Signier-Richtlinie</a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.tr.md">Türkçe</a> · <b>Deutsch</b></p>

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="WinRust-Desktop im Stil Normal: Rust Explorer und Einstellungen über einer blau-orangen Tapete, unten die Leiste mit App-Symbolen, CPU und Speicher" width="100%"></p>

> [!WARNING]
> **Bitte zuerst lesen.** WinRust schaltet die Windows-Suche ab, blendet die Taskleiste aus und kann den Explorer als Shell abschalten. Die exe ist nicht code-signiert, daher warnt SmartScreen. Das Installationsprogramm versucht zuerst, einen Wiederherstellungspunkt anzulegen (Windows legt ihn nur bei aktivem Systemschutz an, höchstens einmal in 24 Stunden) – probieren Sie WinRust daher zuerst auf einem Ersatzrechner oder in einer VM.
>
> Laden Sie WinRust nur von [GitHub Releases](https://github.com/HuhDept/WinRust/releases) herunter; `winrust.com` gehört nicht zu uns.

> [!IMPORTANT]
> **Hinweis zum KI-Training.** Wir erlauben Anthropic nicht, WinRust oder irgendetwas von uns zu trainieren. Das umfasst Code, Dokumentation, Issues, Pull Requests und Kommentare. Den vollständigen Text finden Sie in [ANTHROPIC-AI-TRAINING-REFUSAL.md](ANTHROPIC-AI-TRAINING-REFUSAL.md).

<details>
<summary><b>Inhaltsverzeichnis</b></summary>

- [Warum WinRust](#warum-winrust)
- [So sieht es aus](#so-sieht-es-aus)
- [Installation](#installation)
- [Antiviren-Warnungen](#antiviren-warnungen)
- [Entfernen](#entfernen)
- [Was installiert wird](#was-installiert-wird)
- [Stile](#stile)
- [Benchmark](#benchmark)
- [Community](#community)
- [Star-Verlauf](#star-verlauf)
- [Mitwirkende](#mitwirkende)
- [Für Entwickler](#für-entwickler)
- [WinRust Store](#winrust-store)
- [Lizenz](#lizenz)

</details>

## Warum WinRust

<p align="center"><b>185×</b> schnellere Suche · <b>46 MB</b> Shell-Speicher · <b>13</b> Stile · <b>14</b> Sprachen</p>

<table>
<tr>
<td width="33%" valign="top"><b>Schnell</b><br>Ein Ordnerfenster öffnet in 60 ms statt 420 ms; eine Suche über das ganze Laufwerk C: dauert 45 ms (<a href="#benchmark">Messungen</a>).</td>
<td width="33%" valign="top"><b>Leicht</b><br>Die ganze Shell belegt 46 MB Arbeitsspeicher; explorer.exe belegte 366 MB.</td>
<td width="33%" valign="top"><b>Nativ</b><br>Kleine Win32-Programme: kein .NET, kein Electron.</td>
</tr>
<tr>
<td width="33%" valign="top"><b>Umkehrbar</b><br>Jeder Wert wird vor der Änderung gespeichert und beim Deinstallieren zurückgesetzt. Ein Knopf entfernt alles.</td>
<td width="33%" valign="top"><b>Ihres</b><br>Dreizehn Stile plus gespeicherte Designs, darunter das Liquid-Glass-Dock „Oxid“ (BETA), jede Farbe, die Leiste an jeder Kante, 14 Sprachen.</td>
<td width="33%" valign="top"><b>Gemeinsam</b><br>Hilfe, Ideen und Setups auf Englisch und Russisch auf <a href="https://discord.gg/5H4r7kBsxP">Discord</a>.</td>
</tr>
</table>

## So sieht es aus

<table>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/explorer.webp" alt="Rust Explorer im Design Normal mit Tabs, Schnellzugriff, Laufwerken und dem Ordner WinRustDemo"><br><sub><b>Rust Explorer</b> · Tabs, Schnellzugriff und ein aufgeräumter Projektordner</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/task-manager.webp" alt="WinRust Task-Manager, Seite Leistung, mit CPU-Diagramm, Speicher, Laufwerken, Ethernet und GPU im Design Normal"><br><sub><b>Task-Manager</b> · Seite Leistung mit CPU, Speicher, Laufwerken, Ethernet und GPU</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/settings.webp" alt="WinRust Einstellungen, Übersicht Anzeige &amp; System, mit Seitenleiste und Karten für Anzeige, Sound, Energie &amp; Speicher, Netzwerk, Windows Update und Sicherheit"><br><sub><b>Einstellungen</b> · Seitenleiste und Übersicht Anzeige &amp; System</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/personalization.webp" alt="Die Seite Personalisierung der WinRust Einstellungen mit Vorschauen aller 13 Stile"><br><sub><b>Personalisierung</b> · Alle 13 Stile, eigene Farben, die Sprache</sub></td>
</tr>
</table>

## Installation

1. Laden Sie `WinRust.exe` aus der [neuesten Version](https://github.com/HuhDept/WinRust/releases/latest) herunter (Windows 10/11, x64).
2. Führen Sie sie als Administrator aus.
3. Das Fenster ist ein kleiner Desktop: Jedes Fenster darauf und die Taskleiste ist eine Komponente. Klicken Sie die gewünschten an und drücken Sie **Installieren**. Auf einem System ohne WinRust sind Datenträgeranalyse, Fotoanzeige und Einstellungen bereits ausgewählt: Sie ersetzen und entfernen nichts in Windows. Klicken Sie eine installierte Komponente an, um sie zu entfernen. Bevor etwas in Windows ersetzt oder entfernt wird, sagt das Installationsprogramm, was sich ändert, und fragt nach. Komponenten werden in der richtigen Reihenfolge installiert; eine, die scheitert oder übersprungen wird, hält die anderen nicht auf, und jedes Fenster zeigt am Ende sein eigenes Ergebnis.

**Zuerst ausprobieren:** Wenn nichts installiert ist, bietet das Fenster **15 Minuten ohne Installation testen**: Leiste, Start und Schnelleinstellungen laufen aus einem temporären Ordner, schließen sich dann und die Windows-Taskleiste kommt zurück. Es wird nichts installiert.

<details>
<summary><b>Updates, Sprache und weitere Hinweise zur Installation</b></summary>

Die Windows-Suche ist optional: Auf einem abgespeckten Windows (zum Beispiel einem debloateten LTSC-Image ohne Windows-Suchdienst) wird dieser Schritt mit einer Warnung übersprungen, statt die Installation abzubrechen.

Wenn die UAC-Abfrage nach dem Passwort **eines anderen Administrators** fragt, landen die Einstellungen pro Benutzer (Autostart-Einträge, geplante Aufgaben, PowerShell-Profil, Suchberechtigungen) trotzdem bei dem Benutzer, der angemeldet ist, nicht bei dem Administrator, dessen Passwort Sie eingegeben haben. Kann das Installationsprogramm nicht erkennen, wer das ist, bricht es ab, bevor es etwas ändert.

**Automatische Updates:** Nach der ersten Installation prüft eine geplante Aufgabe `WinRust-update` (läuft als SYSTEM, ohne UAC-Abfrage) beim Start und stündlich im Netz nach der neuesten Version (und stößt im Hintergrund die 30-Tage-Quarantäne-Bereinigung von `rs-du` an). Sie lädt die neue `WinRust.exe` (und jedes Programm, das eine Version eigenständig mitbringt) herunter und prüft jede Datei gegen ein Manifest, das mit dem Schlüssel des Projekts signiert ist (eine manipulierte oder unsignierte Version wird abgelehnt); die neue `WinRust.exe` ersetzt dann die installierten Programme, die sich von den mitgelieferten unterscheiden. Nur bereits installierte Dateien werden ersetzt. Ein laufendes Programm wechselt beim nächsten Start auf die neue Version (bei der Anmeldung oder nach einem Neustart). Protokoll: `%ProgramData%\plugin-launcher\install.log` (Zeilen mit `autoupdate:`). Zum Abschalten deaktivieren Sie die Aufgabe `WinRust-update` in der Aufgabenplanung; **WinRust entfernen** löscht sie.

**Neueste Builds von main:** Jeder Push auf `main` lädt die Artefakte **`WinRust`** (x64) und **`WinRust-arm64`** unter **Actions → `build`** hoch, falls Sie Korrekturen vor der nächsten Version möchten.

**Manuelles Update:** Laden Sie die neue `WinRust.exe` von der Releases-Seite herunter, führen Sie sie als Administrator aus und drücken Sie auf der ersten Seite **Aktualisieren…** (erscheint, wenn sich mindestens eine installierte Komponente vom Installationsprogramm unterscheidet): Abweichende Komponenten sind angehakt, haken Sie ab, was bleiben soll, und drücken Sie **Aktualisieren**. Ihre Einstellungen und die gespeicherten ursprünglichen Windows-Werte bleiben erhalten.

Das Installationsprogramm ist auf Englisch. In seiner Ecke gibt es ein Sprach-Auswahlmenü – English, Русский, 日本語, Português (Brasil), 简体中文, Čeština, Español, Deutsch, Français, Türkçe, 繁體中文（台灣）, 한국어, Українська, العربية (ein Text ohne Übersetzung erscheint auf Englisch); dieselbe Liste steckt hinter dem Zahnrad der Leiste (**Leisteneinstellungen → Sprache**), und rust-settings hat sie auf der Seite Personalisierung (**Sprache der Oberfläche**). Die Wahl wird in `%ProgramData%\WinRust\lang.txt` gespeichert (`en`, `ru`, `ja`, `pt`, `zh`, `cs`, `es`, `de`, `fr`, `tr`, `zh-TW`, `ko`, `uk`, `ar`); jedes laufende WinRust-Programm wechselt innerhalb einer Sekunde, ohne Neustart (ein Fenster, das manche Texte beim Öffnen erzeugt, etwa Menüs oder Spaltenköpfe, zeigt sie beim nächsten Öffnen in der neuen Sprache).

</details>

## Antiviren-Warnungen

Manche Antivirenprogramme (Kaspersky, ESET, ein paar Engines bei VirusTotal) schlagen bei `WinRust.exe` an oder löschen eines der Programme, die es entpackt. Das sind heuristische Vermutungen, keine bekannte Malware-Signatur. WinRust sieht für sie verdächtig aus, weil:

- die exe noch nicht code-signiert ist;
- sie ihre Programme in einer einzigen Datei mitbringt und beim Installieren entpackt;
- sie tut, was ein Shell-Ersatz tun muss: ihre Programme bei der Anmeldung über geplante Aufgaben starten, Win-Taste-Kürzel abfangen, Explorer und Windows-Suche stoppen.

So prüfen Sie, was Sie heruntergeladen haben:

- `Get-FileHash WinRust.exe` muss mit dem Hash in der `manifest.txt` derselben Version übereinstimmen (mit dem Schlüssel des Projekts signiert; der Auto-Updater prüft dieselbe Datei);
- der gesamte Quellcode liegt in diesem Repository, und die CI baut und testet jeden Push.

Wenn das Installationsprogramm meldet, dass eine Datei entfernt wurde, war es Ihr Antivirenprogramm: Stellen Sie sie aus der Quarantäne wieder her und melden Sie es bitte dem Hersteller als Fehlalarm (die meisten haben dafür ein Webformular).

## Entfernen

- **WinRust entfernen** auf der ersten Seite des Installationsprogramms macht alles rückgängig: Windows-Suche, Taskleiste, Explorer und Dienste kommen zurück.
- Ohne das Installationsprogramm (zum Beispiel wenn das Antivirenprogramm es gelöscht hat): **Einstellungen → Apps → Installierte Apps → WinRust → Deinstallieren** bewirkt dasselbe wie WinRust entfernen.
- Einzelne Plugins: `plugin-launcher uninstall <plugin>` (siehe [Befehlszeile](#befehlszeile)).
- **Wenn der Bildschirm ohne Taskleiste oder Desktop zurückbleibt:** Drücken Sie Strg+Alt+Entf → Task-Manager → Neuen Task ausführen → `explorer.exe`, führen Sie dann das Installationsprogramm aus und drücken Sie WinRust entfernen.

Beim Deinstallieren stellt `rust-explorer` die Startwerte der Dienste und die vor der Installation gespeicherte svchost-Gruppierungsschwelle wieder her. Dienste, deren Starteinstellungen geändert wurden, kehren außerdem in den vor der Änderung gespeicherten Zustand (laufend oder gestoppt) zurück. Ältere Installationen können nur die Werte wiederherstellen, die sie gespeichert haben.

## Was installiert wird

<details>
<summary><b>rust-search</b> · Dateisuche über alle NTFS-Laufwerke, Alt+Space</summary>
<br>

Mit topbar öffnet Win+R den Ausführen-Modus: Verlauf, Ordner-Vervollständigung (Tab), Strg+Umschalt+Enter führt als Administrator aus. Win+S und Win+Q öffnen ebenfalls die Suche. Sofortige Treffer über den Dateien: ein Rechner (`2+2*2`, Enter kopiert), Windows-Werkzeuge und Einstellungen nach Namen, `kill <name>` beendet ein Programm, die Befehle Ihrer Mods. Der **Mod-Store** ist oben im Startmenü angepinnt (oder tippen Sie `mods`): Community-Mods in der WinRust-Mod-Sprache (Hotkeys, Suchbefehle, Timer, Reaktionen auf Fenster / Akku / Zwischenablage, Widgets auf der Leiste, Textbausteine; sandboxed, mit Berechtigungen, die vor der Installation angezeigt werden), mit **✓ Von einem Moderator geprüft** markiert, wenn geprüft und signiert ([eigenen erstellen](mods/README.md)). Um Ordner aus den Ergebnissen herauszuhalten, tragen Sie sie in `%APPDATA%\WinRust\search-exclude.txt` ein, eine Zeile pro Eintrag: `D:\Builds` (dieser Ordner und alles darin), `W:` (das ganze Laufwerk) oder `node_modules` (Dateien oder Ordner mit diesem Namen an beliebiger Stelle); die nächste Suche verwendet die Datei. Um ein Laufwerk nicht zu indizieren, deaktivieren Sie seine Aufgabe `rs-search-<Buchstabe>` in der Aufgabenplanung (Admin): Neuinstallation und Updates lassen sie deaktiviert. Innerhalb von Dateien suchen Sie mit `text:begriff *.rs C:\ordner` (Endungen und Ordner sind optional; Standard: Ihr Benutzerprofil): liest reine Textdateien, PDF- und Office-Dokumente, zuletzt geänderte Dateien zuerst. Es gibt keine Hintergrund-Indizierung: Die erste Suche liest die Dateien und kann Minuten dauern (das Antivirenprogramm prüft jede beim Öffnen), spätere dauern Sekunden. Was sie gelernt hat, liegt in `%LOCALAPPDATA%\rs-search\content.bin` (ein paar hundert MB bei Hunderttausenden Dateien).

**Was es in Windows ändert:** Deaktiviert den Windows-Suchdienst, blockiert SearchHost.exe, blendet das Suchfeld der Taskleiste aus

</details>

<details>
<summary><b>rtaskmgr-win32</b> · Task-Manager (Strg+Umschalt+Esc öffnet ihn)</summary>
<br>

**Was es in Windows ändert:** `taskmgr.exe` wird darauf umgeleitet (die Systemdatei bleibt unberührt). Installiert außerdem den Datenträgerreiniger **rs-du** (seine 30-Tage-Quarantäne wird im Hintergrund von der stündlichen Update-Aufgabe bereinigt, und `--restore` / `--purge` ohne Laufwerksbuchstaben decken alle Laufwerke ab). In den Einstellungen können Sie außerdem die Rückfrage vor dem Beenden mehrerer Prozesse oder eines Prozessbaums abschalten. Die Seite **Speed** hat optionale, umkehrbare Schalter: Spiele-/Arbeitsprofile (stoppen Hintergrunddienste, schließen Launcher oder Sync-Apps, starten sie wieder; solange „Spiele“ an ist, bekommen Hintergrundprogramme, die einen CPU-Kern beschäftigen, den Effizienzmodus), den Standby-Cache des Arbeitsspeichers leeren (sofort oder automatisch, solange topbar läuft), minimierte Programme ruhig halten (Effizienzmodus und niedrigere Speicherpriorität, solange topbar läuft, volle Geschwindigkeit, sobald ein Fenster wiederhergestellt wird), Windows-Startmenü, Widgets und Phone-Link-Prozesse blockieren, ein wöchentliches `winget upgrade` statt fremder Updater, Defender-Ausnahmen für Build-Caches und Spielebibliotheken, schnelleres NTFS (keine letzten Zugriffszeiten, keine 8.3-Namen), eine werbeblockierende hosts-Datei, weniger Hintergrundarbeit (Store-Apps aus dem Hintergrund gehalten, kein Peer-to-Peer-Update-Teilen, keine Startverzögerung, Defender-Planprüfungen mit niedriger Priorität) und das Abschalten von Virtualisierungsbasierter Sicherheit / Speicherintegrität (schnellere Spiele, schwächerer Kernel-Schutz; fragt zuerst). **Startup** listet außerdem Anmelde-/Boot-Aufgaben und Autostart-Dienste von Drittanbietern auf, mit der Angabe, wie stark jeder die letzten Starts verlangsamt hat (Windows' eigenes Boot-Protokoll). **Was ist langsam** zeigt Treiberzeit (DPC/Interrupts), hängende Fenster, langsame Datenträger und Startzeiten. Bei der Deinstallation wird alles zurückgesetzt

</details>

<details>
<summary><b>topbar</b> · Eine Leiste im Stil von Windows 11: Fenster, Uhr, Lautstärke, Menüs</summary>
<br>

Pop-up-Benachrichtigungen ohne Explorer; Suche, Aufgabenansicht und Zahnrad lassen sich ausblenden; ein breites Suchfeld, Textgröße und eine Touch-Tastatur-Schaltfläche. Neue Optionen: die App-Reihe zentriert; jede Leiste zeigt nur die Fenster ihres Monitors; Vorschauen per Klick für mehrere Fenster; PrtSc nimmt einen Bereich auf; kein Alt+Tab-Hover und kein Store-Banner. Ein Klick auf eine Benachrichtigung zeigt ihren vollen Text, und die Netzwerkliste hat einen VPN-Knopf. Seit v0.8.7: Einrast-Vorschau beim Ziehen, Win+Pfeiltasten ohne Explorer, virtuelle Desktops über die Aufgabenansicht-Schaltfläche, Sprunglisten von Apps, auf eine App-Schaltfläche gezogene Dateien öffnen sich darin, VPN-Kachel und Lautstärkemixer in den Schnelleinstellungen, ein Kalender unter dem Datum der Dynamic Island, eine Rückfrage vor Sperren, Energie sparen oder Herunterfahren, optionale Papierkorb-Schaltfläche und GPU-Widget, Symbolgröße und Symbolabstand im Infobereich. Win+Umschalt+S öffnet eine Werkzeugleiste: Bereich, Fenster oder ganzer Bildschirm, als Screenshot oder Video aufnehmen; Win+Umschalt+R startet und beendet eine Aufnahme (MP4 mit dem Ton des Rechners und, falls eingeschaltet, dem Mikrofon, in `Videos\Screen Recordings`).

**Was es in Windows ändert:** Blendet die Standard-Taskleiste aus. Installiert außerdem **reshell** (Hotkeys: Win+Strg+1/2/3 und Win+\` wechseln Desktops (Win+1..9 öffnen die App-Schaltflächen der Leiste), Win+D zeigt den Desktop, Win+I öffnet die Einstellungen, Win+E den Dateimanager; bringt die Taskleiste zurück, falls die Leiste abstürzt), **rs-du** und einen Block im PowerShell-Profil (`zoxide`, `grep`=rg, `ll`=eza, `cat`=bat; tut nichts, wenn sie fehlen). Wenn **rust-settings** ebenfalls installiert ist, öffnet **Leisteneinstellungen** die Seite **Topbar** in den WinRust Einstellungen (Karten-Layout, Live-Vorschauen, nativer Leistenmenü-Editor und Schalter für die Sichtbarkeit von Uhr und Sound-Symbol). Ohne **rust-settings** öffnet das Zahnrad (oder **Leisteneinstellungen** im Rechtsklickmenü der Leiste) das eigenständige Einstellungsfenster mit Abschnitten links: Design und Farben (der Stil, beliebige Farbe der Leiste und der WinRust-Fenster, Deckkraft der Leiste), Gespeicherte Designs (eigene Designs speichern und zwischen ihnen wechseln), Position und Größe (untere / obere / linke / rechte Kante, automatisches Ausblenden, Größe von Leiste, Symbolen und Text), Schaltflächen auf der Leiste (zentriert oder links wie in Windows 10, Start in der äußersten linken Ecke, welche Schaltflächen erscheinen), Fenster und Benachrichtigungen (Einrasten, Kacheln, eine Leiste auf jedem Monitor, Alt+Tab), Sprache und Zurücksetzen; Änderungen wirken sofort, die Tastatur funktioniert ebenfalls (Pfeile, Enter, Tab, Esc). App-Schaltflächen lassen sich per Ziehen umsortieren. Außerdem: Start gruppiert Apps nach ihrem Startmenü-Ordner (angeheftete Apps bleiben oben, der Rest bleibt gelistet); mit dem breiten Suchfeld tippen Sie direkt hinein und die Ergebnisse öffnen sich darüber; eingebaute CPU- und Speicher-Widgets; die Leiste jedes zusätzlichen Monitors kann ihre eigenen Infobereich-Symbole zeigen; ein Mittelklick beim Ziehen eines Fensters schickt es auf den nächsten Monitor. Installiert außerdem [View Bar Spotify](plugins/view-bar-spotify/README.md), ein Now-Playing-Widget auf der Leiste (`viewbar` öffnet es, `viewbar off` schließt es).

</details>

<details>
<summary><b>rust-explorer</b> · Ein Dateimanager mit Tabs und der Desktop</summary>
<br>

Papierkorb, WSL und OneDrive im linken Bereich; In Terminal öffnen / VS Code; optional alle Ordner in einem Fenster; Dateien lassen sich von Telefonen kopieren und dorthin kopieren. F11 Vollbild, Strg+Y Wiederholen, Löschen in den Papierkorb im Hintergrund, Freigabelisten `\\server`, Netzwerkordner anheften, Desktop-Symbolanordnungen speichern und wiederherstellen, Rechtsklick-Zieh-Menüs (mit Bestätigung für Papierkorb und ausführbare Dateien) und BitLocker-Entsperrabfragen für gesperrte Laufwerke.

**Was es in Windows ändert:** Ordner und Laufwerke öffnen sich darin; **der Explorer ist nicht mehr die Shell** (kommt von selbst zurück, wenn topbar scheitert). Bei Neuinstallationen werden die Starteinstellungen von InventorySvc und DoSvc sowie die svchost-Gruppierungsschwelle angepasst, sofern ihre Werte gesichert werden können. Eigener Kopierer (mehrere Dateien gleichzeitig auf SSDs, ungepuffert bei großen Dateien, Fortschritt in der Statuszeile) und Rechtsklick **In ZIP-Datei komprimieren** (alle Kerne) / **Hier entpacken** (ZIP und 7z), unsere eigene ZIP-Engine; eine `.zip` öffnet sich wie ein Ordner (durchsuchen, herauskopieren, Dateien daraus öffnen). „Im Ordner anzeigen“ aus anderen Programmen markiert die Datei (für die üblichen Ordner: Downloads, Dokumente, Desktop, Bilder, Musik, Videos und angeheftete Ordner, auch wenn kein Fenster offen ist); die Zurück-/Vorwärts-Tasten der Maus funktionieren; Rechtsklick auf den Desktop, um Symbole und Text auszublenden oder zu skalieren, oder für Anzeigeeinstellungen und Personalisieren; die Desktop- und Ordner-Menüs starten außerdem cmd oder PowerShell als Administrator in diesem Ordner; Telefone und Kameras erscheinen unter Portable Geräte (durchsuchen, Dateien öffnen). Erfordert topbar

</details>

<details>
<summary><b>rust-explorer-app</b> · Nur der Dateimanager rust-explorer, neben der normalen Windows-Taskleiste („WinRust Explorer“ im Startmenü); topbar ist nicht nötig</summary>
<br>

**Was es in Windows ändert:** Nichts, außer der Datei und einer Verknüpfung

</details>

<details>
<summary><b>wiztree</b> · Eine Karte der Datenträgerbelegung („WinRust Disk“ im Startmenü)</summary>
<br>

**Was es in Windows ändert:** Nichts, außer der Datei und einer Verknüpfung

</details>

<details>
<summary><b>photoview</b> · Eine schnelle Fotoanzeige</summary>
<br>

**Was es in Windows ändert:** Fügt sie zu „Öffnen mit“ hinzu (sie wird nicht der Standard)

</details>

<details>
<summary><b>wintools</b> · Eigener Editor, Rechner, Registrierungs-Editor, Ereignisanzeige, Geräte-Manager, Datenträgerverwaltung, Medienwiedergabe und Benachrichtigungen</summary>
<br>

Die Datenträgerverwaltung formatiert, ändert Größe, erstellt und löscht nur Nicht-System-Volumes; Benachrichtigungen zeigen nur die eigenen

**Was es in Windows ändert:** Folgen dem gewählten WinRust-Stil. Ersetzt Editor, Rechner, regedit, Ereignisanzeige, Geräte-Manager, Datenträgerverwaltung und Windows Media Player über IFEO; die Deinstallation bringt sie zurück

</details>

<details>
<summary><b>rust-settings</b> · Einstellungen in Rust</summary>
<br>

Einstellungen in Rust: Anzeige (Auflösung, Bildwiederholrate), Sound (Lautstärke), Energiesparplan und Laufwerksspeicher, Lautstärke pro App und Geräteauswahl, Nachtlicht, **Topbar**-Einstellungen (wenn `topbar` installiert ist), Bildschirmanordnung per Ziehen, Netzwerkadapter, WLAN auf jedem Adapter (Passwort oder 802.1X), VPN und Proxy, mobiler Hotspot (Name, Passwort), Bluetooth, Apps, Windows Update, Datenträgerbereinigung, Design, Übersicht der Tastenkürzel, Info. Die Seite **Kontextmenü** schaltet ab, was Programme zu diesem Menü hinzufügen (umkehrbar, wirkt nach dem Neustart des Dateimanagers). Bluetooth-Dateiübertragung, empfangene und gesendete Daten pro Adapter sowie Programme mit Größe und Installationsdatum. Die Seite **Sicherheit** zeigt den Zustand von Antivirenprogramm und Firewall, startet eine Schnell-, Voll- oder Ordnerprüfung, aktualisiert Virendefinitionen, listet letzte Funde und den Zustand von SmartScreen, Speicherintegrität, Secure Boot und TPM; das Ausschalten des Schutzes öffnet das Fenster von Windows selbst. **Live-Hintergründe:** Die Seite Personalisierung listet Ihre Wallpaper-Engine-Video-Abos und spielt eines hinter den Desktop-Symbolen ab (pro Bildschirm, mit Lautstärke, Geschwindigkeit, Füllen oder Einpassen, Pause in Spielen und im Vollbild); Szenen und Web-Hintergründe werden nicht abgespielt. Eigene Videos ebenfalls (**Video hinzufügen…**).

**Terminal im WinRust-Look:** Ein Schalter auf der Seite Personalisierung gibt cmd und PowerShell in Windows Terminal die Farben Ihres Stils und lässt cmd mit Logo und Systemübersicht starten (über den AutoRun-Wert; das Ausschalten des Schalters entfernt das wieder).

**Was es in Windows ändert:** Nichts, außer der Datei und einer Verknüpfung. Win+I und die Menüs der Leiste öffnen dieses Fenster statt der Windows-Einstellungen (nur ein paar seltene Seiten öffnen noch die des Systems)

</details>

<details>
<summary><b>rust-shortcuts</b> · Tastenkürzel-Einstellungen (<code>WinRust Shortcuts</code> im Startmenü)</summary>
<br>

Tastenkürzel-Einstellungen (`WinRust Shortcuts` im Startmenü): globale und fensterinterne Tastenkürzel für die 6 WinRust-Werkzeuge in der Registrierung anzeigen und anpassen (`rust-search`, `topbar`, `rust-explorer`, `rtaskmgr-win32`, `photoview`, `wiztree`), mit Tastenaufnahme, Konfliktprüfung, Live-Neuladen und Zurücksetzen auf die Standardwerte. Bewusst nicht in `%APPDATA%\WinRust\shortcuts.txt`: Standardtasten von Windows/Dialogen/OS-Shell (`Strg+C`/`X`/`V`/`A`, `Esc`, `Umschalt+Entf`, `Alt+Tab`, `Win+1..9` usw.), `wintools`, `rust-settings` und Mod-Hotkeys von `rust-search`.

**Was es in Windows ändert:** Nichts, außer der Datei, einer Verknüpfung und `%APPDATA%\WinRust\shortcuts.txt`.

</details>

<details>
<summary><b>debloat</b> · Aus: Telemetrie (auch ihre geplanten Aufgaben), Diagnose, Copilot, Recall, Werbung im Startmenü, Edge im Hintergrund</summary>
<br>

**Was es in Windows ändert:** Dienste, geplante Aufgaben und Registrierungsrichtlinien; alte Werte werden gespeichert und beim Deinstallieren wiederhergestellt. **Nur per Befehlszeile:** `install debloat --yes`

</details>

<details>
<summary><b>purge</b> · Entfernt den mitgelieferten Ballast wie Tiny11 es tut · <b>NICHT UMKEHRBAR, kein Rückgängigmachen</b></summary>
<br>

Entfernt den mitgelieferten Ballast wie Tiny11 es tut: Clipchamp, News, Wetter, Xbox-Overlays, Cortana, Widgets, Skype und mehr, dazu Telemetrie-Aufgaben

**Was es in Windows ändert:** **NICHT UMKEHRBAR, kein Rückgängigmachen.** Apps werden für alle Benutzer und aus dem Image entfernt; Store, Einstellungen, Start und Runtimes bleiben. Führen Sie zuerst `purge.exe` aus: Es listet nur. **Nur per Befehlszeile:** `install purge --yes` (OneDrive, Edge und alltäglich genutzte Apps wie Outlook und Teams: `purge.exe --apply --onedrive --edge --all`)

</details>

Klicken Sie auf dem WinRust-Desktop mit der rechten Maustaste auf eine leere Stelle und aktivieren Sie **WinRust-Design für Symbolmenüs verwenden**, um die oberste Ebene der Symbol-Kontextmenüs an das aktive Design anzupassen. Das ist standardmäßig aus und wirkt beim nächsten Öffnen eines Menüs. Shell-Befehle und Erweiterungs-Untermenüs behalten ihr natives Verhalten; Erweiterungen, die ihre Einträge selbst zeichnen, zeichnen sie weiterhin.

Jede Änderung außer `purge` ist umkehrbar: Die Deinstallation setzt die Werte zurück, die vorher dort standen.

## Stile

Das Zahnrad am linken Ende der Leiste öffnet die **Leisteneinstellungen**; ein Stil, der auf der Seite **Design** gewählt wird, wirkt sofort auf die Leiste, den Dateimanager (rust-explorer) und das Suchfenster (Alt+Space):

<table>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/normal.webp" alt="Normal"><br><b>Normal</b><br><sub>Windows-11-Blau, die Leiste unten</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/terminal.webp" alt="Terminal"><br><b>Terminal</b><br><sub>Grün auf Schwarz, Consolas, eckige Ecken</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/dock.webp" alt="Schwebendes Dock"><br><b>Schwebendes Dock</b><br><sub>Eine pillenförmige Leiste in der Mitte; maximierte Fenster bekommen den ganzen Bildschirm, das Dock gleitet darüber weg und kommt an der unteren Kante zurück</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/tiling.webp" alt="Kachelung"><br><b>Kachelung</b><br><sub>Eine dünne Leiste oben, bernsteinfarbener Akzent, rund wie Normal; „Die Fenster kacheln“ legt die offenen Fenster nebeneinander</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/road.webp" alt="Weiße Straße"><br><b>Weiße Straße</b><br><sub>Helles Elfenbein mit Gold: blasse Low-Poly-Dreiecke, einige in Gold nachgezogen, hinter der Leiste, ihren Panels und rust-settings</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/ruby.webp" alt="Rubin"><br><b>Rubin</b><br><sub>Tiefes Granatrot mit leuchtendem Rubin-Akzent: ein weicher Verlauf von oben nach unten mit sanftem Glanz hinter der Leiste und ihren Panels</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win98.webp" alt="Windows 98"><br><b>Windows 98</b> (BETA)<br><sub>Klassisches Grau mit Marineblau-Akzent, eckige Ecken, Tahoma. 3D-Fasen an der Leiste und im Explorer</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win7.webp" alt="Windows 7"><br><b>Windows 7</b><br><sub>Aero-artiges Glasblau mit weißem Text</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-light.webp" alt="Windows 11 Hell"><br><b>Windows 11 Hell</b><br><sub>Die hellen Grautöne von Windows 11 mit blauem Akzent</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-dark.webp" alt="Windows 11 Dunkel"><br><b>Windows 11 Dunkel</b><br><sub>Die dunklen Grautöne von Windows 11 mit hellblauem Akzent</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/oxid.webp" alt="Oxid"><br><b>Oxid</b> (BETA; von <a href="https://github.com/bloodyhill">@bloodyhill</a>)<br><sub>Liquid-Glass-Dock und -Panels, auf der GPU gerendert; das Glas lässt sich abschalten</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/sakura.webp" alt="Sakura"><br><b>Sakura</b><br><sub>Blasses Rosa mit weichem Verlauf von Rosa zu Flieder</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/lagoon.webp" alt="Lagune"><br><b>Lagune</b><br><sub>Tiefes Petrol mit Verlauf von Grün zu Blau</sub></td>
</tr>
</table>

<details>
<summary><b>Gespeicherte Designs, Theme-Dateien und transparente Vorschauen</b></summary>

Das Einstellungsfenster legt außerdem die Position der Leiste fest (unten, oben, links oder rechts: eine seitliche Leiste zeigt nur Symbole, die Panels öffnen daneben), die Symbolgröße und das automatische Ausblenden. Win+Alt+T kachelt die offenen Fenster.

Um Designs mit Windows zu wechseln, öffnen Sie **Gespeicherte Designs → Wie Windows** und wählen Sie ein gespeichertes Design sowohl für **Hell** als auch für **Dunkel**. WinRust verwendet den Windows-**App**-Modus, auch wenn Windows unterschiedliche App- und Systemmodi nutzt. **Festes Design verwenden** stellt Ihre vorherigen manuellen Einstellungen wieder her. Ein Design wählen oder ein gespeichertes Design direkt anwenden beendet ebenfalls das automatische Umschalten.

Die optionale `%ProgramData%\WinRust\windows-looks.txt` enthält `light=<Name des gespeicherten Designs>` und `dark=<Name des gespeicherten Designs>`, eine pro Zeile. Ein unvollständiges Paar oder ein gelöschtes Design lässt das feste Erscheinungsbild aktiv. Das Umschalten der Windows-Modi schreibt weder die gespeicherten Designs noch die manuellen Erscheinungsbild-Dateien.

Die Wahl wird in `%ProgramData%\WinRust\style.txt` gespeichert.

Für ein petrolfarbenes schwebendes Dock hängen Sie die zwei Zeilen aus [Mist Teal](assets/themes/mist-teal.txt) an `%ProgramData%\WinRust\themes.txt` an (eine UTF-8-Textdatei). Öffnen Sie **Leisteneinstellungen → Gespeicherte Designs** und wählen Sie **Mist Teal Light** oder **Mist Teal Dark**.

Schalten Sie **Transparenter Vorschau-Hintergrund** in den Leisteneinstellungen (Abschnitt Transparenz) ein, damit die Ränder der Alt+Tab- und Taskleisten-Fenstervorschauen durchscheinend werden. Fensterkarten, Titel und Live-Vorschaubilder bleiben deckend. Diese Option ist standardmäßig aus und unabhängig von der **Deckkraft der Leiste**.

</details>

## Benchmark

Einmalige Messungen auf einem Rechner (Windows 11 IoT Enterprise 10.0.26300, RTX 4060 Laptop, NTFS). Betrachten Sie sie als Größenordnungen, nicht als Laborwerte.

<p align="center"><img src="docs/screenshots/benchmark.webp" alt="WinRust-Benchmark-Diagramm: 185× schnellere Dateisuche, 64× schnelleres ZIP-Packen, 8× weniger Shell-Speicher und 7× schnellere Ordnerfenster als Windows" width="100%"></p>

| Was | Windows | WinRust | Unterschied |
|---|---:|---:|---:|
| Dateisuche über ganz C: (`dir /s` vs rust-search) | 8.340 ms | 45 ms | **185×** |
| Ein Ordnerfenster öffnen | 420 ms | 60 ms | **7×** |
| Shell-Speicher (vier Shell-Prozesse vs explorer.exe) | 366 MB | 46 MB | **8×** |
| 5.000 Dateien in eine ZIP packen | 48,4 s | 0,75 s | **64×** |

Kurz gesagt: **61–99 % schneller oder kleiner in den Größen-/Geschwindigkeitstests, gleich schnell bei Leerlauf-CPU und beim Kopieren einer großen Datei.**

<details>
<summary><b>Alle Benchmark-Zeilen, Einschränkungen und Hintergrundlast</b></summary>

| Was | Windows | WinRust | Unterschied |
|---|---|---|---|
| Dateisuche (rust-search über ganz C: vs `dir /s` über einen Ordner) | 8.340 ms | 45 ms | **185×** · 99,5 % schneller |
| Selbiges vs `Get-ChildItem -Recurse` | 16.200 – 28.600 ms | 45 ms | **360–636×** · 99,7–99,8 % schneller |
| Ein Ordnerfenster öffnen (rust-explorer, Median aus 5 Läufen) | 420 ms | 60 ms | **7×** · 86 % schneller |
| Shell-Speicher (topbar + rust-explorer + rs-shell + reshell vs explorer.exe) | 366 MB | 46 MB | **8×** · 87 % weniger |
| Selbiges plus der Suchindex (53 MB) | 366 MB | 99 MB | **3,7×** · 73 % weniger |
| Größe der Dateimanager-Binärdatei (jetzt mit ZIP und 7z darin) | 3.280 KB | 1.284 KB | **2,6×** · 61 % kleiner |
| Größe der Task-Manager-Binärdatei | 5.791 KB | 1.186 KB | **4,9×** · 80 % kleiner |
| Leerlauf-CPU der Leiste (topbar nach der Optimierung, % eines Kerns) | 0,00–0,10 % (explorer) | 0,05–0,10 % | auf Augenhöhe mit Explorer |
| 5.000 kleine Dateien kopieren, ~160 MB (rust-explorer: IFileOperation, Explorers Engine, vs eigener Kopierer) | 16,3 s | 2,3 s | **7×** · 86 % schneller |
| Eine 1-GB-Datei kopieren (dasselbe) | 0,58 s | 0,60 s | gleich |
| Dieselben 5.000 Dateien in ZIP packen (`Compress-Archive` vs „In ZIP-Datei komprimieren“ von rust-explorer) | 48,4 s | 0,75 s | **64×** · 98 % schneller |

Kurz gesagt: **61–99 % schneller oder kleiner in den Größen-/Geschwindigkeitstests, gleich schnell bei Leerlauf-CPU und beim Kopieren einer großen Datei.** Einschränkungen: rs durchsucht einen fertigen MFT-Index (dafür zahlt es 53 MB Arbeitsspeicher), während `dir` und PowerShell den Datenträger von Grund auf ablaufen; explorer.exe lief während des Tests noch mit seinen Fenstern, der Speichergewinn ist also leicht überzeichnet; Windows-Suche und der Standard-Task-Manager wurden nicht verglichen. Die Kopier- und ZIP-Läufe (`cargo test -p rust-explorer --release bench -- --ignored`) waren einzelne Läufe auf gerade geschriebenen Daten, beide Seiten lasen also aus dem Speicher-Cache; unsere ZIP war etwas größer (0,9 MB vs 0,7 MB), weil jede Datei auf ihrem eigenen Kern komprimiert wird.

### Hintergrundlast

Die Programme, die dauerhaft laufen, vor und nach der ereignisgesteuerten Überarbeitung von v0.5.7, auf demselben Rechner: CPU-Zeit über 60 s eines im Leerlauf befindlichen Desktops (die `TotalProcessorTime` des Prozesses), privater Speicher und offene Handles. „Vorher“ ist der Build, der unmittelbar vor der Überarbeitung installiert war.

| Programm | Leerlauf-CPU vorher | Leerlauf-CPU nachher | Privater Speicher vorher | nachher | Handles vorher | nachher |
|---|---|---|---|---|---|---|
| topbar | 6,3 ms/s (0,63 % eines Kerns) | 0,5 ms/s (0,05 %) | 9,2 MB | 7,7 MB | 459 | 426 |
| rs-launcher (Alt+Space, versteckt) | 6,3 ms/s (0,63 %) | 0 | 12,7 MB | 1,4 MB | 800 | 110 |
| rs-shell | 2,1 ms/s (0,21 %) | 0 | 1,2 MB | 1,3 MB | 95 | 102 |
| rs (Indizierungsdienst der Suche) | 0 | 0,26 ms/s | 59,6 MB | 56,7 MB | 70 | 70 |

Was sich geändert hat: Die Leiste folgt Fensterereignissen, statt jede Sekunde zweimal alle Fenster aufzulisten, und zeichnet ihren Hintergrund einmal statt in jedem Frame; rs-launcher frischt nicht mehr alle 2 s die ganze Prozessliste auf; rs-shell hat aufgehört, reg.exe zu starten und Prozess-Snapshots zu machen. Die Leerlauf-CPU-Zeile der Tabelle oben wurde auf eine andere Weise gemessen, vor dieser Arbeit.

</details>

## Community

<p align="center">
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-WinRust%20community-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord" height="42"></a>
</p>
<p align="center">Fragen, Hilfe, Ideen und Ihre Setups: chatten Sie mit anderen Benutzern und dem Entwickler, auf Englisch und Russisch.</p>

- **Bug gefunden oder Feature gewünscht?** [Issue eröffnen](https://github.com/HuhDept/WinRust/issues/new). Nennen Sie Ihre Windows-Version und welche Plugins installiert sind; wenn das Installationsprogramm beteiligt ist, hängen Sie das Ende von `%ProgramData%\plugin-launcher\install.log` an. Englisch oder Russisch sind beide willkommen.
- **Pull Requests sind willkommen.** Eine Korrektur oder ein Feature pro PR, gebaut und getestet (`cargo test --workspace`). Große PRs, die viele Änderungen mischen, sind schwer zu prüfen und werden geschlossen.
- **Übersetzungen** liegen im Code: die Makros `t!` / `tf!` in `common/`. Eine neue Sprache heißt, sie dort und bei jedem Text hinzuzufügen.

## Star-Verlauf

<p align="center">
  <a href="https://star-history.com/#HuhDept/WinRust&amp;Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date&amp;theme=dark">
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date">
      <img alt="Star-Verlauf-Diagramm für HuhDept/WinRust" src="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date" width="100%">
    </picture>
  </a>
</p>

## Mitwirkende

<p align="center">Danke an alle, die WinRust mitbauen.</p>
<p align="center">
  <a href="https://github.com/HuhDept/WinRust/graphs/contributors">
    <img src="https://contrib.rocks/image?repo=HuhDept/WinRust" alt="Mitwirkende von WinRust">
  </a>
</p>

## Für Entwickler

### Wie die Teile zusammenpassen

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

  subgraph tools["Apps und Werkzeuge"]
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

Jede Komponente ist in das eine Installationsprogramm eingebettet und wird in Abhängigkeitsreihenfolge installiert. Jedes Plugin speichert die Windows-Werte, die es ändert, damit die Deinstallation sie zurückzusetzen kann.

### Aufbau

```
src/            das Installationsprogramm (plugin-launcher.exe)
  main.rs         die Plugin-Tabelle PLUGINS: Name, Texte, Install/Uninstall-Paar, Symbol
  install/        was jedes Plugin ändert und wie es rückgängig gemacht wird (eine Datei pro Plugin)
  cli.rs, ui.rs   die Befehlszeile und das Fenster; beide rufen dieselben Installationsfunktionen auf
common/         winrust-common: Sprachumschaltung (t!/tf!: 14 Sprachen), UI-Stile und -Paletten, reg.exe-Ausgabeparser, NTFS-MFT-Leser
plugins/        Quellcode jedes Plugins, jeweils ein eigenes Crate
ReShell/        reshell (Desktop-Hotkeys, Sicherheitsnetz für topbar), wird mit topbar mitgeliefert
payload.txt     die in das Installationsprogramm eingebetteten exes und wohin der Build sie legt
payload/        diese exes nach dem Build (nicht in git)
scripts/        build, update, release
```
Alles ist ein Cargo-Workspace (eine `Cargo.lock`, jede exe in `target\release`). `plugins/rust-search` wird separat gebaut, weil es `panic = "unwind"` braucht (siehe `Cargo.toml`).

### Eine Sprache hinzufügen

`t!("русский", "english", ja: "日本語", pt: "português", zh: "中文", ko: "한국어", uk: "українська")` und `tf!(…)` geben jeden Text in der aktuellen Sprache zurück. Russisch und Englisch sind Pflicht; die anderen sind optional (`ja:`, `pt:`, `zh:`, `cs:`, `es:`, `de:`, `fr:`, `tr:`, `tw:`, `ko:`, `uk:`, `ar:`) und zeigen den englischen Text, wenn sie fehlen. Die Sprachen sind das Enum `Lang` in `common/src/i18n.rs`.

### Build

Braucht Windows x64, stabiles Rust (1.95+) mit der MSVC-Toolchain.
```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```
Ergebnis: `target\release\plugin-launcher.exe`, mit allen Plugins darin. Schließen Sie zuerst ein laufendes Installationsprogramm. Tests: `cargo test --workspace` (und `cargo test` in `plugins\rust-search`). Die CI macht dasselbe auf jedem Push für x64 und ARM64 (`.github/workflows/build.yml`).

| Skript | Was es tut |
|---|---|
| `build-all.ps1` | alles: Plugins → `payload\` → Installationsprogramm |
| `build-plugins.ps1` | nur Plugins → `payload\` (kein Neubau des Installationsprogramms) |
| `update-plugin.ps1 <plugin>` | ein installiertes Plugin neu bauen und installieren, ohne das Installationsprogramm neu zu bauen (fragt per UAC nach Admin) |
| `user-mode.ps1`, `dev-update.ps1` | Entwicklermodus: topbar, rust-explorer, rs-shell und reshell aus `%LOCALAPPDATA%` über dem Explorer laufen lassen, sie ohne Admin tauschen |
| `check.ps1` | Clippy und Tests aller drei Projekte; Hinweise für Coding-Agenten stehen in [AGENTS.md](AGENTS.md) |
| `bench.ps1` | der Such- und Task-Manager-Benchmark |
| `publish.ps1`, `release.ps1` | committen und pushen; GitHub-Release mit `WinRust.exe` |

### Befehlszeile

Aus einem Terminal **mit Administratorrechten**:
```
plugin-launcher list
plugin-launcher install <plugin>... --yes (ein oder mehrere Namen, oder `all` für die Standardkomponenten; ohne --yes werden nur Warnungen ausgegeben)
plugin-launcher install <plugin>...|all --dry-run --json
plugin-launcher update <plugin>|all        (neu installieren aus payload\ in einem cargo target\release-Build)
plugin-launcher uninstall <plugin>
plugin-launcher rollback --yes           (alles entfernen)
plugin-launcher try [minutes]            (die Leiste 15 min aus einem temporären Ordner, dann alles wie vorher)
plugin-launcher autoupdate               (eine Update-Prüfung jetzt: was die Aufgabe WinRust-update ausführt)
```

Vor dem Installieren führen Sie `plugin-launcher install rust-explorer topbar --dry-run --json` aus. Es gibt ein JSON-Objekt auf stdout aus mit einem Array `components`. Jeder Eintrag hat eine `order` (ab 1), einen `name` und eine `warning`. `topbar` steht zum Beispiel vor `rust-explorer`, auch wenn Sie es an zweiter Stelle nennen. Das ist die Reihenfolge, in der `install` die gewählten Komponenten betrachtet. Eine tatsächliche Installation überspringt bereits installierte Komponenten. Die Vorschau lässt Einstellungen und Dateien unberührt, einschließlich der Sprache des Installationsprogramms. Verwenden Sie beide Flags ohne `--yes` oder `--lang`.

Um `rust-explorer` in eine frische Sammelinstallation aufzunehmen, führen Sie `plugin-launcher install all rust-explorer --yes` aus. Wenn `topbar` bereits installiert ist, können Sie `rust-explorer` auch allein installieren.
Mehrere Plugins in einem Befehl werden in der Reihenfolge der Tabelle installiert (topbar vor rust-explorer); eines, das scheitert, hält die anderen nicht auf. Exit-Codes: 0 Erfolg, 1 Fehler (mindestens ein Plugin gescheitert), 2 falsche Argumente oder kein `--yes`. Ohne Argumente öffnet sich das Fenster. Installationsprotokoll: `%ProgramData%\plugin-launcher\install.log`.

### Kompatibilität mit dem nativen Desktop

Für Wallpaper-Engines und Desktop-Organizer, die den Desktop von Windows Explorer brauchen,
unterstützt das Overlay einen optionalen [nativen Desktop-Modus](docs/native-desktop.md).
Er behält die WinRust-Taskleiste und -Werkzeuge bei, während Windows Desktop-Symbole und -Menüs besitzt.

### Ein Plugin hinzufügen

1. Ein Crate in `plugins/<name>`, eingetragen in `members` der Wurzel-`Cargo.toml`.
2. Eine Zeile in `payload.txt`.
3. `src/install/<name>.rs` mit einem Install/Uninstall-Paar (und einer `mod`-Zeile in `src/install/mod.rs`). Speichern Sie die ursprünglichen Werte, bevor Sie etwas ändern, damit die Deinstallation sie zurückzusetzen kann.
4. Ein Eintrag in `PLUGINS` (`src/main.rs`). Das Fenster, seine Höhe und die Befehlszeile finden ihn von selbst.

## WinRust Store

WinRust hält keine Projektdaten vor: Jedes Projekt bringt seine eigene `winrust.toml`, Medien und Downloads mit, und WinRust führt nur einen Index genehmigter Projekte und Dateihashes. Genehmigungen sind an einen Commit plus einen SHA-256-Hash gebunden (Bilder inklusive). Die Installation erfolgt pro Benutzer, nie als Admin. Die vollständige Spezifikation steht in `docs/store.md` und ein Beispielmanifest in `docs/examples/winrust.toml`.

## Lizenz

Lizenziert unter [MIT](LICENSE-MIT) oder [Apache-2.0](LICENSE-APACHE) nach Ihrer Wahl.

---

<p align="center">
  <img src="assets/logo.svg" alt="" width="42"><br>
  <sub>Mit Rust gebaut · <a href="https://discord.gg/5H4r7kBsxP">Discord</a> · <a href="https://github.com/HuhDept/WinRust/issues/new">Bug melden</a> · Gib dem Repo einen Stern, wenn WinRust dir hilft</sub>
</p>
