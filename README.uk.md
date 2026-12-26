<p align="center"><img src="assets/logo.svg" alt="WinRust" width="120"></p>

<h1 align="center">WinRust</h1>

<p align="center"><b>Ваша Windows без зайвого.</b><br>Панель завдань, Провідник, пошук файлів і Диспетчер завдань, переписані на Rust: нативно, компактно та швидко.</p>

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
  <a href="https://github.com/HuhDept/WinRust/releases/latest"><b>Завантажити WinRust.exe</b></a> ·
  <a href="#встановлення">Встановлення</a> ·
  <a href="#що-встановлюється">Що всередині</a> ·
  <a href="#бенчмарк">Бенчмарк</a> ·
  <a href="#спільнота">Спільнота</a> ·
  <a href="https://discord.gg/5H4r7kBsxP">Discord</a> ·
  <a href="CODE_SIGNING.md">Code signing policy</a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <b>Українська</b> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.tr.md">Türkçe</a></p>

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Робочий стіл WinRust у стилі «Звичайний»: Rust Explorer і Параметри на синьо-помаранчевих шпалерах, унизу панель зі значками програм, завантаженням ЦП і пам'яті" width="100%"></p>

> [!WARNING]
> **Спочатку прочитайте це.** WinRust вимикає пошук Windows, приховує панель завдань і може вимкнути Провідник як оболонку. Виконуваний файл не підписано, тому SmartScreen покаже попередження. Перед встановленням інсталятор намагається створити точку відновлення (Windows робить її лише за увімкненого захисту системи й не частіше одного разу на добу), тож спершу спробуйте на запасній машині або у віртуальній машині.
>
> Завантажуйте лише з [GitHub Releases](https://github.com/HuhDept/WinRust/releases); `winrust.com` — не наш сайт.

> [!IMPORTANT]
> **Повідомлення щодо навчання ШІ.** Ми не дозволяємо Anthropic навчатися на WinRust або на будь-чому, що ми створюємо. Це стосується коду, документації, issues, pull requests і коментарів. Повну заяву читайте в [ANTHROPIC-AI-TRAINING-REFUSAL.md](ANTHROPIC-AI-TRAINING-REFUSAL.md).

<details>
<summary><b>Зміст</b></summary>

- [Чому WinRust](#чому-winrust)
- [Як це виглядає](#як-це-виглядає)
- [Встановлення](#встановлення)
- [Попередження антивірусів](#попередження-антивірусів)
- [Видалення](#видалення)
- [Що встановлюється](#що-встановлюється)
- [Стилі](#стилі)
- [Бенчмарк](#бенчмарк)
- [Спільнота](#спільнота)
- [Історія зірок](#історія-зірок)
- [Учасники](#учасники)
- [Для розробників](#для-розробників)
- [Ліцензія](#ліцензія)

</details>

## Чому WinRust

<p align="center"><b>185×</b> швидший пошук · <b>46 МБ</b> пам'яті оболонки · <b>13</b> стилів · <b>14</b> мов</p>

<table>
<tr>
<td width="33%" valign="top"><b>Швидкий</b><br>Вікно теки відкривається за 60 мс замість 420 мс; пошук по всьому диску C: триває 45 мс (<a href="#бенчмарк">вимірювання</a>).</td>
<td width="33%" valign="top"><b>Легкий</b><br>Уся оболонка споживає 46 МБ пам'яті; explorer.exe брав 366 МБ.</td>
<td width="33%" valign="top"><b>Нативний</b><br>Невеликі Win32-програми: без .NET і без Electron.</td>
</tr>
<tr>
<td width="33%" valign="top"><b>Оборотний</b><br>Кожне значення зберігається перед зміною і повертається під час видалення. Одна кнопка прибирає все.</td>
<td width="33%" valign="top"><b>Ваш</b><br>Тринадцять стилів і збережені образи, включно з доком Liquid Glass Oxid (BETA), будь-який колір, панель біля будь-якого краю, 14 мов.</td>
<td width="33%" valign="top"><b>Разом</b><br>Допомога, ідеї та конфігурації англійською та російською в <a href="https://discord.gg/5H4r7kBsxP">Discord</a>.</td>
</tr>
</table>

## Як це виглядає

<table>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/explorer.webp" alt="Rust Explorer у темі «Звичайний»: вкладки, швидкий доступ, диски й тека WinRustDemo"><br><sub><b>Rust Explorer</b> · Вкладки, швидкий доступ і охайна тека проєкту</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/task-manager.webp" alt="Сторінка продуктивності Диспетчера завдань WinRust із графіками ЦП, пам'яті, дисків, Ethernet і ГП у темі «Звичайний»"><br><sub><b>Диспетчер завдань</b> · Сторінка продуктивності: ЦП, пам'ять, диски, Ethernet і ГП</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/settings.webp" alt="Огляд «Дисплей і система» у Параметрах WinRust із бічною панеллю та картками дисплея, звуку, живлення, мережі, оновлень і безпеки"><br><sub><b>Параметри</b> · Бічна панель і огляд «Дисплей і система»</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/personalization.webp" alt="Сторінка «Персоналізація» в Параметрах WinRust із мініатюрами всіх 13 стилів"><br><sub><b>Персоналізація</b> · Усі 13 стилів, власні кольори, мова</sub></td>
</tr>
</table>

## Встановлення

1. Завантажте `WinRust.exe` з [останнього релізу](https://github.com/HuhDept/WinRust/releases/latest) (Windows 10/11, x64).
2. Запустіть від імені адміністратора.
3. Вікно встановлювача це маленький робочий стіл: кожне вікно на ньому і панель завдань це компонент. Клацніть потрібні й натисніть **Установити**. На системі без WinRust уже вибрано аналіз диска, перегляд фото та Параметри: вони нічого у Windows не замінюють і не видаляють. Клацніть встановлений компонент, щоб видалити його. Перш ніж щось у Windows замінити чи видалити, встановлювач покаже, що зміниться, і запитає. Компоненти встановлюються у правильному порядку; помилка або пропуск одного не зупиняє інші, а наприкінці кожне вікно показує свій результат.

**Спершу спробуйте:** коли ще нічого не встановлено, у вікні є посилання **Спробувати 15 хвилин без встановлення**: панель, «Пуск» і швидкі налаштування запускаються з тимчасової теки, а потім закриваються й панель завдань Windows повертається. Нічого не встановлюється.

<details>
<summary><b>Оновлення, мова та інші примітки щодо встановлення</b></summary>

Пошук Windows необов'язковий: в урізаній Windows (наприклад, LTSC-образ без служби Windows Search) цей крок пропускається з попередженням, а не перериває встановлення.

Якщо UAC запитує пароль **іншого адміністратора**, налаштування конкретного користувача (автозапуск, завдання планувальника, профіль PowerShell, дозволи пошуку) однаково записуються для користувача, який увійшов у систему, а не для введеного адміністратора. Якщо інсталятор не може визначити цього користувача, він зупиняється перед внесенням змін.

**Автоматичні оновлення:** після першого встановлення заплановане завдання `WinRust-update` (запускається від імені SYSTEM, без запиту UAC) перевіряє останній реліз під час завантаження та щогодини, коли є інтернет (і у фоні запускає очищення 30-денного карантину `rs-du`). Воно завантажує новий `WinRust.exe` (і окремі програми, якщо реліз постачає їх окремо), перевіряє кожен файл за маніфестом, підписаним ключем проєкту (підроблений або непідписаний реліз відхиляється); потім новий `WinRust.exe` замінює встановлені програми, які відрізняються від тих, що вшиті в нього. Замінюються лише вже встановлені файли. Запущена програма переходить на нову версію під час наступного запуску (вхід у систему або перезавантаження). Журнал: `%ProgramData%\plugin-launcher\install.log` (рядки `autoupdate:`). Щоб вимкнути автооновлення, вимкніть завдання `WinRust-update` у Планувальнику завдань; кнопка **Видалити WinRust** видаляє його.

**Свіжі збірки з `main`:** кожен push у `main` завантажує артефакти **`WinRust`** (x64) і **`WinRust-arm64`** у розділі **Actions → `build`**, якщо потрібні виправлення до наступного релізу.

**Ручне оновлення:** завантажте новий `WinRust.exe` зі сторінки релізів, запустіть від імені адміністратора й натисніть **Оновити…** на першій сторінці: усі встановлені компоненти вже відмічено, зніміть позначку з того, що має залишитися без змін, і натисніть **Оновити**. Ваші налаштування та збережені вихідні значення Windows зберігаються.

Інсталятор відкривається англійською (або мовою інтерфейсу Windows, якщо вона підтримується). У його кутку є список мов — English, Русский, 日本語, Português (Brasil), 简体中文, Čeština, Español, Deutsch, Français, Türkçe, 繁體中文（台灣）, 한국어, Українська, العربية (тексти без перекладу показуються англійською); такий самий список відкривається через шестірню на панелі (**Налаштування панелі → Мова**) і в rust-settings на сторінці «Персоналізація» (**Мова інтерфейсу**). Вибір зберігається в `%ProgramData%\WinRust\lang.txt` (`en`, `ru`, `ja`, `pt`, `zh`, `cs`, `es`, `de`, `fr`, `tr`, `zh-TW`, `ko`, `uk`, `ar`); кожна запущена програма WinRust перемикається протягом секунди, перезапуск не потрібен (вікно, яке формує частину текстів під час відкриття, як-от меню чи заголовки стовпців, покаже їх новою мовою під час наступного відкриття).

</details>

## Попередження антивірусів

Деякі антивіруси (Kaspersky, ESET, кілька рушіїв на VirusTotal) позначають `WinRust.exe` або видаляють одну з програм, які він розпаковує. Це евристичні припущення, а не сигнатура відомого вірусу. WinRust здається їм підозрілим, бо:

- виконуваний файл ще не має цифрового підпису;
- він містить усі програми всередині одного файлу й розпаковує їх під час встановлення;
- він робить те, що має робити заміна оболонки: запускає свої програми під час входу через заплановані завдання, перехоплює клавіатурні скорочення з Win, зупиняє Провідник і пошук Windows.

Як перевірити завантажене:

- `Get-FileHash WinRust.exe` має збігатися з хешем у `manifest.txt` того самого релізу (він підписаний ключем проєкту; автооновлення перевіряє той самий файл);
- увесь вихідний код відкрито в цьому репозиторії, а CI збирає і тестує кожен push.

Якщо інсталятор повідомляє, що файл видалено, його забрав антивірус: відновіть файл із карантину й, будь ласка, повідомте виробника про хибне спрацювання (у більшості є вебформа для цього).

## Видалення

- **Видалити WinRust** на першій сторінці інсталятора повертає все назад: пошук Windows, панель завдань, Провідник і служби.
- Без інсталятора (наприклад, якщо його видалив антивірус): **Параметри → Програми → Інстальовані програми → WinRust → Видалити** робить те саме, що й «Видалити WinRust».
- По одному плагіну за раз: `plugin-launcher uninstall <plugin>` (див. [Командний рядок](#командний-рядок)).
- Коли видаляється все, зникають і кеш із журналами, а WinRust запитує, чи видалити ваші налаштування (у командному рядку `--settings`). Моди, незбережений текст Блокнота й копії реєстру залишаються завжди.
- **Якщо екран залишився без панелі завдань або робочого столу:** натисніть Ctrl+Alt+Del → Диспетчер завдань → Запустити нове завдання → `explorer.exe`, потім запустіть інсталятор і натисніть «Видалити WinRust».

Під час видалення `rust-explorer` відновлює параметри запуску служб і поріг групування `svchost`, збережені перед встановленням. Служби, параметри запуску яких змінювалися, також повертаються до стану запуску або зупинки, зафіксованого до зміни. Старіші інсталяції можуть відновити лише ті значення, які вони зберегли.

## Що встановлюється

<details>
<summary><b>rust-search</b> · Пошук файлів по всіх дисках NTFS, Alt+Space</summary>
<br>

Із topbar Win+R відкриває режим «Виконати»: історія, автодоповнення тек (Tab), Ctrl+Shift+Enter запускає від імені адміністратора. Win+S і Win+Q також відкривають пошук. Миттєві рядки над файлами: калькулятор (`2+2*2`, Enter копіює), системні інструменти та налаштування Windows за назвою, `kill <назва>` завершує програму, команди ваших модів. **Магазин модів** закріплено вгорі Пуску (або введіть `mods`): моди спільноти мовою модів WinRust (гарячі клавіші, пошукові команди, таймери, реакції на вікна / батарею / буфер обміну, віджети на панелі, текстові розширення; у пісочниці, з показом дозволів перед встановленням), із позначкою **✓ Перевірено модератором** після рев'ю та підпису ([створіть власний](mods/README.md)). Щоб приховати теки з результатів, додайте їх у `%APPDATA%\WinRust\search-exclude.txt`, по одному на рядок: `D:\Builds`, `W:` або `node_modules`. Щоб вимкнути індексацію диска, вимкніть його завдання `rs-search-<літера>` у Планувальнику завдань (адмін). Пошук усередині файлів: `text:фраза *.rs C:\тека`.

**Що змінюється у Windows:** Вимикає службу Windows Search, блокує SearchHost.exe, приховує поле пошуку на панелі завдань

</details>

<details>
<summary><b>rtaskmgr-win32</b> · Диспетчер завдань (відкривається через Ctrl+Shift+Esc)</summary>
<br>

**Що змінюється у Windows:** `taskmgr.exe` перенаправляється на нього (системний файл не змінюється). Також встановлює очищувач диска **rs-du** (30-денний карантин очищається у фоні щогодинним завданням оновлень, а `--restore` / `--purge` без літери диска охоплюють усі диски). У налаштуваннях можна вимкнути підтвердження перед завершенням кількох процесів або дерева. Сторінка **Швидкодія** містить оборотні перемикачі: профілі «Ігри» / «Робота», очищення резервного кешу пам'яті, «Розумний фон» (згорнуті програми в режимі ефективності, поки працює topbar), блокування штатного меню Пуск, віджетів і Phone Link, щотижневий `winget upgrade`, винятки Defender, прискорення NTFS, файл `hosts` проти реклами, обмеження фонової активності (зокрема планові перевірки Defender з низьким пріоритетом) та вимкнення VBS / цілісності пам'яті. **Автозавантаження** показує час впливу на запуск за журналом Windows; **Що гальмує** — затримки драйверів (DPC/переривання), завислі вікна, повільний диск і час завантаження.

</details>

<details>
<summary><b>topbar</b> · Панель у стилі Windows 11: вікна, годинник, гучність, меню</summary>
<br>

Спливні сповіщення без Провідника; Пошук, Подання завдань і шестірню можна приховати; широке поле пошуку, розмір тексту, кнопка сенсорної клавіатури, календар, мікшер гучності, запис екрана Win+Shift+R та знімки Win+Shift+S.

**Що змінюється у Windows:** Приховує стандартну панель завдань. Також встановлює **reshell** (гарячі клавіші `Win+Ctrl+1/2/3`, `Win+\``, `Win+1..9`, `Win+D`, `Win+I`, `Win+E`; повертає панель завдань, якщо topbar завершить роботу), **rs-du** і блок у профілі PowerShell. Якщо встановлено **rust-settings**, **Налаштування панелі** відкривають розділ **Topbar** у Параметрах WinRust (8 карток, попередній перегляд, редактор меню панелі, перемикачі годинника та значка звуку); інакше відкривається окреме вікно. Також встановлює [View Bar Spotify](plugins/view-bar-spotify/README.md) — віджет поточного треку на панелі (`viewbar` відкриває, `viewbar off` закриває).

</details>

<details>
<summary><b>rust-explorer</b> · Файловий менеджер із вкладками та робочий стіл</summary>
<br>

Кошик, WSL і OneDrive на лівій панелі; відкриття в Терміналі / VS Code; власний копіювальник та архіватор ZIP / 7z; перегляд телефонів і камер, перетягування правою кнопкою з меню (із підтвердженням для Кошика та програм) і запит розблокування BitLocker.

**Що змінюється у Windows:** Теки та диски відкриваються в ньому; **Провідник перестає бути оболонкою** (повертається сам, якщо topbar не працює). Налаштовує InventorySvc, DoSvc і поріг групування `svchost`. Потребує topbar

</details>

<details>
<summary><b>rust-explorer-app</b> · Лише файловий менеджер rust-explorer поруч зі звичайною панеллю завдань Windows («WinRust Explorer» у Пуску); topbar не потрібен</summary>
<br>

**Що змінюється у Windows:** Нічого, крім файлу та ярлика

</details>

<details>
<summary><b>wiztree</b> · Карта використання диска («WinRust Disk» у Пуску)</summary>
<br>

**Що змінюється у Windows:** Нічого, крім файлу та ярлика

</details>

<details>
<summary><b>photoview</b> · Швидкий переглядач фото</summary>
<br>

**Що змінюється у Windows:** Додає у «Відкрити за допомогою» (не робить типовим)

</details>

<details>
<summary><b>wintools</b> · Власні Блокнот, Калькулятор, Редактор реєстру, Перегляд подій, Диспетчер пристроїв, Керування дисками, медіаплеєр і спливні сповіщення</summary>
<br>

**Що змінюється у Windows:** Наслідують обраний стиль WinRust. Замінюють стандартні утиліти через IFEO; видалення повертає їх назад

</details>

<details>
<summary><b>rust-settings</b> · Параметри на Rust</summary>
<br>

Параметри на Rust: дисплей, звук, живлення та диски, нічне світло, розташування моніторів, Wi-Fi (пароль або 802.1X), VPN і проксі, точка доступу, Bluetooth, програми, Оновлення Windows, очищення диска, тема, гарячі клавіші, контекстне меню, безпека, живі шпалери, налаштування **Topbar** (якщо встановлено `topbar`).

**Термінал у стилі WinRust:** перемикач у «Персоналізації» фарбує cmd і PowerShell у Windows Terminal у кольори вашого стилю а cmd під час відкриття показує логотип і відомості про систему (через значення AutoRun; вимкнення перемикача прибирає його).

**Що змінюється у Windows:** Нічого, крім файлу та ярлика. Win+I та меню панелі відкривають це вікно замість Параметрів Windows

</details>

<details>
<summary><b>rust-shortcuts</b> · Налаштування гарячих клавіш (<code>WinRust Shortcuts</code> у меню Пуск)</summary>
<br>

Налаштування гарячих клавіш (`WinRust Shortcuts` у меню Пуск): глобальні та віконні комбінації для 6 інструментів WinRust, перевірка конфліктів і скидання.

**Що змінюється у Windows:** Нічого, крім файлу, ярлика та `%APPDATA%\WinRust\shortcuts.txt`

</details>

<details>
<summary><b>debloat</b> · Вимикає телеметрію (і її завдання в Планувальнику), діагностику, Copilot, Recall, рекламу в Пуску, фонову роботу Edge</summary>
<br>

**Що змінюється у Windows:** Служби, завдання Планувальника й політики реєстру; старі значення зберігаються та відновлюються. **Лише командний рядок:** `install debloat --yes`

</details>

<details>
<summary><b>purge</b> · Видаляє вбудовані програми як Tiny11 · <b>НЕОБОРОТНО, без скасування</b></summary>
<br>

Видаляє вбудовані програми як Tiny11: Clipchamp, Новини, Погода, Xbox-оверлеї, Cortana, Віджети, Skype тощо, а також завдання телеметрії

**Що змінюється у Windows:** **НЕОБОРОТНО, без скасування.** **Лише командний рядок:** `install purge --yes` (OneDrive, Edge і програми, якими часто користуються, наприклад Outlook і Teams: `purge.exe --apply --onedrive --edge --all`)

</details>

На робочому столі WinRust клацніть правою кнопкою миші по вільному місцю та увімкніть **Використовувати тему WinRust для меню значків**, щоб верхній рівень контекстних меню значків відповідав активному оформленню.

Кожна зміна, крім `purge`, оборотна: видалення повертає попередні значення.

## Стилі

Шестірня з лівого боку панелі відкриває **Налаштування панелі**; стиль, обраний на сторінці **Тема**, одразу застосовується до панелі, файлового менеджера (rust-explorer) і вікна пошуку (Alt+Space):

<table>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/normal.webp" alt="Звичайний"><br><b>Звичайний</b><br><sub>Синій Windows 11, панель унизу</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/terminal.webp" alt="Термінал"><br><b>Термінал</b><br><sub>Зелений на чорному, Consolas, прямі кути</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/dock.webp" alt="Плавучий док"><br><b>Плавучий док</b><br><sub>Панель-пігулка по центру; розгорнуті вікна займають увесь екран, док ховається під них і повертається біля нижнього краю</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/tiling.webp" alt="Тайлінг"><br><b>Тайлінг</b><br><sub>Тонка панель угорі, бурштиновий акцент; «Розкласти вікна плиткою» ставить відкриті вікна поруч</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/road.webp" alt="Біла дорога"><br><b>Біла дорога</b><br><sub>Світла слонова кістка із золотом: напівпрозорі low-poly трикутники із золотими гранями</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/ruby.webp" alt="Рубін"><br><b>Рубін</b><br><sub>Глибокий гранат із яскравим рубіновим акцентом і плавним глянцевим градієнтом</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win98.webp" alt="Windows 98"><br><b>Windows 98</b> (BETA)<br><sub>Класичний сірий із темно-синім акцентом, прямі кути, Tahoma</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win7.webp" alt="Windows 7"><br><b>Windows 7</b><br><sub>Скляний синій у стилі Aero з білим текстом</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-light.webp" alt="Windows 11 (світла)"><br><b>Windows 11 (світла)</b><br><sub>Світло-сірі тони Windows 11 із синім акцентом</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-dark.webp" alt="Windows 11 (темна)"><br><b>Windows 11 (темна)</b><br><sub>Темно-сірі тони Windows 11 із блакитним акцентом</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/oxid.webp" alt="Oxid"><br><b>Oxid</b> (BETA; від <a href="https://github.com/bloodyhill">@bloodyhill</a>)<br><sub>Док і панелі Liquid Glass із рендерингом на GPU; ефект скла можна вимкнути</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/sakura.webp" alt="Сакура"><br><b>Сакура</b><br><sub>Блідо-рожевий із м'яким переходом від рожевого до бузкового</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/lagoon.webp" alt="Лагуна"><br><b>Лагуна</b><br><sub>Глибокий бірюзовий із переходом від зеленого до синього</sub></td>
</tr>
</table>

## Бенчмарк

Разові вимірювання на одній машині (Windows 11 IoT Enterprise 10.0.26300, RTX 4060 Laptop, NTFS). Сприймайте як порядок величин, а не лабораторні еталони.

<p align="center"><img src="docs/screenshots/benchmark.webp" alt="Графік бенчмарку WinRust: у 185 разів швидший пошук файлів, у 64 рази швидше пакування ZIP, у 8 разів менше пам'яті оболонки та в 7 разів швидші вікна тек за Windows" width="100%"></p>

| Що | Windows | WinRust | Різниця |
|---|---:|---:|---:|
| Пошук файлів по всьому C: (`dir /s` проти rust-search) | 8 340 мс | 45 мс | **185×** |
| Відкриття вікна теки | 420 мс | 60 мс | **7×** |
| Пам'ять оболонки (чотири процеси оболонки проти explorer.exe) | 366 МБ | 46 МБ | **8×** |
| Пакування 5 000 файлів у ZIP | 48.4 с | 0.75 с | **64×** |

Коротко: **на 61–99% швидше або компактніше в тестах розміру/швидкості, нарівні за навантаженням ЦП у простої та копіюванням одного великого файлу.**

## Спільнота

<p align="center">
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-WinRust%20community-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord" height="42"></a>
</p>
<p align="center">Запитання, допомога, ідеї та ваші конфігурації: спілкуйтеся з іншими користувачами та розробником англійською й російською.</p>

- **Знайшли помилку або хочете функцію?** [Створіть issue](https://github.com/HuhDept/WinRust/issues/new). Укажіть версію Windows і встановлені плагіни; якщо проблема в інсталяторі, додайте кінець `%ProgramData%\plugin-launcher\install.log`.
- **Pull requests вітаються.** Одне виправлення або одна функція на PR, зібрано та протестовано (`cargo test --workspace`).
- **Переклади** зберігаються в коді: макроси `t!` / `tf!` у `common/`. Нова мова означає додавання її туди й у кожен текст.

## Історія зірок

<p align="center">
  <a href="https://star-history.com/#HuhDept/WinRust&amp;Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date&amp;theme=dark">
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date">
      <img alt="Star history chart for HuhDept/WinRust" src="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date" width="100%">
    </picture>
  </a>
</p>

## Учасники

<p align="center">Дякуємо всім, хто допомагає розвивати WinRust.</p>
<p align="center">
  <a href="https://github.com/HuhDept/WinRust/graphs/contributors">
    <img src="https://contrib.rocks/image?repo=HuhDept/WinRust" alt="WinRust contributors">
  </a>
</p>

## Для розробників

### Структура

```
src/            інсталятор (plugin-launcher.exe)
  main.rs         таблиця плагінів PLUGINS: назва, тексти, пари install/uninstall, значок
  install/        що змінює кожен плагін і як це скасовується (один файл на плагін)
  cli.rs, ui.rs   командний рядок і вікно; обидва викликають ті самі функції встановлення
common/         winrust-common: перемикання мов (t!/tf!: 14 мов), стилі та палітри, парсер reg, читач NTFS MFT
plugins/        вихідний код кожного плагіна, кожен — окремий crate
ReShell/        reshell (гарячі клавіші робочого столу, страховка topbar), постачається з topbar
payload.txt     виконувані файли, що вшиваються в інсталятор, і шлях їхнього збирання
payload/        ці зібрані файли (не в git)
scripts/        збирання, оновлення, реліз
```

### Збирання

Потрібна Windows x64, Rust stable (1.95+) з тулчейном MSVC.
```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```
Результат: `target\release\plugin-launcher.exe` з усіма плагінами всередині. Перед цим закрийте запущений інсталятор. Тести: `cargo test --workspace` (і `cargo test` у `plugins\rust-search`). CI збирає x64 та ARM64 на кожен push (`.github/workflows/build.yml`).

### Додавання мови

`t!("русский", "english", ja: "日本語", pt: "português", zh: "中文", ko: "한국어", uk: "українська")` і `tf!(…)` повертають текст поточною мовою. Російська й англійська обов'язкові; інші є необов'язковими (`ja:`, `pt:`, `zh:`, `cs:`, `es:`, `de:`, `fr:`, `tr:`, `tw:`, `ko:`, `uk:`) і показують англійський текст, якщо переклад відсутній. Мови описано в enum `Lang` у `common/src/i18n.rs`.

### Командний рядок

Із термінала **з правами адміністратора**:
```
plugin-launcher list
plugin-launcher install <plugin>... --yes (одна чи кілька назв або `all` для типового набору; без --yes лише виводить попередження)
plugin-launcher install <plugin>...|all --dry-run --json
plugin-launcher update <plugin>|all        (перевстановлення з payload\ у збірці target\release)
plugin-launcher uninstall <plugin>
plugin-launcher rollback --yes [--settings] (видалити все)
plugin-launcher try [minutes]            (панель на 15 хв із тимчасової теки, потім повертає все назад)
plugin-launcher autoupdate               (одноразова перевірка оновлення зараз)
```

## Ліцензія

Ліцензовано за однією з ліцензій: [MIT](LICENSE-MIT) або [Apache-2.0](LICENSE-APACHE) на ваш вибір.

---

<p align="center">
  <img src="assets/logo.svg" alt="" width="42"><br>
  <sub>Створено на Rust · <a href="https://discord.gg/5H4r7kBsxP">Discord</a> · <a href="https://github.com/HuhDept/WinRust/issues/new">Повідомити про помилку</a> · Поставте зірку репозиторію, якщо WinRust вам допомагає</sub>
</p>
