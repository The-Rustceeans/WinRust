<p align="center"><img src="assets/logo.svg" alt="WinRust" width="120"></p>

<h1 align="center">WinRust</h1>

<p align="center"><b>Windows, sans le superflu.</b><br>La barre des tâches, l’Explorateur de fichiers, la recherche de fichiers et le Gestionnaire des tâches réécrits en Rust : natifs, compacts et rapides.</p>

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
  <a href="https://github.com/HuhDept/WinRust/releases/latest"><b>Télécharger WinRust.exe</b></a> ·
  <a href="#installation">Installation</a> ·
  <a href="#composants-installés">Composants</a> ·
  <a href="#banc-dessai">Banc d’essai</a> ·
  <a href="#communauté">Communauté</a> ·
  <a href="https://discord.gg/5H4r7kBsxP">Discord</a> ·
  <a href="CODE_SIGNING.md">Code signing policy</a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <b>Français</b> · <a href="README.tr.md">Türkçe</a> · <a href="README.it.md">Italiano</a></p>

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Bureau WinRust dans le style Normal : Rust Explorer et les Paramètres sur un fond d’écran bleu et orange, avec en bas la barre, ses icônes d’applications, le CPU et la mémoire" width="100%"></p>

> [!WARNING]
> **À lire avant toute chose.** WinRust désactive Windows Search, masque la barre des tâches et peut désactiver Explorer comme shell. L’exécutable n’est pas signé : SmartScreen affichera un avertissement. L’installateur tente d’abord de créer un point de restauration (uniquement si la protection du système est activée, au plus un par 24 heures) ; essayez d’abord le programme sur une machine de test ou virtuelle.
>
> Téléchargez uniquement depuis [GitHub Releases](https://github.com/HuhDept/WinRust/releases) ; `winrust.com` ne nous appartient pas.

<details>
<summary><b>Sommaire</b></summary>

- [Pourquoi WinRust](#pourquoi-winrust)
- [Aperçu](#aperçu)
- [Installation](#installation)
- [Alertes des antivirus](#alertes-des-antivirus)
- [Suppression](#suppression)
- [Composants installés](#composants-installés)
- [Styles](#styles)
- [Banc d’essai](#banc-dessai)
- [Communauté](#communauté)
- [Historique des étoiles](#historique-des-étoiles)
- [Contributeurs](#contributeurs)
- [Pour les développeurs](#pour-les-développeurs)
- [Licence](#licence)

</details>

## Pourquoi WinRust

<p align="center"><b>185×</b> recherche plus rapide · <b>46 Mo</b> de shell · <b>13</b> styles · <b>15</b> langues</p>

<table>
<tr>
<td width="33%" valign="top"><b>Rapide</b><br>Une fenêtre de dossier s’ouvre en 60 ms au lieu de 420 ms ; une recherche sur tout le disque C: prend 45 ms (<a href="#banc-dessai">mesures</a>).</td>
<td width="33%" valign="top"><b>Léger</b><br>Le shell complet utilise 46 Mo de mémoire, contre 366 Mo pour explorer.exe.</td>
<td width="33%" valign="top"><b>Natif</b><br>De petits programmes Win32 : sans .NET ni Electron.</td>
</tr>
<tr>
<td width="33%" valign="top"><b>Réversible</b><br>Chaque valeur est sauvegardée avant modification et restaurée à la désinstallation. Un bouton suffit à tout supprimer.</td>
<td width="33%" valign="top"><b>À votre goût</b><br>Treize styles et des apparences enregistrées, dont le dock Liquid Glass Oxid (BETA), n’importe quelle couleur, la barre sur n’importe quel bord, 15 langues.</td>
<td width="33%" valign="top"><b>Ensemble</b><br>Aide, idées et configurations en anglais et en russe sur <a href="https://discord.gg/5H4r7kBsxP">Discord</a>.</td>
</tr>
</table>

## Aperçu

<table>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/explorer.webp" alt="Rust Explorer dans le style Normal avec onglets, Accès rapide, lecteurs et dossier WinRustDemo"><br><sub><b>Rust Explorer</b> · Onglets, Accès rapide et dossier de projet bien rangé</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/task-manager.webp" alt="Page Performances du Gestionnaire des tâches WinRust avec graphiques CPU, mémoire, disques, Ethernet et GPU dans le style Normal"><br><sub><b>Gestionnaire des tâches</b> · Page Performances : CPU, mémoire, disques, Ethernet et GPU</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/settings.webp" alt="Vue d’ensemble Affichage et système des Paramètres WinRust avec barre latérale et cartes Affichage, Son, Alimentation et stockage, Réseau, Windows Update et Sécurité"><br><sub><b>Paramètres</b> · Barre latérale et vue d’ensemble Affichage et système</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/personalization.webp" alt="Page Personnalisation des Paramètres WinRust avec l’aperçu des 13 styles"><br><sub><b>Personnalisation</b> · Les 13 styles, vos propres couleurs, la langue</sub></td>
</tr>
</table>

## Installation

1. Téléchargez `WinRust.exe` depuis la [dernière version](https://github.com/HuhDept/WinRust/releases/latest) (Windows 10/11, x64).
2. Exécutez-le en tant qu’administrateur.
3. La fenêtre est un petit bureau : chaque fenêtre qui s’y trouve, ainsi que la barre des tâches, est un composant. Cliquez sur ceux que vous voulez, puis sur **Installer**. Sur un système sans WinRust, l’analyse de disque, la visionneuse de photos et Paramètres sont déjà choisis : ils ne remplacent et ne suppriment rien dans Windows. Cliquez sur un composant installé pour le supprimer. Avant de remplacer ou de supprimer quoi que ce soit dans Windows, l’installeur indique ce qui va changer et demande confirmation. L’installation respecte l’ordre requis ; l’échec ou l’omission d’un composant n’empêche pas les autres, et chaque fenêtre affiche son résultat à la fin.

**Essayer d’abord :** si rien n’est installé, la fenêtre propose **Essayer pendant 15 minutes sans installer** : la barre, Démarrer et les paramètres rapides s’exécutent depuis un dossier temporaire, puis se ferment et la barre Windows revient. Rien n’est installé.

<details>
<summary><b>Mises à jour, langue et autres notes d’installation</b></summary>

Windows Search est facultatif : sur une version allégée de Windows (par exemple une image LTSC sans le service Windows Search), cette étape est ignorée avec un avertissement au lieu de faire échouer l’installation.

Si l’UAC demande le mot de passe **d’un autre administrateur**, les paramètres propres à l’utilisateur (éléments de démarrage, tâches planifiées, profil PowerShell, autorisations de recherche) restent associés à l’utilisateur connecté, et non à l’administrateur dont les identifiants sont saisis. Si l’installateur ne parvient pas à identifier cet utilisateur, il s’arrête avant toute modification.

**Mises à jour automatiques :** après la première installation, une tâche planifiée `WinRust-update` (exécutée en tant que SYSTEM, sans demande UAC) vérifie la dernière version au démarrage puis toutes les heures lorsque vous êtes en ligne (et lance en arrière-plan la purge de la quarantaine de 30 jours de `rs-du`). Elle télécharge le nouveau `WinRust.exe` (et tout programme publié séparément avec une version), puis vérifie chaque fichier à l’aide du manifeste signé avec la clé du projet ; une version altérée ou non signée est refusée. Le nouveau `WinRust.exe` remplace ensuite les programmes installés qui diffèrent de ceux qu’il contient. Seuls les fichiers déjà installés sont remplacés. Un programme en cours d’exécution adopte la nouvelle version à son prochain démarrage (ouverture de session ou redémarrage). Journal : `%ProgramData%\plugin-launcher\install.log` (lignes `autoupdate:`). Pour désactiver cette fonction, désactivez la tâche `WinRust-update` dans le Planificateur de tâches ; **Remove WinRust** la supprime.

**Builds récents de `main` :** chaque push sur `main` publie les artefacts **`WinRust`** (x64) et **`WinRust-arm64`** dans **Actions → `build`** pour tester les correctifs avant la prochaine version.

**Mise à jour manuelle :** téléchargez le nouveau `WinRust.exe` depuis la page des versions, exécutez-le en tant qu’administrateur et cliquez sur **Update…** sur la première page : tous les composants installés sont cochés, décochez ceux qui doivent rester tels quels puis cliquez sur **Update**. Vos paramètres et les valeurs Windows d’origine sauvegardées sont conservés.

L’installateur est en anglais. Le menu déroulant de langue se trouve dans son coin : English, Русский, 日本語, Português (Brasil), 简体中文, Čeština, Español, Deutsch, Français, Türkçe, 繁體中文（台灣）, 한국어, Українська, العربية, Italiano (un texte non traduit s’affiche en anglais). La même liste se trouve derrière l’engrenage de la barre (**Bar settings → Language**) et sur la page Personnalisation de rust-settings (**Interface language**). Le choix est enregistré dans `%ProgramData%\WinRust\lang.txt` (`en`, `ru`, `ja`, `pt`, `zh`, `cs`, `es`, `de`, `fr`, `tr`, `zh-TW`, `ko`, `uk`, `ar`, `it`) ; tous les programmes WinRust en cours adoptent la langue en moins d’une seconde, sans redémarrage. Les fenêtres qui construisent certains textes à leur ouverture (menus ou en-têtes de colonnes, par exemple) les affichent dans la nouvelle langue la prochaine fois qu’elles sont ouvertes.

</details>

## Alertes des antivirus

Certains antivirus (Kaspersky, ESET, quelques moteurs sur VirusTotal) signalent `WinRust.exe` ou suppriment l’un des programmes qu’il décompresse. Ce sont des suppositions heuristiques, pas la signature d’un logiciel malveillant connu. WinRust leur paraît suspect parce que :

- l’exe n’est pas encore signé ;
- il transporte ses programmes dans un seul fichier et les décompresse pendant l’installation ;
- il fait ce que doit faire un remplaçant du shell : il lance ses programmes à l’ouverture de session par des tâches planifiées, écoute les raccourcis de la touche Windows, arrête l’Explorateur et Windows Search.

Pour vérifier ce que vous avez téléchargé :

- `Get-FileHash WinRust.exe` doit correspondre au hachage du `manifest.txt` de la même version (signé avec la clé du projet ; la mise à jour automatique vérifie le même fichier) ;
- tout le code source est dans ce dépôt, et la CI compile et teste chaque push.

Si l’installateur indique qu’un fichier a été supprimé, c’est l’antivirus : restaurez-le depuis la quarantaine et signalez le faux positif à l’éditeur (la plupart ont un formulaire en ligne).

## Suppression

- **Remove WinRust** sur la première page de l’installateur annule toutes les modifications : Windows Search, la barre des tâches, Explorer et les services sont rétablis.
- Sans l’installateur (par exemple si l’antivirus l’a supprimé) : **Paramètres → Applications → Applications installées → WinRust → Désinstaller** produit le même résultat que Remove WinRust.
- Un module à la fois : `plugin-launcher uninstall <plugin>` (voir [Ligne de commande](#ligne-de-commande)).
- **Si l’écran n’affiche plus de barre des tâches ni de bureau :** appuyez sur Ctrl+Alt+Suppr → Gestionnaire des tâches → Exécuter une nouvelle tâche → `explorer.exe`, puis lancez l’installateur et cliquez sur Remove WinRust.

À la désinstallation, `rust-explorer` restaure les valeurs de démarrage des services et le seuil de regroupement svchost sauvegardés avant l’installation. Les services dont les paramètres de démarrage ont été modifiés retrouvent également l’état (en cours d’exécution ou arrêté) enregistré avant le changement. Les anciennes installations ne peuvent restaurer que les valeurs qu’elles avaient sauvegardées.

## Composants installés

<details>
<summary><b>rust-search</b> · Recherche de fichiers sur tous les disques NTFS, Alt+Espace</summary>
<br>

Avec topbar, Win+R ouvre son mode Exécuter : historique, complétion de dossiers (Tab), Ctrl+Shift+Entrée exécute en administrateur. Win+S et Win+Q ouvrent aussi la recherche. Lignes instantanées au-dessus des fichiers : calculatrice (`2+2*2`, Entrée copie), outils et paramètres Windows par nom, `kill <nom>` termine un programme, commandes de vos mods. Le **magasin de mods** est épinglé en haut de Démarrer (ou tapez `mods`) : mods de la communauté dans le langage WinRust (raccourcis, commandes de recherche, minuteurs, réactions aux fenêtres / batterie / presse-papiers, widgets de barre, abréviations ; en bac à sable, permissions affichées avant installation), marqués **✓ Vérifié par un modérateur** lorsqu’ils sont vérifiés et signés ([créez le vôtre](mods/README.md)). Pour exclure des dossiers, listez-les dans `%APPDATA%\WinRust\search-exclude.txt`, un par ligne : `D:\Builds`, `W:` (tout le disque) ou `node_modules` (partout) ; la recherche suivante en tient compte. Pour arrêter l’indexation d’un disque, désactivez sa tâche `rs-search-<lettre>` dans le Planificateur de tâches (admin) : les réinstallations et mises à jour la gardent désactivée. Recherche dans le contenu des fichiers : `text:phrase *.rs C:\folder` (extensions et dossier facultatifs ; par défaut, votre profil utilisateur). Lit le texte brut, les PDF et les documents Office, en commençant par les fichiers récemment modifiés. Aucune indexation en arrière-plan : la première recherche lit les fichiers et peut prendre plusieurs minutes (l’antivirus analyse chacun à l’ouverture), les suivantes quelques secondes. Ce qui est mémorisé est dans `%LOCALAPPDATA%\rs-search\content.bin` (quelques centaines de Mo pour des centaines de milliers de fichiers).

**Ce que cela change dans Windows :** Désactive le service Windows Search, bloque SearchHost.exe, masque le champ de recherche de la barre des tâches.

</details>

<details>
<summary><b>rtaskmgr-win32</b> · Gestionnaire des tâches (Ctrl+Shift+Échap l’ouvre)</summary>
<br>

**Ce que cela change dans Windows :** `taskmgr.exe` y est redirigé (le fichier système reste intact). Installe aussi le nettoyeur **rs-du** (sa quarantaine de 30 jours est purgée en arrière-plan par la tâche horaire, et `--restore` / `--purge` sans lettre de lecteur couvrent tous les lecteurs). Les paramètres permettent aussi de désactiver la confirmation avant de terminer plusieurs processus ou une arborescence. La page **Vitesse** propose des options réversibles : profils Jeu / Travail, vidage du cache mémoire standby, programmes réduits en mode efficacité tant que topbar tourne, blocage de Démarrer / widgets / Mobile connecté, `winget upgrade` hebdomadaire, exclusions Defender, NTFS plus rapide, hosts anti-pub, moins d’activité en arrière-plan (analyses planifiées de Defender en priorité basse comprises) et désactivation de VBS / intégrité de la mémoire (avec confirmation). **Démarrage** affiche aussi les tâches de connexion/démarrage et les services tiers ; **Ce qui ralentit** affiche DPC/interruptions, fenêtres figées, disque lent et temps de démarrage. La désinstallation rétablit tout.

</details>

<details>
<summary><b>topbar</b> · Barre façon Windows 11</summary>
<br>

Barre façon Windows 11 : fenêtres, horloge, volume, notifications contextuelles sans Explorer ; Recherche, Vue des tâches et engrenage masquables ; champ de recherche large, taille du texte, bouton de clavier tactile. Options : rangée d’applications centrée ; chaque barre n’affiche que les fenêtres de son écran ; aperçu de plusieurs fenêtres au clic ; capture de région avec PrtSc ; désactivation du survol Alt+Tab et de la bannière Store. Clic sur une notification pour en lire le texte complet ; bouton VPN dans la liste réseau. Depuis la v0.8.7 : aperçu de l'ancrage pendant le glissement, Win+flèches sans l'Explorateur, bureaux virtuels depuis le bouton Vue des tâches, listes de raccourcis des applications, un fichier déposé sur le bouton d'une application s'y ouvre, tuile VPN et mélangeur de volume dans les réglages rapides, calendrier sous la date de l'îlot, confirmation avant de verrouiller, mettre en veille ou éteindre, bouton Corbeille et widget GPU en option, taille des icônes de la zone de notification et espacement des icônes. Win+Maj+S ouvre une barre d’outils : zone, fenêtre ou plein écran, en capture ou en vidéo ; Win+Maj+R démarre et arrête l’enregistrement (MP4 avec le son de l’ordinateur et, si vous l’activez, le micro, dans `Videos\Screen Recordings`).

**Ce que cela change dans Windows :** Masque la barre Windows. Installe aussi **reshell** (raccourcis : Win+Ctrl+1/2/3 et Win+\` changent de bureau virtuel (Win+1..9 ouvrent les boutons d’applications de la barre), Win+D affiche le bureau, Win+I ouvre Paramètres, Win+E le gestionnaire de fichiers ; restaure la barre Windows si topbar s’arrête), **rs-du**, et un bloc dans le profil PowerShell (`zoxide`, `grep`=rg, `ll`=eza, `cat`=bat ; sans effet si ces outils ne sont pas installés). Lorsque **rust-settings** est aussi installé, **Bar settings** ouvre la page **Topbar** dans les Paramètres WinRust (grille de 8 cartes, aperçus en direct, éditeur natif du menu de la barre et interrupteurs pour l’horloge et l’icône de son). Sans **rust-settings**, l’engrenage (ou **Bar settings** dans le menu contextuel) ouvre la fenêtre autonome : Thème et couleurs (style, couleurs de la barre et des fenêtres WinRust, opacité), Apparences enregistrées, Position et taille (bas / haut / gauche / droite, masquage auto, tailles), Boutons de la barre (centrés ou alignés à gauche comme Windows 10, Démarrer à l’extrême gauche, boutons affichés), Fenêtres et notifications (ancrage, mosaïque, barre sur chaque écran, Alt+Tab), Langue et Réinitialiser ; application immédiate et navigation au clavier (flèches, Entrée, Tab, Échap). Réorganisation des boutons par glisser-déposer. Démarrer regroupe les applications selon leurs dossiers (épinglées en premier) ; avec la recherche large, saisie directe et résultats superposés ; widgets CPU/mémoire ; icônes de notification propres à chaque écran ; clic milieu pendant le déplacement d’une fenêtre pour l’envoyer à l’écran suivant. Installe aussi [View Bar Spotify](plugins/view-bar-spotify/README.md), un widget de lecture en cours sur la barre (`viewbar` l’ouvre, `viewbar off` le ferme).

</details>

<details>
<summary><b>rust-explorer</b> · Gestionnaire de fichiers à onglets, Corbeille du bureau, WSL et OneDrive dans le volet gauche</summary>
<br>

Gestionnaire de fichiers à onglets, Corbeille du bureau, WSL et OneDrive dans le volet gauche ; ouvrir dans Terminal / VS Code ; option pour ouvrir tous les dossiers dans une seule fenêtre ; copie de fichiers depuis et vers les téléphones. F11 plein écran, Ctrl+Y pour rétablir, suppression vers la Corbeille en arrière-plan, liste des partages `\\serveur`, épinglage de dossiers réseau, sauvegarde et restauration de la disposition des icônes du bureau, glisser-déposer au clic droit avec menu (confirmation pour la Corbeille et les exécutables) et invite de déverrouillage BitLocker.

**Ce que cela change dans Windows :** Ouvre les dossiers et lecteurs ; **Explorer cesse d’être le shell** (revient automatiquement si topbar tombe en panne). Sur les nouvelles installations, ajuste les démarrages d’InventorySvc et DoSvc et le seuil de regroupement svchost lorsque leurs valeurs peuvent être sauvegardées. Copieur intégré (plusieurs fichiers à la fois sur SSD, sans tampon pour les gros fichiers, progression dans la barre d’état) ; menu contextuel **Compresser en ZIP** (tous les cœurs) / **Extraire ici** (ZIP et 7z), moteur ZIP intégré ; un `.zip` s’ouvre comme un dossier (navigation, copie, ouverture de fichiers). « Afficher dans le dossier » sélectionne le fichier (dossiers courants, y compris les éléments épinglés, même sans fenêtre ouverte) ; boutons Précédent/Suivant de la souris ; clic droit sur le bureau pour masquer ou redimensionner icônes et texte, ouvrir Affichage ou Personnalisation ; menus du bureau et des dossiers pour lancer cmd ou PowerShell comme administrateur dans ce dossier ; téléphones et appareils photo sous Appareils portables (navigation et ouverture). topbar requis.

</details>

<details>
<summary><b>rust-explorer-app</b> · Gestionnaire rust-explorer seul, à côté de la barre Windows normale (« WinRust Explorer » dans Démarrer) ; topbar non requis</summary>
<br>

**Ce que cela change dans Windows :** Aucun changement hormis le fichier et un raccourci.

</details>

<details>
<summary><b>wiztree</b> · Carte d’occupation du disque (« WinRust Disk » dans Démarrer)</summary>
<br>

**Ce que cela change dans Windows :** Aucun changement hormis le fichier et un raccourci.

</details>

<details>
<summary><b>photoview</b> · Visionneuse photo rapide</summary>
<br>

**Ce que cela change dans Windows :** Ajouté à « Ouvrir avec » (ne devient pas l’application par défaut).

</details>

<details>
<summary><b>wintools</b> · Bloc-notes, calculatrice, éditeur du Registre, Observateur d’événements, Gestionnaire de périphériques, Gestion des disques, lecteur multimédia et notifications propres</summary>
<br>

Gestion des disques ne formate, redimensionne, crée ou supprime que les volumes non système ; les notifications n’affichent que les siennes.

**Ce que cela change dans Windows :** Suit le style WinRust choisi. Remplace Bloc-notes, Calculatrice, regedit, Observateur d’événements, Gestionnaire de périphériques, Gestion des disques et Lecteur Windows Media via IFEO ; la désinstallation les restaure.

</details>

<details>
<summary><b>rust-settings</b> · Paramètres en Rust</summary>
<br>

Paramètres en Rust : affichage (résolution, fréquence), son (volume), plan d’alimentation et espace disque, volume par application et choix de périphérique, éclairage nocturne, réglages **Topbar** (si `topbar` est installé), disposition des écrans par glisser-déposer, cartes réseau, Wi-Fi sur chaque adaptateur (mot de passe ou 802.1X), VPN et proxy, point d’accès mobile (nom, mot de passe), Bluetooth, applications, Windows Update, nettoyage du disque, thème, aperçu des raccourcis, À propos. La page **Menu contextuel** désactive de façon réversible les ajouts de programmes (effet au redémarrage du gestionnaire de fichiers). Transfert Bluetooth, données reçues/envoyées par adaptateur, applications avec taille et date d’installation. La page **Sécurité** indique l’état de l’antivirus et du pare-feu, lance une analyse rapide, complète ou d’un dossier, met à jour les définitions et liste les détections récentes ainsi que l’état de SmartScreen, de l’intégrité de la mémoire, du démarrage sécurisé et du TPM ; la désactivation de la protection ouvre la fenêtre de Windows. **Fonds animés :** la page Personnalisation liste vos vidéos abonnées dans Wallpaper Engine et en joue une derrière les icônes (par écran, avec volume, vitesse, remplir ou ajuster, pause en jeu et en plein écran) ; les scènes et les fonds web ne sont pas joués. Vos propres vidéos aussi (**Ajouter une vidéo…**).

**Terminal au style WinRust :** un interrupteur dans Personnalisation donne à cmd et PowerShell, dans Windows Terminal, les couleurs de votre style et cmd s’ouvre avec le logo et un résumé du système (via sa valeur AutoRun ; désactiver l’interrupteur la retire).

**Ce que cela change dans Windows :** Aucun changement hormis le fichier et un raccourci. Win+I et les menus de la barre ouvrent cette fenêtre plutôt que Paramètres Windows (quelques pages rares ouvrent encore celles du système).

</details>

<details>
<summary><b>rust-shortcuts</b> · Paramètres des raccourcis (<code>WinRust Shortcuts</code> dans le menu Démarrer)</summary>
<br>

Paramètres des raccourcis (`WinRust Shortcuts` dans le menu Démarrer) : afficher et personnaliser les raccourcis globaux et internes des 6 outils WinRust du registre (`rust-search`, `topbar`, `rust-explorer`, `rtaskmgr-win32`, `photoview`, `wiztree`), avec enregistrement de touches, détection de conflits, rechargement en direct et réinitialisation. Exclus volontairement de `%APPDATA%\WinRust\shortcuts.txt` : touches standard Windows / boîtes de dialogue / shell (`Ctrl+C`/`X`/`V`/`A`, `Échap`, `Shift+Suppr`, `Alt+Tab`, `Win+1..9`, etc.), `wintools`, `rust-settings` et les raccourcis des mods `rust-search`.

**Ce que cela change dans Windows :** Aucun changement hormis le fichier, un raccourci et `%APPDATA%\WinRust\shortcuts.txt`.

</details>

<details>
<summary><b>debloat</b> · Désactive télémétrie (y compris ses tâches planifiées), diagnostics, Copilot, Recall, publicités de Démarrer et exécution d’Edge en arrière-plan</summary>
<br>

**Ce que cela change dans Windows :** Services, tâches planifiées et stratégies du Registre ; valeurs précédentes sauvegardées et restaurées à la désinstallation. **Ligne de commande uniquement :** `install debloat --yes`.

</details>

<details>
<summary><b>purge</b> · Supprime les applications préinstallées comme Tiny11 · <b>IRRÉVERSIBLE, sans annulation</b></summary>
<br>

Supprime les applications préinstallées comme Tiny11 : Clipchamp, News, Weather, superpositions Xbox, Cortana, Widgets, Skype et autres, ainsi que les tâches de télémétrie.

**Ce que cela change dans Windows :** **IRRÉVERSIBLE, sans annulation.** Applications retirées pour tous les utilisateurs et de l’image ; Store, Paramètres, Démarrer et runtimes conservés. Lancez d’abord `purge.exe` : il ne fait qu’afficher la liste. **Ligne de commande uniquement :** `install purge --yes` (OneDrive, Edge et les applications d’usage courant comme Outlook et Teams : `purge.exe --apply --onedrive --edge --all`).

</details>

Sur le bureau WinRust, faites un clic droit dans une zone vide et activez **Use WinRust theme for icon menus** pour appliquer l’apparence active au premier niveau des menus contextuels d’icônes. Cette option est désactivée par défaut et prend effet à la prochaine ouverture d’un menu. Les commandes shell et sous-menus d’extensions conservent leur comportement natif ; les extensions qui dessinent leurs propres éléments continuent de les dessiner.

Chaque modification, sauf `purge`, est réversible : la désinstallation restaure les valeurs antérieures.

## Styles

L’engrenage à gauche de la barre ouvre **Bar settings** ; le style choisi dans la page **Theme** s’applique immédiatement à la barre, au gestionnaire de fichiers (rust-explorer) et à la fenêtre de recherche (Alt+Espace) :

<table>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/normal.webp" alt="Normal"><br><b>Normal</b><br><sub>Bleu Windows 11, barre en bas.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/terminal.webp" alt="Terminal"><br><b>Terminal</b><br><sub>Vert sur noir, Consolas, angles droits.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/dock.webp" alt="Dock flottant"><br><b>Dock flottant</b><br><sub>Barre en forme de pilule au centre ; les fenêtres maximisées occupent tout l’écran, le dock s’efface au-dessus d’elles et revient au bord inférieur.</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/tiling.webp" alt="Mosaïque"><br><b>Mosaïque</b><br><sub>Barre fine en haut, accent ambre, angles arrondis comme Normal ; « Tile the windows » juxtapose les fenêtres ouvertes.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/road.webp" alt="Route blanche"><br><b>Route blanche</b><br><sub>Ivoire clair et or : triangles low-poly discrets, certains tracés en or, derrière la barre, ses panneaux et rust-settings.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/ruby.webp" alt="Rubis"><br><b>Rubis</b><br><sub>Grenat profond et accent rubis lumineux : dégradé vertical lisse avec léger brillant, derrière la barre et ses panneaux.</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win98.webp" alt="Windows 98"><br><b>Windows 98</b> (BÊTA)<br><sub>Gris classique, accent bleu marine, angles droits, Tahoma. Biseaux 3D sur la barre et dans l’explorateur.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win7.webp" alt="Windows 7"><br><b>Windows 7</b><br><sub>Verre bleu façon Aero et texte blanc.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-light.webp" alt="Windows 11 Light"><br><b>Windows 11 Light</b><br><sub>Les gris clairs de Windows 11 avec un accent bleu.</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-dark.webp" alt="Windows 11 Dark"><br><b>Windows 11 Dark</b><br><sub>Les gris foncés de Windows 11 avec un accent bleu clair.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/oxid.webp" alt="Oxid"><br><b>Oxid</b> (BÊTA ; par <a href="https://github.com/bloodyhill">@bloodyhill</a>)<br><sub>Dock et panneaux Liquid Glass rendus sur le GPU ; l’effet de verre peut être désactivé.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/sakura.webp" alt="Sakura"><br><b>Sakura</b><br><sub>Rose pâle avec un léger dégradé du rose au lilas.</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/lagoon.webp" alt="Lagon"><br><b>Lagon</b><br><sub>Bleu canard profond avec un dégradé du vert au bleu.</sub></td>
</tr>
</table>

<details>
<summary><b>Apparences enregistrées, fichiers de thème et transparence des aperçus</b></summary>

La fenêtre des paramètres définit aussi la position de la barre (bas, haut, gauche ou droite : sur le côté, elle n’affiche que les icônes et ses panneaux s’ouvrent à côté), la taille des icônes et le masquage automatique. Win+Alt+T juxtapose les fenêtres ouvertes.

Pour suivre l’apparence Windows, ouvrez **Saved looks → Follow Windows** et choisissez une apparence enregistrée pour **Light** et **Dark**. WinRust suit le mode **des applications** de Windows, même si les modes des applications et du système diffèrent. **Use the fixed look** restaure les paramètres manuels précédents. Choisir un thème ou appliquer directement une apparence désactive également le changement automatique.

Le fichier facultatif `%ProgramData%\WinRust\windows-looks.txt` contient `light=<saved look name>` et `dark=<saved look name>`, une entrée par ligne. Une paire incomplète ou une apparence supprimée laisse l’apparence fixe active. Les changements de mode Windows n’écrivent ni dans les apparences enregistrées, ni dans les fichiers d’apparence manuelle.

Le choix est enregistré dans `%ProgramData%\WinRust\style.txt`.

Pour un dock flottant turquoise, ajoutez les deux lignes de [Mist Teal](assets/themes/mist-teal.txt) à `%ProgramData%\WinRust\themes.txt` (fichier texte UTF-8). Ouvrez **Bar settings → Saved looks**, puis choisissez **Mist Teal Light** ou **Mist Teal Dark**.

[Resource colors](assets/themes/resource-colors.txt) en ajoute dix autres de la même façon : **Resource Blue**, **Purple**, **Green**, **Amber** et **Red**, chacune en Light et Dark. Il y a une couleur par ressource d’un PC : processeur, mémoire, disque, réseau et GPU. Elles colorent la barre, le gestionnaire de fichiers, la recherche et des outils comme le Bloc-notes et la Calculatrice ; le Gestionnaire des tâches garde ses propres couleurs. Pour créer la vôtre, copiez une ligne et changez son nom et les valeurs `RRGGBB`.

Activez **Transparent preview background** dans les paramètres de la barre (section transparence) pour rendre translucides les bords d’Alt+Tab et des aperçus de fenêtres de la barre des tâches. Les cartes, titres et miniatures restent opaques. Cette option est désactivée par défaut et indépendante de **Bar opacity**.

</details>

## Banc d’essai

Mesures ponctuelles sur une seule machine (Windows 11 IoT Enterprise 10.0.26300, RTX 4060 Laptop, NTFS). À prendre comme des ordres de grandeur, pas comme des chiffres de laboratoire.

<p align="center"><img src="docs/screenshots/benchmark.fr.webp" alt="Graphique du banc d’essai WinRust : recherche 185× plus rapide, ZIP 64× plus rapide, 8× moins de mémoire et fenêtres de dossier 7× plus rapides que Windows" width="100%"></p>

| Mesure | Windows | WinRust | Écart |
|---|---:|---:|---:|
| Recherche sur tout C: (`dir /s` face à rust-search) | 8,340 ms | 45 ms | **185×** |
| Ouvrir une fenêtre de dossier | 420 ms | 60 ms | **7×** |
| Mémoire du shell (quatre processus face à explorer.exe) | 366 Mo | 46 Mo | **8×** |
| Compresser 5 000 fichiers en ZIP | 48.4 s | 0.75 s | **64×** |

En bref : **61 à 99 % plus rapide ou plus petit dans les tests de taille et de vitesse, à égalité sur le CPU au repos et la copie d’un gros fichier.**

<details>
<summary><b>Toutes les lignes du banc d’essai, réserves et charge en arrière-plan</b></summary>

| Mesure | Windows | WinRust | Écart |
|---|---|---|---|
| Recherche de fichiers (rust-search sur tout C: contre `dir /s` dans un dossier) | 8 340 ms | 45 ms | **185×** · 99,5 % plus rapide |
| Idem contre `Get-ChildItem -Recurse` | 16 200 – 28 600 ms | 45 ms | **360–636×** · 99,7–99,8 % plus rapide |
| Ouverture d’une fenêtre de dossier (rust-explorer, médiane de 5 essais) | 420 ms | 60 ms | **7×** · 86 % plus rapide |
| Mémoire du shell (topbar + rust-explorer + rs-shell + reshell contre explorer.exe) | 366 Mo | 46 Mo | **8×** · 87 % de moins |
| Idem avec l’index de recherche (53 Mo) | 366 Mo | 99 Mo | **3,7×** · 73 % de moins |
| Taille du binaire du gestionnaire de fichiers (ZIP et 7z inclus) | 3 280 Ko | 1 284 Ko | **2,6×** · 61 % plus petit |
| Taille du binaire du Gestionnaire des tâches | 5 791 Ko | 1 186 Ko | **4,9×** · 80 % plus petit |
| CPU au repos de la barre (topbar optimisé, % d’un cœur) | 0,00–0,10 % (Explorer) | 0,05–0,10 % | comparable à Explorer |
| Copie de 5 000 petits fichiers, ~160 Mo (rust-explorer : IFileOperation, moteur d’Explorer, contre son propre copieur) | 16,3 s | 2,3 s | **7×** · 86 % plus rapide |
| Copie d’un fichier de 1 Go (idem) | 0,58 s | 0,60 s | égalité |
| Compression des mêmes 5 000 fichiers en ZIP (`Compress-Archive` contre Compress to ZIP de rust-explorer) | 48,4 s | 0,75 s | **64×** · 98 % plus rapide |

En bref : **61–99 % plus rapide ou plus compact dans les tests de taille/vitesse, égalité pour le CPU au repos et la copie d’un gros fichier.** Limites : rs interroge un index MFT préconstruit (53 Mo de mémoire), tandis que `dir` et PowerShell parcourent le disque ; explorer.exe fonctionnait encore avec ses fenêtres pendant le test, le gain mémoire est donc légèrement surestimé ; Windows Search et le Gestionnaire des tâches d’origine n’ont pas été comparés. Les essais de copie et ZIP (`cargo test -p rust-explorer --release bench -- --ignored`) ont été exécutés une seule fois sur des données fraîchement écrites : les deux côtés lisaient donc depuis le cache mémoire ; notre ZIP était un peu plus gros (0,9 Mo contre 0,7 Mo), car chaque fichier est compressé sur son propre cœur.

### Charge en arrière-plan

Programmes restant actifs, avant et après la refonte événementielle de v0.5.7, sur la même machine : temps CPU utilisé sur 60 s de bureau inactif (`TotalProcessorTime` du processus), mémoire privée et handles ouverts. « Avant » correspond à la compilation installée juste avant la refonte.

| Programme | CPU inactif avant | CPU inactif après | Mémoire privée avant | après | Handles avant | après |
|---|---|---|---|---|---|---|
| topbar | 6,3 ms/s (0,63 % d’un cœur) | 0,5 ms/s (0,05 %) | 9,2 Mo | 7,7 Mo | 459 | 426 |
| rs-launcher (Alt+Espace, masqué) | 6,3 ms/s (0,63 %) | 0 | 12,7 Mo | 1,4 Mo | 800 | 110 |
| rs-shell | 2,1 ms/s (0,21 %) | 0 | 1,2 Mo | 1,3 Mo | 95 | 102 |
| rs (service d’indexation) | 0 | 0,26 ms/s | 59,6 Mo | 56,7 Mo | 70 | 70 |

Changements : la barre suit les événements de fenêtres au lieu de les énumérer deux fois par seconde et dessine son arrière-plan une seule fois ; rs-launcher ne rafraîchit plus toute la liste des processus toutes les 2 s ; rs-shell ne lance plus reg.exe et ne capture plus l’état des processus. La ligne du tableau précédent sur le CPU au repos a été mesurée autrement, avant ce travail.

</details>

## Communauté

<p align="center">
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-communauté%20WinRust-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord" height="42"></a>
</p>
<p align="center">Questions, aide, idées et configurations : échangez avec les autres utilisateurs et le développeur, en anglais et en russe.</p>

- **Un bug ou une idée de fonctionnalité ?** [Ouvrez une issue](https://github.com/HuhDept/WinRust/issues/new). Indiquez votre version de Windows et les modules installés ; si l’installateur est concerné, joignez la fin de `%ProgramData%\plugin-launcher\install.log`. Anglais ou russe, les deux conviennent.
- **Les pull requests sont les bienvenues.** Une correction ou une fonctionnalité par PR, compilée et testée (`cargo test --workspace`). Les grandes PR mêlant de nombreux changements sont difficiles à relire et seront fermées.
- **Les traductions** sont dans le code : macros `t!` / `tf!` dans `common/`. Pour une nouvelle langue, ajoutez-la là et traduisez chaque texte.

## Historique des étoiles

<p align="center">
  <a href="https://star-history.com/#HuhDept/WinRust&amp;Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date&amp;theme=dark">
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date">
      <img alt="Graphique de l’historique des étoiles de HuhDept/WinRust" src="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date" width="100%">
    </picture>
  </a>
</p>

## Contributeurs

<p align="center">Merci à toutes les personnes qui font vivre WinRust.</p>
<p align="center">
  <a href="https://github.com/HuhDept/WinRust/graphs/contributors">
    <img src="https://contrib.rocks/image?repo=HuhDept/WinRust" alt="Contributeurs de WinRust">
  </a>
</p>

## Pour les développeurs

### Comment les pièces s’assemblent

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

  subgraph tools["Applications et outils"]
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

Tous les composants sont intégrés dans un seul installateur et installés dans l’ordre des dépendances. Chaque plugin enregistre les valeurs Windows qu’il modifie afin que la désinstallation puisse les restaurer.

### Arborescence

```
src/            l’installateur (plugin-launcher.exe)
  main.rs         table des modules PLUGINS : nom, textes, fonctions install/uninstall, icône
  install/        modifications propres à chaque module et annulation (un fichier par module)
  cli.rs, ui.rs   ligne de commande et fenêtre ; les deux appellent les mêmes fonctions d’installation
common/         winrust-common : changement de langue (t!/tf! : 15 langues), styles et palettes UI, analyseur de sortie reg.exe, lecteur MFT NTFS
plugins/        sources de chaque module, chacun dans son propre crate
ReShell/        reshell (raccourcis du bureau, filet de sécurité de topbar), livré avec topbar
payload.txt     exécutables intégrés à l’installateur et emplacement de sortie de compilation
payload/        exécutables après compilation (hors git)
scripts/        compilation, mise à jour, publication
```
Tout est dans un espace de travail Cargo (un `Cargo.lock`, tous les exécutables dans `target\release`). `plugins/rust-search` se compile séparément car il a besoin de `panic = "unwind"` (voir `Cargo.toml`).

### Ajouter une langue

`t!("русский", "english", ja: "日本語", pt: "português", zh: "中文", ko: "한국어", uk: "українська")` et `tf!(…)` renvoient chaque texte dans la langue active. Le russe et l’anglais sont obligatoires ; les autres sont facultatives (`ja:`, `pt:`, `zh:`, `cs:`, `es:`, `de:`, `fr:`, `tr:`, `tw:`, `ko:`, `uk:`, `it:`) et, à défaut, l’anglais s’affiche. Les langues sont définies par l’énumération `Lang` dans `common/src/i18n.rs`.

### Compilation

Nécessite Windows x64, Rust stable (1.95+) et la chaîne d’outils MSVC.
```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```
Résultat : `target\release\plugin-launcher.exe`, avec tous les modules intégrés. Fermez d’abord tout installateur en cours d’exécution. Tests : `cargo test --workspace` (et `cargo test` dans `plugins\rust-search`). La CI exécute la même commande à chaque push pour x64 et ARM64 (`.github/workflows/build.yml`).

| Script | Fonction |
|---|---|
| `build-all.ps1` | tout : modules → `payload\` → installateur |
| `build-plugins.ps1` | modules seulement → `payload\` (sans reconstruire l’installateur) |
| `update-plugin.ps1 <plugin>` | recompile et réinstalle un module installé sans reconstruire l’installateur (demande les droits admin via UAC) |
| `user-mode.ps1`, `dev-update.ps1` | mode développeur : exécuter topbar, rust-explorer, rs-shell et reshell depuis `%LOCALAPPDATA%` au-dessus d’Explorer, les remplacer sans droits admin |
| `check.ps1` | clippy et tests des trois projets ; notes pour les agents de code dans [AGENTS.md](AGENTS.md) |
| `bench.ps1` | benchmark de recherche et du Gestionnaire des tâches |
| `publish.ps1`, `release.ps1` | commit et push ; publication GitHub contenant `WinRust.exe` |

### Ligne de commande

Depuis un terminal **avec les droits administrateur** :
```
plugin-launcher list
plugin-launcher install <plugin>... --yes (un ou plusieurs noms, ou `all` pour les composants par défaut ; sans --yes, seuls les avertissements sont affichés)
plugin-launcher install <plugin>...|all --dry-run --json
plugin-launcher update <plugin>|all        (réinstalle depuis payload\ dans une compilation cargo target\release)
plugin-launcher uninstall <plugin>
plugin-launcher rollback --yes           (tout supprimer)
plugin-launcher try [minutes]            (barre pendant 15 min depuis un dossier temporaire, puis retour à l’état initial)
plugin-launcher autoupdate               (vérification immédiate : commande exécutée par la tâche WinRust-update)
```

Avant l’installation, exécutez `plugin-launcher install rust-explorer topbar --dry-run --json`. La commande écrit un objet JSON sur stdout avec un tableau `components`. Chaque entrée comporte un `order` (commençant à 1), un `name` et un `warning`. Par exemple, `topbar` est listé avant `rust-explorer` même si vous le nommez en second. C’est l’ordre dans lequel `install` traite les composants sélectionnés. Une installation réelle ignore ceux déjà installés. L’aperçu ne modifie ni paramètres ni fichiers, y compris la langue de l’installateur. Utilisez les deux options sans `--yes` ni `--lang`.

Pour inclure `rust-explorer` dans une installation groupée neuve, exécutez `plugin-launcher install all rust-explorer --yes`. Si `topbar` est déjà installé, `rust-explorer` peut être installé seul.
Plusieurs modules d’une commande sont installés dans l’ordre du tableau (topbar avant rust-explorer) ; l’échec d’un module n’interrompt pas les autres. Codes de sortie : 0 succès, 1 erreur (au moins un module en échec), 2 arguments incorrects ou option `--yes` absente. Sans argument, la fenêtre s’ouvre. Journal d’installation : `%ProgramData%\plugin-launcher\install.log`.

### Compatibilité avec les bureaux natifs

Pour les moteurs de fond d’écran et organisateurs de bureau qui ont besoin du bureau de Windows Explorer, la surcouche prend en charge un [mode bureau natif](docs/native-desktop.md) facultatif.
Il conserve la barre et les outils WinRust tandis que Windows gère les icônes et menus du bureau.

### Ajouter un module

1. Créez un crate dans `plugins/<name>` et ajoutez-le à `members` dans le `Cargo.toml` racine.
2. Ajoutez une ligne à `payload.txt`.
3. Créez `src/install/<name>.rs` avec les fonctions install/uninstall (et une ligne `mod` dans `src/install/mod.rs`). Sauvegardez les valeurs d’origine avant toute modification pour pouvoir les restaurer à la désinstallation.
4. Ajoutez une entrée à `PLUGINS` (`src/main.rs`). La fenêtre, sa hauteur et la ligne de commande la détectent automatiquement.

## Licence

Sous licence au choix, [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE).

---

<p align="center">
  <img src="assets/logo.svg" alt="" width="42"><br>
  <sub>Fait avec Rust · <a href="https://discord.gg/5H4r7kBsxP">Discord</a> · <a href="https://github.com/HuhDept/WinRust/issues/new">Signaler un bug</a> · Ajoutez une étoile si WinRust vous aide</sub>
</p>
