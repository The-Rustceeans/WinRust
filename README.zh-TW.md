<p align="center"><img src="assets/logo.svg" alt="WinRust" width="120"></p>

<h1 align="center">WinRust</h1>

<p align="center"><b>讓 Windows 更精簡，告別臃腫。</b><br>以 Rust 重寫工作列、檔案總管、檔案搜尋與工作管理員：原生、輕巧又快速。</p>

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
  <a href="https://github.com/HuhDept/WinRust/releases/latest"><b>下載 WinRust.exe</b></a> ·
  <a href="#安裝">安裝</a> ·
  <a href="#裝了些什麼">包含內容</a> ·
  <a href="#基準測試">基準測試</a> ·
  <a href="#社群">社群</a> ·
  <a href="https://discord.gg/5H4r7kBsxP">Discord</a> ·
  <a href="CODE_SIGNING.md">程式碼簽署政策</a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">簡體中文</a> · <b>繁體中文（台灣）</b> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.it.md">Italiano</a></p>

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="正常主題下的 WinRust 桌面：藍橘色桌布上的 Rust Explorer 和設定，底部工作列顯示應用程式圖示、CPU 與記憶體" width="100%"></p>

> [!WARNING]
> **請先讀這裡。** WinRust 會關閉 Windows 搜尋、隱藏工作列，也可以停用檔案總管外殼。exe 沒有程式碼簽名，SmartScreen 會顯示警告。安裝程式會先嘗試建立還原點（僅在開啟「系統保護」時有效，且 24 小時內最多一個），建議先在備用電腦或虛擬機器中測試。
>
> 請只從 [GitHub Releases](https://github.com/HuhDept/WinRust/releases) 下載；`winrust.com` 與本專案無關。

<details>
<summary><b>目錄</b></summary>

- [為什麼選擇 WinRust](#為什麼選擇-winrust)
- [截圖](#截圖)
- [安裝](#安裝)
- [防毒軟體誤報](#防毒軟體誤報)
- [解除安裝](#解除安裝)
- [裝了些什麼](#裝了些什麼)
- [樣式](#樣式)
- [基準測試](#基準測試)
- [社群](#社群)
- [Star 趨勢](#star-趨勢)
- [貢獻者](#貢獻者)
- [開發者指南](#開發者指南)
- [授權條款](#授權條款)

</details>

## 為什麼選擇 WinRust

<p align="center"><b>185×</b> 搜尋提速 · <b>46 MB</b> 外殼記憶體 · <b>13</b> 種樣式 · <b>15</b> 種語言</p>

<table>
<tr>
<td width="33%" valign="top"><b>快速</b><br>開啟資料夾視窗只需 60 ms，而系統內建要 420 ms；搜尋整個 C: 磁碟機 C: 只需 45 ms（<a href="#基準測試">檢視測量</a>）。</td>
<td width="33%" valign="top"><b>輕量</b><br>整個外殼僅佔 46 MB 記憶體；explorer.exe 要佔 366 MB。</td>
<td width="33%" valign="top"><b>原生</b><br>小巧的 Win32 程式：不用 .NET，不用 Electron。</td>
</tr>
<tr>
<td width="33%" valign="top"><b>可逆</b><br>每項改動前都會儲存原值，解除安裝時自動還原。一個按鈕即可全部移除。</td>
<td width="33%" valign="top"><b>隨心定製</b><br>13 種樣式和已儲存外觀，包括 Liquid Glass 的 Oxid Dock（BETA）、任意配色、工作列可放在任一邊緣、支援 15 種語言。</td>
<td width="33%" valign="top"><b>一起參與</b><br>在 <a href="https://discord.gg/5H4r7kBsxP">Discord</a> 上用英文或俄文獲取幫助、交流想法和桌面設定。</td>
</tr>
</table>

## 截圖

<table>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/explorer.webp" alt="正常主題下的 Rust Explorer，顯示標籤頁、快速存取、磁碟和 WinRustDemo 資料夾"><br><sub><b>Rust Explorer</b> · 標籤頁、快速存取和整潔的專案資料夾</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/task-manager.webp" alt="正常主題下的 WinRust 工作管理員效能頁面，顯示 CPU 圖表、記憶體、磁碟、乙太網和 GPU"><br><sub><b>工作管理員</b> · 效能頁面：CPU、記憶體、磁碟、乙太網和 GPU</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/settings.webp" alt="WinRust 設定的顯示與系統總覽頁，包含側邊欄與顯示、聲音、電源和儲存、網路、Windows 更新與安全性卡片"><br><sub><b>設定</b> · 側邊欄與顯示和系統總覽</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/personalization.webp" alt="WinRust 設定的個人化頁面，顯示全部 13 種樣式的預覽"><br><sub><b>個人化</b> · 全部 13 種樣式、自訂顏色、語言</sub></td>
</tr>
</table>

## 安裝

1. 從[最新版本](https://github.com/HuhDept/WinRust/releases/latest)下載 `WinRust.exe`（Windows 10/11，x64）。
2. 以系統管理員身分執行它。
3. 選擇 **推薦**，再按一下 **安裝**：磁碟分析、相片檢視器和設定；不替換也不刪除 Windows 的任何東西。其他元件在 **自己選擇** 裡挑。分為四個區段：**外殼**（工作列和替換檔案總管）、**替換 Windows 程式**（搜尋、工作管理員、記事本、計算機等）、**不更改 Windows 的程式** 和 **Windows 清理**。勾選一開始與系統目前狀態一致：勾上想要的，取消勾選已安裝的元件即可移除。元件會按正確順序安裝；某個失敗或被跳過不會中斷其他元件，最後一頁列出每個元件的結果。

**先試用：** 尚未安裝任何元件時，第一頁有 **免安裝試用 15 分鐘**：工作列、開始功能表和快速設定從臨時資料夾執行，結束後關閉，Windows 工作列會還原。不會安裝任何東西。

<details>
<summary><b>更新、語言與更多安裝說明</b></summary>

Windows 搜尋是可選項：在精簡過的 Windows 上（例如已移除 Windows 搜尋服務的精簡版 LTSC 映像），這一步會被跳過並給出警告，而不是讓安裝失敗。

如果 UAC 要求的是**另一個管理員**的密碼，那麼依使用者儲存的設定（啟動項、排程工作、PowerShell 設定檔、搜尋權限）仍然寫到目前登入的使用者名稱下，而不是你輸入密碼的管理員帳戶。安裝程式判斷不出目前使用者時，會在改動任何東西之前停下。

**自動更新：** 首次安裝後，排程工作 `WinRust-update`（以 SYSTEM 執行，不彈 UAC）會在開機時及連線後每小時檢查最新版本（並在背景觸發 `rs-du` 的 30 天隔離區清理）。它下載新的 `WinRust.exe`（以及版本單獨附帶的程式），以專案金鑰簽署的清單逐一驗證檔案（遭竄改或未簽署的版本會被拒絕）；然後新的 `WinRust.exe` 會替換與其內建版本不同的已安裝程式。只替換已經安裝過的檔案。正在執行的程式會在下次啟動（重新登入或重新開機）時更新至新版本。日誌：`%ProgramData%\plugin-launcher\install.log`（`autoupdate:` 開頭的行）。若要停用，請在「工作排程器」裡停用 `WinRust-update` 任務；**全部移除**會刪除這個任務。

**最新合併組建：** 每次推送至 `main` 都會在 **Actions → `build`** 上傳 **`WinRust`**（x64）與 **`WinRust-arm64`** 產物，方便在正式版前測試已合併的修正。

**手動更新：** 從 releases 頁面下載新的 `WinRust.exe`，以系統管理員身分執行，選要更新或安裝的元件。更新時已安裝的 `rust-explorer` 預設保持勾選。你的設定和儲存下來的 Windows 原始設定值都會保留。

安裝程式開啟時是英文。右上角是語言下拉式選單（English、Русский、日本語、Português (Brasil)、簡體中文、Čeština、Español、Deutsch、Français、Türkçe、繁體中文（台灣）、한국어、Українська、العربية、Italiano（沒有譯文的文字顯示英文）），工作列的齒輪裡也有相同的清單（**工作列設定 → 語言**），rust-settings 的「個人化」頁裡同樣可以切換（**介面語言**）。目前選取的語言會儲存在 `%ProgramData%\WinRust\lang.txt`（`en`、`ru`、`ja`、`pt`、`zh`、`cs`、`es`、`de`、`fr`、`tr`、`zh-TW`、`ko`、`uk`、`ar`、`it`）：所有正在執行的 WinRust 程式都會在一秒內切換，無需重啟（視窗開啟時才產生的部分文字（例如功能表或欄標題），會在下次開啟時換成新語言）。

</details>

## 防毒軟體誤報

部分防毒軟體（卡巴斯基、ESET、VirusTotal 上的少數引擎）會標記 `WinRust.exe`，或刪除它解壓出的某個程式。這是啟發式判斷，並非已知惡意軟體的特徵碼。WinRust 在它們看來可疑，原因是：

- exe 還沒有程式碼簽名；
- 它把各個程式打包在一個檔案裡，安裝時再解壓；
- 它做了替換外殼必須做的事：透過排程工作在登入時啟動程式、監聽 Win 鍵快速鍵、停止檔案總管和 Windows 搜尋。

如何核對下載的檔案：

- `Get-FileHash WinRust.exe` 的結果應與同一版本 `manifest.txt` 中的雜湊一致（該檔案由專案金鑰簽名，自動更新也校驗它）；
- 全部原始碼都在本倉庫中，CI 會對每次推送進行建置和測試。

如果安裝程式提示某個檔案被刪除，那是防毒軟體所為：請從隔離區還原，並向廠商報告誤報（大多數廠商都有網頁表單）。

## 解除安裝

- 安裝程式視窗裡的**全部移除**會撤銷一切：Windows 搜尋、工作列、檔案總管和相關服務都會還原。
- 沒有安裝程式時（例如被防毒軟體刪除）：**設定 → 應用程式 → 已安裝的應用程式 → WinRust → 解除安裝**，效果與「移除 WinRust」相同。
- 一次卸一個外掛：`plugin-launcher uninstall <plugin>`（見[命令列](#命令列)）。
- **如果螢幕上的工作列或桌面沒了：** 按 Ctrl+Alt+Del → 工作管理員 → 執行新工作 → `explorer.exe`，然後執行安裝程式並按「全部移除」。

解除安裝時 `rust-explorer` 會還原安裝前儲存的服務啟動類型和 svchost 分組閾值。沒有這些備份的舊安裝會保留目前值，並給出一條警告。

## 裝了些什麼

<details>
<summary><b>rust-search</b> · 覆蓋全部 NTFS 磁碟機的檔案搜尋，Alt+Space</summary>
<br>

配合 topbar 時 Win+R 開啟它的「執行」模式：歷史記錄、資料夾補全（Tab）、Ctrl+Shift+Enter 以系統管理員身分執行。Win+S 和 Win+Q 也能開啟搜尋。檔案結果上方有即時結果：計算機（`2+2*2`，Enter 複製）、按名稱開啟 Windows 工具和設定、`kill <名稱>` 結束程式、你的模組裡的命令。**模組商店**固定在開始功能表頂部（或輸入 `mods`）：用 WinRust 模組語言寫的社群模組（快速鍵、搜尋命令、計時器、對視窗／電池／剪貼簿事件的回應、工作列小工具、文字擴充功能；在沙盒中執行，安裝前顯示所需權限），經審核並簽署的標有 **✓ 已稽核**（[製作自己的模組](mods/README.md)）。要把資料夾排除在結果之外，請在 `%APPDATA%\WinRust\search-exclude.txt` 中每行填寫一項：`D:\Builds`（該資料夾及其內容）、`W:`（整個磁碟機）或 `node_modules`（任意位置的同名檔案或資料夾）；下次搜尋即生效。要停止索引某個磁碟機，請在工作排程器（管理員）中停用對應的 `rs-search-<磁碟機代號>` 任務：重新安裝和更新會保持其停用狀態。搜尋檔案內容：`text:phrase *.rs C:\folder`（可省略副檔名和資料夾；預設會搜尋使用者設定資料夾）。讀取純文字、PDF 和 Office 文件，優先處理最近修改的檔案。沒有背景索引：首次搜尋需要讀取檔案，可能耗時幾分鐘（防毒軟體會在開啟時逐個掃描），之後只需幾秒鐘。記錄的內容儲存在 `%LOCALAPPDATA%\rs-search\content.bin`（幾十萬個檔案約佔幾百 MB）。

**對 Windows 的變更：** 關閉 Windows 搜尋服務、攔截 SearchHost.exe、隱藏工作列搜尋框

</details>

<details>
<summary><b>rtaskmgr-win32</b> · 工作管理員（按 Ctrl+Shift+Esc 開啟）</summary>
<br>

**對 Windows 的變更：** `taskmgr.exe` 被重定向到它（系統檔案本身不動）。同時安裝 **rs-du** 磁碟清理（30 天隔離區會由每小時更新工作在背景清理，未指定磁碟機代號的 `--restore` / `--purge` 會處理所有磁碟機）。設定中也可關閉結束多個處理程序或處理程序樹時的確認提示。**加速**頁裡有一批自願開啟、可逆的開關：遊戲／工作設定檔（停止背景服務、關閉啟動器或同步類應用程式，之後再把它們啟動回來；遊戲設定檔啟用期間，佔滿一個核心的背景程式會切換至效率模式）、清理記憶體備用快取（立即，或 topbar 執行時自動）、讓已最小化的程式保持安靜（topbar 執行時採用效率模式與較低的記憶體優先順序，還原視窗後立即全速）、攔截 Windows 開始功能表、小工具和「手機連線」的處理程序、用每週一次的 `winget upgrade` 代替第三方更新器、給建置快取和遊戲庫加 Defender 排除項、更快的 NTFS（不記錄最後存取時間、不用 8.3 短名）、封鎖廣告的 hosts 檔案、減少背景活動（商店應用程式不在背景執行、不在電腦間分享更新、啟動項不再延遲），以及關閉基於虛擬化的安全性和記憶體完整性（遊戲更快，核心防護變弱；會先詢問）。**啟動項**頁還會列出登入／啟動工作和第三方自啟動服務，並給出它們各自拖慢了最近幾次啟動多少（用 Windows 自己的啟動日誌）。**什麼在變慢**頁顯示驅動耗時（DPC/中斷）、沒有回應的視窗、慢磁碟和啟動耗時。解除安裝時會還原所有變更

</details>

<details>
<summary><b>topbar</b> · Windows 11 風格的工作列：視窗、時鐘、音量及各種選單</summary>
<br>

沒有檔案總管時也會顯示通知；可隱藏搜尋、任務檢視和齒輪按鈕，另有寬搜尋框、文字大小設定和觸控鍵盤按鈕。新選項：圖示置中；每個顯示器的工作列只顯示該螢幕上的視窗；多個視窗按一下即可顯示預覽；PrtSc 擷取畫面區域；可停用 Alt+Tab 的滑鼠停留選取功能及商店橫幅。按一下通知可檢視全文，網路清單中有 VPN 按鈕。v0.8.7 起：拖曳視窗時預覽貼齊位置；沒有 Explorer 時也能用 Win+方向鍵；從任務檢視按鈕切換虛擬桌面；應用程式的跳躍清單；將檔案拖到應用程式按鈕上即可用該應用程式開啟；快速設定中的 VPN 磁貼和音量混音程式；按一下靈動島日期開啟日曆；鎖定、睡眠或關機前先確認；可選的資源回收筒按鈕和 GPU 小工具；通知區域圖示大小和間距。Win+Shift+S 開啟工具列：以截圖或影片方式擷取區域、視窗或全螢幕；Win+Shift+R 開始和結束錄製（含電腦音訊的 MP4，可另外加入麥克風，儲存在 `Videos\Screen Recordings`）。

**對 Windows 的變更：** 隱藏 Windows 系統工作列。同時安裝 **reshell**（快速鍵：Win+Ctrl+1/2/3 和 Win+` 切換桌面（Win+1..9 開啟工作列上的應用程式按鈕）、Win+D 顯示桌面、Win+I 開啟設定、Win+E 開啟檔案管理員；工作列停止回應時，它會協助重新顯示 Windows 工作列）、**rs-du**，以及 PowerShell 設定檔中的一段設定（`zoxide`、`grep`=rg、`ll`=eza、`cat`=bat；未安裝時不執行任何動作）。同時安裝 **rust-settings** 時，**工作列設定** 會開啟 WinRust 設定中的 **Topbar** 頁面（8 卡片配置、即時預覽、原生工作列選單編輯器，以及時鐘與音量圖示顯示開關）。未安裝 **rust-settings** 時，齒輪（或工作列右鍵選單中的**工作列設定**）會開啟獨立設定視窗，左側為分類：主題與色彩（樣式、工作列與 WinRust 視窗的自訂色彩、工作列不透明度）、已儲存的外觀（儲存並切換自訂外觀）、位置與大小（底部／頂部／左側／右側、自動隱藏，以及工作列、圖示和文字的大小）、工作列按鈕（置中或如 Windows 10 般靠左、將開始按鈕放在最左側、選擇要顯示的按鈕）、視窗與通知（貼齊、平鋪、多螢幕工作列、Alt+Tab）、語言和重設；變更會立即生效，也可以用鍵盤操作（方向鍵、Enter、Tab、Esc）。應用程式按鈕可拖曳調整順序。另外：開始功能表會依其中的資料夾將應用程式分組（已釘選的應用程式在上方，其餘仍會列出）；啟用寬搜尋框後可直接輸入，結果會在其上方開啟；內建 CPU 和記憶體小工具；每個外接顯示器的工作列可以顯示各自選定的通知區域圖示；拖曳視窗時按一下滑鼠中鍵可將視窗移到下一個顯示器。也會安裝 [View Bar Spotify](plugins/view-bar-spotify/README.md)，在工作列上顯示正在播放的歌曲（`viewbar` 開啟，`viewbar off` 關閉）。

</details>

<details>
<summary><b>rust-explorer</b> · 帶標籤頁的檔案管理員和桌面</summary>
<br>

左側窗格包含資源回收筒、WSL 和 OneDrive；可在終端機或 VS Code 中開啟；可選所有資料夾使用同一視窗；支援與手機互傳檔案。 F11 全螢幕、Ctrl+Y 重做、背景刪除到資源回收筒、`\\server` 共享清單、釘選網路資料夾、儲存與還原桌面圖示版面配置、滑鼠右鍵拖曳選單（拖至資源回收筒或可執行檔時會顯示確認），以及鎖定磁碟機的 BitLocker 解鎖提示。

**對 Windows 的變更：** 資料夾和磁碟機在它裡面開啟；**檔案總管不再是外殼**（topbar 出問題時它會自己回來）。全新安裝時，會在能備份原值的前提下調整 InventorySvc 和 DoSvc 的啟動設定，以及 svchost 分組閾值。它內建的複製引擎（SSD 上同時複製多個檔案、大檔案用無緩衝方式、進度顯示在狀態行）和右鍵選單的**壓縮為 ZIP**（用滿所有核心）/ **解壓到這裡**（ZIP 和 7z），都是我們自己的 ZIP 引擎；`.zip` 像資料夾一樣開啟（瀏覽、往外複製、直接開啟裡面的檔案）。其他程式裡的「在資料夾中顯示」會選中該檔案（對於常見資料夾：下載、文件、桌面、圖片、音樂、影片以及已釘選的資料夾，即使沒有開啟視窗也可以）；滑鼠上的「上一頁／下一頁」按鈕也可使用；在桌面空白處按一下滑鼠右鍵可以隱藏桌面圖示、調整圖示和文字的大小，或開啟顯示設定和個人化；桌面和資料夾的選單還能在該資料夾以系統管理員身分開啟命令提示字元或 PowerShell；手機和相機會顯示在「可攜式裝置」下（可瀏覽並開啟檔案）。需要 topbar

</details>

<details>
<summary><b>rust-explorer-app</b> · 僅 rust-explorer 檔案管理員，與常規 Windows 工作列一起使用（開始功能表中的「WinRust Explorer」）；不需要 topbar</summary>
<br>

位於「自己選擇」的「不更改 Windows 的程式」部分

**對 Windows 的變更：** 除檔案和捷徑外不做任何更改

</details>

<details>
<summary><b>wiztree</b> · 磁碟空間使用量圖（開始功能表中的「WinRust Disk」）</summary>
<br>

**對 Windows 的變更：** 除了一個檔案和一個捷徑，什麼都不改

</details>

<details>
<summary><b>photoview</b> · 快速相片檢視器</summary>
<br>

**對 Windows 的變更：** 把它加到「開啟方式」裡（不會成為預設程式）

</details>

<details>
<summary><b>wintools</b> · 內建的記事本、計算機、登錄檔編輯器、事件檢視器、裝置管理員、磁碟管理、播放器和通知快顯視窗</summary>
<br>

只能格式化、調整大小和刪除非系統磁碟區；只顯示 WinRust 自己的通知

**對 Windows 的變更：** 跟隨所選的 WinRust 樣式。透過 IFEO 替換記事本、計算機、regedit、事件檢視器、裝置管理員、磁碟管理和 Windows Media Player；解除安裝後還原

</details>

<details>
<summary><b>rust-settings</b> · 以 Rust 撰寫的設定工具</summary>
<br>

以 Rust 撰寫的設定工具：顯示（解析度、更新頻率）、聲音（音量）、電源計畫和磁碟機空間、依應用程式調整音量並選擇裝置、夜間模式、**Topbar** 設定（安裝 `topbar` 時）、拖曳排列顯示器、網路介面卡、各介面卡上的 Wi-Fi（密碼或 802.1X）、VPN 和代理伺服器、行動熱點（名稱、密碼）、藍牙、應用程式、Windows 更新、磁碟清理、主題、快速鍵概覽、關於。**右鍵選單** 頁面可以關閉各程式新增到右鍵選單的專案（可還原，檔案管理員重啟後生效）。藍牙檔案傳輸、各網路介面卡的收發流量、程式的大小和安裝日期。**安全**頁面顯示防毒軟體與防火牆狀態，可執行快速、完整或資料夾掃描、更新病毒定義，並顯示近期偵測紀錄以及 SmartScreen、記憶體完整性、安全開機和 TPM 的狀態；關閉保護會開啟 Windows 內建的視窗。 **動態桌布：**“個人化”頁面列出你在 Wallpaper Engine 訂閱的影片桌布，並在桌面圖示後方播放（可按顯示器分別設定，支援音量、速度、填充或適應、遊戲和全螢幕時暫停）；不支援場景和網頁桌布。也可以新增自己的影片（**「新增影片…」**）。

**WinRust 風格終端機：**「個人化」中的開關讓 Windows 終端機裡的 cmd 和 PowerShell 套用目前風格的色彩，開啟 cmd 時顯示標誌與系統資訊（透過 AutoRun 值，關閉開關即移除）。

**對 Windows 的變更：** 除了一個檔案和一個捷徑，什麼都不改。Win+I 和工作列上的選單會開啟這個視窗而不是 Windows 設定（只有少數罕見頁面仍然開啟系統內建的）

</details>

<details>
<summary><b>rust-shortcuts</b> · 快速鍵設定（開始功能表中的「WinRust Shortcuts」）</summary>
<br>

快速鍵設定（開始功能表中的「WinRust Shortcuts」）：統一檢視與調整登錄檔中 6 個 WinRust 工具（`rust-search`、`topbar`、`rust-explorer`、`rtaskmgr-win32`、`photoview`、`wiztree`）的全域快速鍵和視窗內快速鍵，支援按鍵錄製、衝突檢測、即時套用變更與一鍵還原預設。刻意不包含在 `%APPDATA%\WinRust\shortcuts.txt` 中的內容：標準 Windows/對話方塊/系統外殼快速鍵（`Ctrl+C`/`X`/`V`/`A`、`Esc`、`Shift+Delete`、`Alt+Tab`、`Win+1..9` 等）、`wintools`、`rust-settings` 以及 `rust-search` 模組快速鍵。

**對 Windows 的變更：** 除了一個檔案、一個捷徑和 `%APPDATA%\WinRust\shortcuts.txt`，什麼都不改。

</details>

<details>
<summary><b>debloat</b> · 關閉遙測、診斷、Copilot、Recall、開始功能表廣告及背景執行的 Edge</summary>
<br>

**對 Windows 的變更：** 服務和登錄檔策略；舊值會被儲存，解除安裝時還原。**僅命令列：** `install debloat --yes`

</details>

<details>
<summary><b>purge</b> · 像 Tiny11 一樣移除預先安裝的軟體與不需要的元件 · <b>不可逆，不可還原</b></summary>
<br>

像 Tiny11 一樣移除預先安裝的軟體與不需要的元件：Clipchamp、新聞、天氣、Xbox 覆蓋層、Cortana、小工具、Skype 等等，外加遙測任務

**對 Windows 的變更：** **不可逆，不可還原。** 應用程式會對所有使用者和映像一併移除；應用程式商店、設定、開始功能表和執行階段保留。先執行 `purge.exe`：它只會列出清單。**僅命令列：** `install purge --yes`（OneDrive、Edge 以及 Outlook、Teams 等常用應用程式：`purge.exe --apply --onedrive --edge --all`）

</details>

在 WinRust 桌面的空白處按一下滑鼠右鍵並啟用**圖示選單使用 WinRust 主題**，即可讓圖示右鍵選單的最上層選單與目前外觀一致。該選項預設關閉，下次開啟選單時生效。Shell 命令和擴充功能子選單保留原生行為；自繪選單項的擴充套件仍會自行繪製。

除 `purge` 外，每一處改動都是可逆的：解除安裝會還原原始設定值。

## 樣式

工作列左端的齒輪可開啟**工作列設定**；在**主題**頁選取樣式後，會立即套用至工作列、檔案管理員（rust-explorer）和搜尋視窗（Alt+Space）：

<table>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/normal.webp" alt="正常"><br><b>正常</b><br><sub>Windows 11 藍色調，工作列位於底部</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/terminal.webp" alt="終端"><br><b>終端</b><br><sub>黑底綠字、Consolas 字型、直角邊框</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/dock.webp" alt="浮動 Dock"><br><b>浮動 Dock</b><br><sub>置中的膠囊形浮動 Dock；最大化視窗會填滿整個螢幕；浮動 Dock 會移到視窗上方，再回到螢幕下緣</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/tiling.webp" alt="平鋪"><br><b>平鋪</b><br><sub>頂部一條細欄，琥珀色點綴，圓角同「正常」；「平鋪視窗」把開啟的視窗並排放好</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/road.webp" alt="白色道路"><br><b>白色道路</b><br><sub>淺象牙色配金色：工作列、面板和 rust-settings 背後是淡淡的多邊形三角形，有些用金色勾邊</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/ruby.webp" alt="紅寶石"><br><b>紅寶石</b><br><sub>深石榴紅配明亮的紅寶石色點綴：平滑的上下漸變，帶一層柔和光澤，顯示在工作列和面板背後</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win98.webp" alt="Windows 98"><br><b>Windows 98</b> (BETA)<br><sub>經典灰色配藏青色點綴，直角，Tahoma。工作列和檔案總管帶 3D 斜面邊框</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win7.webp" alt="Windows 7"><br><b>Windows 7</b><br><sub>類 Aero 毛玻璃藍配白色文字</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-light.webp" alt="Windows 11 淺色"><br><b>Windows 11 淺色</b><br><sub>Windows 11 的淺灰配藍色強調色</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-dark.webp" alt="Windows 11 深色"><br><b>Windows 11 深色</b><br><sub>Windows 11 的深灰配淺藍強調色</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/oxid.webp" alt="Oxid"><br><b>Oxid</b> (BETA; <a href="https://github.com/bloodyhill">@bloodyhill</a>)<br><sub>在 GPU 上渲染的 Liquid Glass Dock 與面板；玻璃效果可關閉</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/sakura.webp" alt="櫻花"><br><b>櫻花</b><br><sub>淡粉色，由粉紅到淡紫的柔和漸層</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/lagoon.webp" alt="潟湖"><br><b>潟湖</b><br><sub>深青色，由綠到藍的漸層</sub></td>
</tr>
</table>

<details>
<summary><b>已儲存外觀、主題檔案與預覽透明度</b></summary>

設定視窗還能設定工作列的位置（底部、頂部、左側或右側：側欄只顯示圖示，面板在旁邊彈出）、圖示大小和自動隱藏。按 Win+Alt+T 可平鋪開啟的視窗。

所選外觀會儲存在 `%ProgramData%\WinRust\style.txt`。

若要使用青綠色浮動 Dock，請將 [Mist Teal](assets/themes/mist-teal.txt) 中的兩行加入 `%ProgramData%\WinRust\themes.txt`（UTF-8），然後開啟**工作列設定 → 已儲存的外觀**並選擇 **Mist Teal Light** 或 **Mist Teal Dark**。

[Resource colors](assets/themes/resource-colors.txt) 另有十種外觀，加入方式相同：**Resource Blue**、**Purple**、**Green**、**Amber** 和 **Red**，各有 Light 與 Dark。電腦的每種資源各有一種顏色：CPU、記憶體、磁碟、網路和 GPU。它們會套用到工作列、檔案管理員、搜尋，以及記事本和小算盤等工具；工作管理員保留自己的顏色。若要製作自己的外觀，請複製一行並更改名稱和 `RRGGBB` 值。

讓外觀跟隨 Windows：**工作列設定 → 已儲存的外觀 → 跟隨 Windows**，分別為淺色（**Light**）和深色（**Dark**）選擇一個已儲存的外觀。WinRust 跟隨 Windows 的**應用程式**模式；選擇**使用固定外觀**或直接切換主題會退出自動切換。

可選檔案 `%ProgramData%\WinRust\windows-looks.txt` 每行寫入 `light=<外觀名>` 和 `dark=<外觀名>`。配對不完整或外觀被刪除時會保持固定外觀。

在**工作列設定**的透明度部分開啟**視窗預覽使用透明背景**，Alt+Tab 和工作列視窗預覽的外緣會透出後面的內容，卡片、標題和即時縮圖仍保持實色。該選項預設關閉，獨立於**工作列不透明度**。

</details>

## 基準測試

在一部電腦上的單次測量（Windows 11 IoT Enterprise 10.0.26300、RTX 4060 Laptop、NTFS）。把它們視為量級估算，而不是實驗室資料。

<p align="center"><img src="docs/screenshots/benchmark.zh.webp" alt="WinRust 基準測試圖表：檔案搜尋快 185×、ZIP 壓縮快 64×、外殼記憶體少 8×、資料夾視窗快 7×" width="100%"></p>

| 專案 | Windows | WinRust | 差距 |
|---|---:|---:|---:|
| 搜尋整個 C: 磁碟機 C:（`dir /s` 相比 rust-search） | 8,340 ms | 45 ms | **185×** |
| 開啟資料夾視窗 | 420 ms | 60 ms | **7×** |
| 外殼記憶體（四個處理程序相比 explorer.exe） | 366 MB | 46 MB | **8×** |
| 把 5,000 個檔案壓縮成 ZIP | 48.4 s | 0.75 s | **64×** |

一句話：**在大小/速度測試中快或小 61–99%，在閒置 CPU 和複製單個大檔案上與 Explorer 持平。**

<details>
<summary><b>完整基準資料、說明與背景負載</b></summary>

| 專案 | Windows | WinRust | 差別 |
|---|---|---|---|
| 檔案搜尋（rust-search 搜遍整個 C: vs `dir /s` 搜一個資料夾） | 8,340 ms | 45 ms | **185×** · 快 99.5% |
| 同上 vs `Get-ChildItem -Recurse` | 16,200 – 28,600 ms | 45 ms | **360–636×** · 快 99.7–99.8% |
| 開啟一個資料夾視窗（rust-explorer，5 次的中位數） | 420 ms | 60 ms | **7×** · 快 86% |
| 外殼記憶體（topbar + rust-explorer + rs-shell + reshell vs explorer.exe） | 366 MB | 46 MB | **8×** · 少 87% |
| 同上，再加上搜尋索引（53 MB） | 366 MB | 99 MB | **3.7×** · 少 73% |
| 檔案管理員二進位檔大小（目前內含 ZIP 和 7z） | 3,280 KB | 1,284 KB | **2.6×** · 小 61% |
| 工作管理員二進位檔大小 | 5,791 KB | 1,186 KB | **4.9×** · 小 80% |
| 工作列的閒置 CPU（最佳化後的 topbar，單核百分比） | 0.00–0.10%（explorer） | 0.05–0.10% | 與檔案總管相當 |
| 複製 5,000 個小檔案，約 160 MB（rust-explorer：IFileOperation，即檔案總管的引擎，vs 它內建的複製引擎） | 16.3 s | 2.3 s | **7×** · 快 86% |
| 複製一個 1 GB 的檔案（同上） | 0.58 s | 0.60 s | 持平 |
| 把同樣的 5,000 個檔案壓縮成 ZIP（`Compress-Archive` vs rust-explorer 的壓縮為 ZIP） | 48.4 s | 0.75 s | **64×** · 快 98% |

一句話：**在大小／速度測試中，WinRust 速度快 61–99% 或體積小 61–80%；閒置 CPU 和單一大型檔案複製則與檔案總管相近。** 注意事項：rust-search 查詢已建立的 MFT 索引（因此多用 53 MB 記憶體），`dir` 和 PowerShell 則從頭走訪磁碟；測試時 explorer.exe 仍在執行且開著視窗，因此記憶體效益略被高估；測試沒有比較 Windows Search 或系統內建工作管理員。檔案複製和 ZIP 測試（`cargo test -p rust-explorer --release bench -- --ignored`）各跑一次，使用剛寫入的資料，兩邊都從記憶體快取讀取；我們的 ZIP 稍大（0.9 MB，系統工具為 0.7 MB），因為每個檔案都由不同核心各自壓縮。

### 背景負載

同一台電腦上，v0.5.7 改為事件驅動前後，各常駐程式在閒置桌面 60 秒內使用的 CPU 時間（處理程序的 `TotalProcessorTime`）、私有記憶體和開啟的控制代碼。「改版前」是事件驅動重構前安裝的版本。

| 程式 | 改版前閒置 CPU | 改版後閒置 CPU | 改版前私有記憶體 | 改版後私有記憶體 | 改版前控制代碼 | 改版後控制代碼 |
|---|---|---|---|---|---:|---:|
| topbar | 6.3 ms/s（單核心的 0.63%） | 0.5 ms/s（0.05%） | 9.2 MB | 7.7 MB | 459 | 426 |
| rs-launcher（Alt+Space，隱藏中） | 6.3 ms/s（0.63%） | 0 | 12.7 MB | 1.4 MB | 800 | 110 |
| rs-shell | 2.1 ms/s（0.21%） | 0 | 1.2 MB | 1.3 MB | 95 | 102 |
| rs（搜尋索引服務） | 0 | 0.26 ms/s | 59.6 MB | 56.7 MB | 70 | 70 |

改動內容：工作列改為依視窗事件更新，而不是每秒列舉視窗兩次；背景只繪製一次，不再每個畫面影格重繪；rs-launcher 不再每 2 秒更新整份處理程序清單；rs-shell 停止啟動 reg.exe 和擷取處理程序快照。上方表格中的閒置 CPU 資料是在這次改版之前用另一種方式測得。

</details>

## 社群

<p align="center">
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-WinRust%20community-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord" height="42"></a>
</p>
<p align="center">問題、想法或桌面設定：在 Discord 上用英文或俄文與其他使用者及開發者交流。</p>

## Star 趨勢

<p align="center">
  <a href="https://star-history.com/#HuhDept/WinRust&amp;Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date&amp;theme=dark">
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date">
      <img alt="HuhDept/WinRust 的 Star 趨勢圖表" src="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date" width="100%">
    </picture>
  </a>
</p>

## 貢獻者

<p align="center">感謝每一位參與建設 WinRust 的人。</p>
<p align="center">
  <a href="https://github.com/HuhDept/WinRust/graphs/contributors">
    <img src="https://contrib.rocks/image?repo=HuhDept/WinRust" alt="WinRust 貢獻者">
  </a>
</p>

## 開發者指南

### 各部分如何協作

```mermaid
flowchart LR
  installer["WinRust.exe<br/>plugin-launcher"]

  subgraph shell["外殼"]
    topbar["topbar"]
    reshell["ReShell"]
    explorer["rust-explorer"]
    rsshell["rs-shell"]
    search["rust-search"]
    launcher["rs-launcher"]
    oxid["oxid-settings"]
    spotify["view-bar-spotify"]
  end

  subgraph tools["應用程式與工具"]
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

所有元件都內嵌在同一個安裝程式中，並按依賴順序安裝。每個外掛都會儲存它修改過的 Windows 原始設定值，解除安裝時可以完整還原。

### 目錄結構

```
src/            安裝程式（plugin-launcher.exe）
  main.rs         外掛清單 PLUGINS：名稱、文案、安裝/解除安裝函式對、圖示
  install/        每個外掛改了什麼、怎麼撤銷（一個外掛一個檔案）
  cli.rs, ui.rs   命令列與視窗；兩者呼叫同一批安裝函式
common/         winrust-common：語言切換（t!/tf!: 15 種語言）、UI 樣式和配色、reg.exe 輸出解析、NTFS MFT 讀取
plugins/        所有外掛的原始碼，每個都是獨立的 crate
ReShell/        reshell（桌面快速鍵、topbar 的安全網），隨 topbar 一起裝
payload.txt     內嵌進安裝程式的 exe，以及建置產物放哪裡
payload/        建置出來的那些 exe（不在 git 裡）
scripts/        建置、更新、釋出
```
全部是一個 cargo workspace（一份 `Cargo.lock`，所有 exe 都在 `target\release`）。`plugins/rust-search` 單獨建置，因為它需要 `panic = "unwind"`（見 `Cargo.toml`）。

### 新增一種語言

`t!("русский", "english", ja: "日本語", pt: "português", zh: "中文", ko: "한국어", uk: "українська")` 和 `tf!(…)` 會傳回目前語言的文字。俄文和英文必填，其餘可選（`ja:`, `pt:`, `zh:`, `cs:`, `es:`, `de:`, `fr:`, `tr:`, `tw:`, `ko:`, `uk:`, `it:`），預設時顯示英文。語言清單就是 `common/src/i18n.rs` 裡的 `Lang`。

### 建置

需要 Windows x64、Rust stable（1.95+）和 MSVC 工具鏈。
```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```
產物：`target\release\plugin-launcher.exe`，所有外掛都在裡面。先關掉正在執行的安裝程式。測試：`cargo test --workspace`（以及在 `plugins\rust-search` 裡跑 `cargo test`）。CI 在每次推送時會為 x64 與 ARM64 執行同樣的步驟（`.github/workflows/build.yml`）。

| 指令碼 | 做什麼 |
|---|---|
| `build-all.ps1` | 完整建置：外掛 → `payload\` → 安裝程式 |
| `build-plugins.ps1` | 只建置外掛 → `payload\`（不重新建置安裝程式） |
| `update-plugin.ps1 <plugin>` | 不重新建置安裝程式，直接重編譯並重新安裝某個已安裝的外掛（會透過 UAC 請求管理員） |
| `user-mode.ps1`、`dev-update.ps1` | 開發者模式：從 `%LOCALAPPDATA%` 在檔案總管之上執行 topbar、rust-explorer、rs-shell 和 reshell，不用管理員就能替換它們 |
| `check.ps1` | 三個專案的 clippy 和測試；給程式設計代理的說明見 [AGENTS.md](AGENTS.md) |
| `bench.ps1` | 搜尋和工作管理員的基準測試 |
| `publish.ps1`、`release.ps1` | 提交併推送；帶 `WinRust.exe` 的 GitHub 釋出 |

### 命令列

在**有管理員權限**的終端機中：
```
plugin-launcher list
plugin-launcher install <plugin>... --yes (一個或多個名字，或者 `all` 表示預設元件；不帶 --yes 時只輸出警告)
plugin-launcher update <plugin>|all        (在 cargo target\release 建置中從 payload\ 重新安裝)
plugin-launcher uninstall <plugin>
plugin-launcher rollback --yes           (全部移除)
plugin-launcher try [分鐘]               (從臨時資料夾試用工作列 15 分鐘，之後一切還原原樣)
plugin-launcher autoupdate               (立刻檢查一次更新：WinRust-update 任務跑的就是它)
```

只預覽安裝內容而不做任何更改：`plugin-launcher install <plugin>...|all --dry-run --json`。

要在全新安裝裡帶上 `rust-explorer`，執行 `plugin-launcher install all rust-explorer --yes`。如果 `topbar` 已經裝好，也可以個別安裝 `rust-explorer`。
單一命令中的多個外掛按外掛清單的順序安裝（topbar 在 rust-explorer 之前）；某個失敗不會中斷其餘的。結束代碼：0 成功，1 出錯（至少一個外掛失敗），2 引數不對或缺少 `--yes`。未指定引數時開啟視窗。安裝日誌：`%ProgramData%\plugin-launcher\install.log`。

### 原生桌面相容

對於需要 Windows 檔案總管桌面的桌布引擎和桌面整理工具，覆蓋層提供可選的 [原生桌面模式](docs/native-desktop.md)。它會保留 WinRust 工作列和工具，同時由 Windows 管理桌面圖示與選單。

### 新增外掛

1. 在 `plugins/<name>` 建一個 crate，並加到根 `Cargo.toml` 的 `members` 裡。
2. 在 `payload.txt` 中加入一行。
3. 寫 `src/install/<name>.rs`，裡面一對安裝/解除安裝函式（並在 `src/install/mod.rs` 中加入 `mod` 行）。改動任何東西之前先儲存原值，這樣解除安裝才能還原。
4. 在 `PLUGINS`（`src/main.rs`）中加入一條。視窗、它的高度和命令列會自己帶上它。

## WinRust Store

WinRust 不會保留專案資料：每個專案都會附上自己的 `winrust.toml`、媒體檔案和下載項目；WinRust 只保留已核准專案的索引與檔案雜湊值。核准資料會綁定至特定 commit 和 SHA-256 雜湊（也包含圖片）。安裝僅套用到目前使用者，不需要系統管理員權限。完整規格請參閱 [`docs/store.md`](docs/store.md)，範例 manifest 請參閱 [`docs/examples/winrust.toml`](docs/examples/winrust.toml)。

## 授權條款

可任選其一：[MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE)。

---

<p align="center">
  <img src="assets/logo.svg" alt="" width="42"><br>
  <sub>用 Rust 打造 · <a href="https://discord.gg/5H4r7kBsxP">Discord</a> · <a href="https://github.com/HuhDept/WinRust/issues/new">回報問題</a> · 如果 WinRust 對你有幫助，歡迎給我們一顆 Star</sub>
</p>
