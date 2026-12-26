use winrust_common::t;

// (service, what it is for). A function, not a `const`: `t!` needs the language at run time.
pub(crate) fn services() -> Vec<(&'static str, &'static str)> {
    vec![
        ("DiagTrack", t!("Подключённые пользовательские возможности и телеметрия", "Connected User Experiences and Telemetry", ar: "تجارب المستخدم المتصل وبيانات تتبع الاستخدام", ja: "接続済みユーザー エクスペリエンスとテレメトリ", pt: "Experiências de Usuário Conectadas e Telemetria", zh: "已连接用户体验和遥测", es: "Experiencias del usuario y telemetría asociadas", de: "Verbundene Benutzererfahrungen und Telemetrie", fr: "Expériences des utilisateurs connectés et télémétrie", tr: "Bağlı Kullanıcı Deneyimleri ve Telemetri", tw: "連線的使用者體驗和遙測", uk: "Підключені можливості користувача та телеметрія", it: "Esperienze utente connesse e telemetria")),
        ("dmwappushservice", t!("Маршрутизация push-сообщений WAP (помощник телеметрии)", "WAP push message routing (telemetry helper)", ar: "توجيه رسائل WAP الفورية (مساعد بيانات تتبع الاستخدام)", ja: "WAP プッシュ メッセージのルーティング (テレメトリの補助)", pt: "Roteamento de mensagens push WAP (auxiliar de telemetria)", zh: "WAP 推送消息路由（遥测辅助服务）", es: "Enrutamiento de mensajes push WAP (ayudante de telemetría)", de: "WAP-Push-Nachrichtenrouting (Telemetrie-Helfer)", fr: "Routage des messages Push WAP (auxiliaire de télémétrie)", tr: "WAP push ileti yönlendirme (telemetri yardımcısı)", tw: "WAP 推播訊息路由（遙測輔助服務）", uk: "Маршрутизація push-повідомлень WAP (помічник телеметрії)", it: "Routing dei messaggi push WAP (supporto alla telemetria)")),
        ("MapsBroker", t!("загруженные карты", "downloaded maps", ar: "الخرائط التي تم تنزيلها", ja: "ダウンロードした地図", pt: "mapas baixados", zh: "已下载的地图", es: "mapas descargados", de: "heruntergeladene Karten", fr: "Cartes téléchargées", tr: "indirilen haritalar", tw: "已下載的地圖", uk: "завантажені мапи", it: "mappe scaricate")),
        ("RetailDemo", t!("режим демонстрации в магазине", "retail demo mode", ar: "وضع العرض التجريبي للبيع بالتجزئة", ja: "小売店デモ モード", pt: "modo de demonstração de varejo", zh: "零售演示模式", es: "modo de demostración comercial", de: "Einzelhandels-Demomodus", fr: "Mode Démo du commerce", tr: "perakende demo modu", tw: "零售示範模式", uk: "режим демонстрації в магазині", it: "modalità demo per negozi")),
        ("WerSvc", t!("Отчёты об ошибках Windows", "Windows Error Reporting", ar: "الإبلاغ عن أخطاء Windows", ja: "Windows エラー報告", pt: "Relatório de Erros do Windows", zh: "Windows 错误报告", es: "Informe de errores de Windows", de: "Windows-Fehlerberichterstattung", fr: "Rapport d’erreurs Windows", tr: "Windows Hata Raporlama", tw: "Windows 錯誤報告", uk: "Звіти про помилки Windows", it: "Segnalazione errori Windows")),
        ("Fax", t!("Факс", "Fax", ar: "الفاكس", ja: "FAX", pt: "Fax", zh: "传真", es: "Fax", fr: "Télécopie", tr: "Faks", tw: "傳真", uk: "Факс", it: "Fax")),
        ("DPS", t!("Служба политики диагностики (средства устранения неполадок)", "Diagnostic Policy Service (troubleshooters)", ar: "خدمة نهج التشخيص (مستكشفات الأخطاء ومصلحاتها)", ja: "診断ポリシー サービス (トラブルシューティング)", pt: "Serviço de Política de Diagnóstico (solucionadores de problemas)", zh: "诊断策略服务（疑难解答）", es: "Servicio de directivas de diagnóstico (solucionadores de problemas)", de: "Diagnoserichtliniendienst (Problembehandlungen)", fr: "Service de stratégie de diagnostic (utilitaires de résolution des problèmes)", tr: "Tanılama İlkesi Hizmeti (sorun gidericiler)", tw: "診斷原則服務（疑難排解員）", uk: "Служба політики діагностики (засоби виправлення неполадок)", it: "Servizio Criteri di diagnostica (risoluzione dei problemi)")),
        ("WdiServiceHost", t!("узел службы диагностики (нужна DPS)", "diagnostic service host (needs DPS)", ar: "مضيف خدمة التشخيص (يحتاج DPS)", ja: "診断サービス ホスト (DPS が必要)", pt: "host do serviço de diagnóstico (precisa do DPS)", zh: "诊断服务主机（需要 DPS）", es: "host del servicio de diagnóstico (necesita DPS)", de: "Diagnosedienst-Host (benötigt DPS)", fr: "Hôte du service de diagnostic (nécessite DPS)", tr: "tanılama hizmeti ana bilgisayarı (DPS gerekir)", tw: "診斷服務主機（需要 DPS）", uk: "вузол служби діагностики (потрібна DPS)", it: "host servizio di diagnostica (richiede DPS)")),
        ("WdiSystemHost", t!("системный узел диагностики (нужна DPS)", "diagnostic system host (needs DPS)", ar: "مضيف نظام التشخيص (يحتاج DPS)", ja: "診断システム ホスト (DPS が必要)", pt: "host do sistema de diagnóstico (precisa do DPS)", zh: "诊断系统主机（需要 DPS）", es: "host del sistema de diagnóstico (necesita DPS)", de: "Diagnosesystem-Host (benötigt DPS)", fr: "Hôte du système de diagnostic (nécessite DPS)", tr: "tanılama sistemi ana bilgisayarı (DPS gerekir)", tw: "診斷系統主機（需要 DPS）", uk: "системний вузол діагностики (потрібна DPS)", it: "host sistema di diagnostica (richiede DPS)")),
        ("whesvc", t!("Работоспособность и оптимизированные возможности Windows", "Windows Health and Optimized Experiences", ar: "صحة Windows والتجارب المحسّنة", ja: "Windows の正常性と最適化されたエクスペリエンス", pt: "Saúde e Experiências Otimizadas do Windows", zh: "Windows 运行状况和优化体验", es: "Experiencias optimizadas y de salud de Windows", de: "Windows-Integrität und optimierte Erfahrungen", fr: "Expériences Windows relatives à l’intégrité et à l’optimisation", tr: "Windows Sağlık ve İyileştirilmiş Deneyimler", tw: "Windows 健全狀況與最佳化體驗", uk: "Працездатність та оптимізовані можливості Windows", it: "Windows Health and Optimized Experiences")),
        ("TrkWks", t!("распределённое отслеживание ссылок", "distributed link tracking", ar: "تتبع الارتباط الموزع", ja: "分散リンク トラッキング", pt: "rastreamento de links distribuído", zh: "分布式链接跟踪", es: "seguimiento de vínculos distribuidos", de: "Nachverfolgung verteilter Verknüpfungen", fr: "Suivi des liens distribués", tr: "dağıtılmış bağlantı izleme", tw: "分散式連結追蹤", uk: "розподілене відстеження посилань", it: "rilevamento collegamenti distribuiti")),
        ("WSAIFabricSvc", t!("Windows AI Fabric (возможности Copilot+/Recall)", "Windows AI Fabric (Copilot+/Recall features)", ar: "Windows AI Fabric (ميزات Copilot+/Recall)", ja: "Windows AI Fabric (Copilot+/Recall の機能)", pt: "Windows AI Fabric (recursos do Copilot+/Recall)", zh: "Windows AI Fabric（Copilot+/Recall 功能）", es: "Windows AI Fabric (funciones de Copilot+/Recall)", de: "Windows AI Fabric (Funktionen von Copilot+/Recall)", fr: "Infrastructure IA Windows (fonctionnalités Copilot+/Recall)", tr: "Windows AI Fabric (Copilot+/Recall özellikleri)", tw: "Windows AI Fabric（Copilot+/Recall 功能）", uk: "Windows AI Fabric (можливості Copilot+/Recall)", it: "Windows AI Fabric (funzionalità Copilot+/Recall)")),
        // InventorySvc: rust-explorer's install already disables them with its own backup; PcaSvc stays on (older games)
    ]
}

// (key, value, DWORD data, what it does). A function, not a `const`: `t!` needs the language at run time.
pub(crate) fn regs() -> Vec<(&'static str, &'static str, u32, &'static str)> {
    vec![
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", 0, t!("телеметрия на минимуме", "telemetry to the minimum", ar: "بيانات تتبع الاستخدام عند الحد الأدنى", ja: "テレメトリを最小限に", pt: "telemetria no mínimo", zh: "遥测降到最低", es: "telemetría al mínimo", de: "Telemetrie auf das Minimum", fr: "Télémétrie réduite au minimum", tr: "telemetri en aza insin", tw: "遙測降至最低", uk: "телеметрія на мінімумі", it: "telemetria al minimo")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection", "DoNotShowFeedbackNotifications", 1, t!("без всплывающих запросов отзывов", "no feedback pop-ups", ar: "لا نوافذ منبثقة للملاحظات", ja: "フィードバックのポップアップなし", pt: "sem pop-ups de comentários", zh: "不弹出反馈请求", es: "sin ventanas de comentarios", de: "keine Feedback-Popups", fr: "Aucune fenêtre contextuelle de commentaires", tr: "geri bildirim pencereleri açılmasın", tw: "不顯示意見反應彈出視窗", uk: "без спливних запитів відгуків", it: "nessun popup di feedback")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", 1, t!("Copilot выключен", "Copilot off", ar: "Copilot متوقف", ja: "Copilot を無効化", pt: "Copilot desligado", zh: "关闭 Copilot", es: "Copilot apagado", de: "Copilot aus", fr: "Copilot désactivé", tr: "Copilot kapalı", tw: "關閉 Copilot", uk: "Copilot вимкнено", it: "Copilot disattivato")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis", 1, t!("Recall: без снимков экрана", "Recall: no snapshots of your screen", ar: "Recall: لا لقطات لشاشتك", ja: "Recall: 画面のスナップショットを保存しない", pt: "Recall: sem capturas da tela", zh: "Recall：不截取屏幕快照", es: "Recall: sin capturas de tu pantalla", de: "Recall: keine Schnappschüsse Ihres Bildschirms", fr: "Recall : aucune capture de votre écran", tr: "Recall ekran görüntüsü almasın", tw: "Recall：不擷取螢幕快照", uk: "Recall: без знімків екрана", it: "Recall: nessuno snapshot dello schermo")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableWindowsConsumerFeatures", 1, t!("без предложенных и навязанных приложений", "no suggested/promoted apps", ar: "لا تطبيقات مقترحة/مروّجة", ja: "おすすめアプリやプロモーション アプリなし", pt: "sem apps sugeridos/promovidos", zh: "不推荐或预装推广应用", es: "sin aplicaciones sugeridas/promocionadas", de: "keine vorgeschlagenen/beworbenen Apps", fr: "Aucune application suggérée ou mise en avant", tr: "önerilen/tanıtılan uygulama yok", tw: "不顯示建議或推廣應用程式", uk: "без рекомендованих і нав'язаних програм", it: "nessuna app suggerita/promossa")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableCloudOptimizedContent", 1, t!("без контента из облака", "no cloud-driven content", ar: "لا محتوى مدفوع سحابيًا", ja: "クラウド配信のコンテンツなし", pt: "sem conteúdo da nuvem", zh: "不加载云端内容", es: "sin contenido desde la nube", de: "keine cloudbasierten Inhalte", fr: "Aucun contenu provenant du cloud", tr: "buluttan gelen içerik yok", tw: "不載入雲端內容", uk: "без хмарного вмісту", it: "nessun contenuto gestito dal cloud")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableSoftLanding", 1, t!("без советов и подсказок Windows", "no Windows tips and tricks", ar: "لا تلميحات وحيل Windows", ja: "Windows のヒントなし", pt: "sem dicas do Windows", zh: "不显示 Windows 提示和技巧", es: "sin consejos y trucos de Windows", de: "keine Windows-Tipps und -Tricks", fr: "Aucun conseil ni astuce Windows", tr: "Windows ipucu ve numaraları yok", tw: "不顯示 Windows 提示與技巧", uk: "без порад і підказок Windows", it: "nessun suggerimento o trucco di Windows")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo", "DisabledByGroupPolicy", 1, t!("без рекламного идентификатора", "no advertising ID", ar: "لا معرّف إعلانات", ja: "広告 ID なし", pt: "sem ID de publicidade", zh: "不使用广告 ID", es: "sin id. de publicidad", de: "keine Werbe-ID", fr: "Aucun identifiant publicitaire", tr: "reklam kimliği yok", tw: "停用廣告識別碼", uk: "без рекламного ідентифікатора", it: "nessun ID pubblicità")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\System", "EnableActivityFeed", 0, t!("без истории действий (временная шкала)", "no activity history (Timeline)", ar: "لا سجل نشاط (المخطط الزمني)", ja: "アクティビティ履歴 (タイムライン) なし", pt: "sem histórico de atividades (Linha do Tempo)", zh: "无活动历史记录（时间线）", es: "sin historial de actividad (Escala de tiempo)", de: "kein Aktivitätsverlauf (Zeitleiste)", fr: "Aucun historique des activités (Chronologie)", tr: "etkinlik geçmişi (Zaman Çizelgesi) yok", tw: "停用活動歷程記錄（時間軸）", uk: "без історії дій (часова шкала)", it: "nessuna cronologia attività (Sequenza temporale)")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", 0, t!("история действий остаётся локальной", "activity history stays local", ar: "يبقى سجل النشاط محليًا", ja: "アクティビティ履歴をローカルにのみ保持", pt: "histórico de atividades fica local", zh: "活动历史仅保存在本地", es: "el historial de actividad se queda en el equipo", de: "Der Aktivitätsverlauf bleibt lokal", fr: "L’historique des activités reste sur cet appareil", tr: "etkinlik geçmişi yerel kalır", tw: "活動歷程記錄僅保留於本機", uk: "історія дій залишається локальною", it: "la cronologia attività resta in locale")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\GameDVR", "AllowGameDVR", 0, t!("фоновая запись Game Bar выключена", "Game Bar background capture off", ar: "إيقاف الالتقاط في خلفية Game Bar", ja: "Game Bar のバックグラウンド録画を無効化", pt: "captura em segundo plano do Game Bar desligada", zh: "关闭 Game Bar 后台录制", es: "captura en segundo plano de Game Bar apagada", de: "Hintergrundaufnahme der Game Bar aus", fr: "Capture en arrière-plan de la Game Bar désactivée", tr: "Game Bar arka plan kaydı kapalı", tw: "關閉 Game Bar 背景錄製", uk: "фоновий запис Game Bar вимкнено", it: "acquisizione in background di Game Bar disattivata")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Edge", "StartupBoostEnabled", 0, t!("Edge не подгружается при входе", "Edge does not preload at sign-in", ar: "لا يُحمّل Edge مسبقًا عند تسجيل الدخول", ja: "サインイン時に Edge を先読みしない", pt: "o Edge não é pré-carregado ao entrar", zh: "登录时不预加载 Edge", es: "Edge no se precarga al iniciar sesión", de: "Edge lädt sich bei der Anmeldung nicht vor", fr: "Edge ne se précharge pas à la connexion", tr: "Edge oturum açınca önceden yüklenmez", tw: "登入時不預先載入 Edge", uk: "Edge не завантажується заздалегідь під час входу", it: "Edge non si precarica all'accesso")),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Edge", "BackgroundModeEnabled", 0, t!("Edge не работает после закрытия", "Edge does not run after it is closed", ar: "لا يعمل Edge بعد إغلاقه", ja: "閉じた後に Edge を実行しない", pt: "o Edge não continua após fechar", zh: "关闭 Edge 后不后台运行", es: "Edge no sigue en marcha tras cerrarlo", de: "Edge läuft nach dem Schließen nicht weiter", fr: "Edge ne s’exécute pas après sa fermeture", tr: "Edge kapatılınca çalışmaya devam etmez", tw: "關閉 Edge 後不在背景執行", uk: "Edge не працює у фоні після закриття", it: "Edge non resta in esecuzione dopo la chiusura")),
        (r"HKCU\Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", 1, t!("без веб-результатов в поиске", "no web results in search", ar: "لا نتائج ويب في البحث", ja: "検索に Web の結果を出さない", pt: "sem resultados da web na pesquisa", zh: "搜索中不显示网络结果", es: "sin resultados web en la búsqueda", de: "keine Webergebnisse in der Suche", fr: "Aucun résultat Web dans la recherche", tr: "aramada web sonuçları yok", tw: "搜尋中不顯示網頁結果", uk: "без вебрезультатів у пошуку", it: "nessun risultato Web nella ricerca")),
        (r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SilentInstalledAppsEnabled", 0, t!("без приложений, установленных без спроса", "no apps installed behind your back", ar: "لا تطبيقات تُثبّت دون علمك", ja: "無断でインストールされるアプリなし", pt: "sem apps instalados pelas suas costas", zh: "不在后台偷偷安装应用", es: "sin aplicaciones instaladas a tus espaldas", de: "keine heimlich installierten Apps", fr: "Aucune application installée à votre insu", tr: "arkandan uygulama yüklenmez", tw: "不在背景偷偷安裝應用程式", uk: "без програм, установлених без дозволу", it: "nessuna app installata a tua insaputa")),
        (r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "PreInstalledAppsEnabled", 0, t!("без предустановленных навязанных приложений", "no pre-installed promoted apps", ar: "لا تطبيقات مروّجة مثبتة مسبقًا", ja: "プリインストールされたプロモーション アプリなし", pt: "sem apps promovidos pré-instalados", zh: "不预装推广应用", es: "sin aplicaciones promocionadas preinstaladas", de: "keine vorinstallierten beworbenen Apps", fr: "Aucune application mise en avant préinstallée", tr: "önceden yüklenmiş tanıtım uygulamaları yok", tw: "不預先安裝推廣應用程式", uk: "без попередньо встановлених нав'язаних програм", it: "nessuna app promossa preinstallata")),
        (r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "OemPreInstalledAppsEnabled", 0, t!("без навязанных приложений от OEM", "no OEM promoted apps", ar: "لا تطبيقات مروّجة من OEM", ja: "OEM のプロモーション アプリなし", pt: "sem apps promovidos do OEM", zh: "不预装 OEM 推广应用", es: "sin aplicaciones promocionadas del fabricante", de: "keine vom OEM beworbenen Apps", fr: "Aucune application mise en avant par le fabricant", tr: "üretici tanıtım uygulamaları yok", tw: "不預先安裝 OEM 推廣應用程式", uk: "без нав'язаних програм від OEM", it: "nessuna app promossa dal produttore")),
        (r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SystemPaneSuggestionsEnabled", 0, t!("без рекламы в меню «Пуск»", "no ads in Start", ar: "لا إعلانات في ابدأ", ja: "スタート メニューの広告なし", pt: "sem anúncios no menu Iniciar", zh: "开始菜单无广告", es: "sin anuncios en Inicio", de: "keine Werbung im Startmenü", fr: "Aucune publicité dans Démarrer", tr: "Başlat'ta reklam yok", tw: "開始功能表無廣告", uk: "без реклами в меню «Пуск»", it: "nessuna pubblicità in Start")),
        (r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338388Enabled", 0, t!("без предложений в меню «Пуск»", "no suggestions in Start", ar: "لا اقتراحات في ابدأ", ja: "スタート メニューのおすすめなし", pt: "sem sugestões no menu Iniciar", zh: "开始菜单无建议", es: "sin sugerencias en Inicio", de: "keine Vorschläge im Startmenü", fr: "Aucune suggestion dans Démarrer", tr: "Başlat'ta öneri yok", tw: "開始功能表無建議", uk: "без пропозицій у меню «Пуск»", it: "nessun suggerimento in Start")),
        (r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338389Enabled", 0, t!("без советов и предложений", "no tips and suggestions", ar: "لا تلميحات واقتراحات", ja: "ヒントやおすすめなし", pt: "sem dicas e sugestões", zh: "无提示和建议", es: "sin consejos ni sugerencias", de: "keine Tipps und Vorschläge", fr: "Aucun conseil ni suggestion", tr: "ipucu ve öneri yok", tw: "無提示與建議", uk: "без порад і пропозицій", it: "nessun consiglio o suggerimento")),
        (r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-353694Enabled", 0, t!("без предложений в Параметрах", "no suggestions in Settings", ar: "لا اقتراحات في الإعدادات", ja: "設定のおすすめなし", pt: "sem sugestões nas Configurações", zh: "设置中无建议", es: "sin sugerencias en Configuración", de: "keine Vorschläge in den Einstellungen", fr: "Aucune suggestion dans Paramètres", tr: "Ayarlar'da öneri yok", tw: "設定中無建議", uk: "без пропозицій у Параметрах", it: "nessun suggerimento in Impostazioni")),
        (r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-353696Enabled", 0, t!("без предложений в Параметрах", "no suggestions in Settings", ar: "لا اقتراحات في الإعدادات", ja: "設定のおすすめなし", pt: "sem sugestões nas Configurações", zh: "设置中无建议", es: "sin sugerencias en Configuración", de: "keine Vorschläge in den Einstellungen", fr: "Aucune suggestion dans Paramètres", tr: "Ayarlar'da öneri yok", tw: "設定中無建議", uk: "без пропозицій у Параметрах", it: "nessun suggerimento in Impostazioni")),
        (r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "RotatingLockScreenOverlayEnabled", 0, t!("без рекламы на экране блокировки", "no ads on the lock screen", ar: "لا إعلانات على شاشة القفل", ja: "ロック画面の広告なし", pt: "sem anúncios na tela de bloqueio", zh: "锁屏界面无广告", es: "sin anuncios en la pantalla de bloqueo", de: "keine Werbung auf dem Sperrbildschirm", fr: "Aucune publicité sur l’écran de verrouillage", tr: "kilit ekranında reklam yok", tw: "鎖定畫面無廣告", uk: "без реклами на екрані блокування", it: "nessuna pubblicità nella schermata di blocco")),
    ]
}

// ---------- optional groups ----------

/// Updater services of non-browser apps; winget updates the apps instead.
pub(crate) fn upd_services() -> Vec<(&'static str, &'static str)> {
    vec![
        ("AdobeARMservice", t!("Обновлятор Adobe Acrobat", "Adobe Acrobat updater", ar: "أداة تحديث Adobe Acrobat", ja: "Adobe Acrobat のアップデーター", pt: "Atualizador do Adobe Acrobat", zh: "Adobe Acrobat 更新程序", es: "actualizador de Adobe Acrobat", de: "Adobe-Acrobat-Updater", fr: "Programme de mise à jour d’Adobe Acrobat", tr: "Adobe Acrobat güncelleyici", tw: "Adobe Acrobat 更新程式", uk: "Засіб оновлення Adobe Acrobat", it: "Updater di Adobe Acrobat")),
        ("AdobeUpdateService", t!("Обновлятор Adobe", "Adobe updater", ar: "أداة تحديث Adobe", ja: "Adobe のアップデーター", pt: "Atualizador da Adobe", zh: "Adobe 更新程序", es: "actualizador de Adobe", de: "Adobe-Updater", fr: "Programme de mise à jour d’Adobe", tr: "Adobe güncelleyici", tw: "Adobe 更新程式", uk: "Засіб оновлення Adobe", it: "Updater di Adobe")),
        ("AGSService", t!("Проверка подлинности Adobe", "Adobe Genuine Software check", ar: "فحص Adobe Genuine Software", ja: "Adobe 正規品チェック", pt: "Verificação de software genuíno da Adobe", zh: "Adobe 正版软件检查", es: "comprobación de software original de Adobe", de: "Adobe-Echtheitsprüfung", fr: "Vérification des logiciels Adobe authentiques", tr: "Adobe Genuine Software kontrolü", tw: "Adobe 正版軟體檢查", uk: "Перевірка автентичності Adobe", it: "Verifica Adobe Genuine Software")),
        ("AGMService", t!("Монитор подлинности Adobe", "Adobe Genuine Monitor", ar: "Adobe Genuine Monitor", ja: "Adobe 正規品モニター", pt: "Monitor de genuinidade da Adobe", zh: "Adobe 正版监视器", es: "Adobe Genuine Monitor", de: "Adobe-Echtheitsüberwachung", fr: "Moniteur Adobe Genuine", tw: "Adobe 正版監視器", uk: "Монітор автентичності Adobe", it: "Adobe Genuine Monitor")),
        ("MozillaMaintenance", t!("Обслуживание Mozilla (Firefox обновляется сам, пока запущен)", "Mozilla maintenance (Firefox still updates itself while it runs)", ar: "صيانة Mozilla (لا يزال Firefox يحدّث نفسه أثناء تشغيله)", ja: "Mozilla メンテナンス (Firefox は実行中に自身を更新します)", pt: "Manutenção da Mozilla (o Firefox ainda se atualiza enquanto está aberto)", zh: "Mozilla 维护服务（Firefox 运行时仍会自行更新）", es: "mantenimiento de Mozilla (Firefox se sigue actualizando mientras está abierto)", de: "Mozilla-Wartung (Firefox aktualisiert sich selbst, solange er läuft)", fr: "Maintenance Mozilla (Firefox continue de se mettre à jour pendant son exécution)", tr: "Mozilla bakım hizmeti (Firefox çalışırken kendini günceller)", tw: "Mozilla 維護服務（Firefox 執行時仍會自行更新）", uk: "Обслуговування Mozilla (Firefox і далі оновлюється сам, поки запущений)", it: "Manutenzione di Mozilla (Firefox si aggiorna comunque da solo mentre è in esecuzione)")),
        ("dbupdate", t!("Обновлятор Dropbox", "Dropbox updater", ar: "أداة تحديث Dropbox", ja: "Dropbox のアップデーター", pt: "Atualizador do Dropbox", zh: "Dropbox 更新程序", es: "actualizador de Dropbox", de: "Dropbox-Updater", fr: "Programme de mise à jour de Dropbox", tr: "Dropbox güncelleyici", tw: "Dropbox 更新程式", uk: "Засіб оновлення Dropbox", it: "Updater di Dropbox")),
        ("dbupdatem", t!("Обновлятор Dropbox", "Dropbox updater", ar: "أداة تحديث Dropbox", ja: "Dropbox のアップデーター", pt: "Atualizador do Dropbox", zh: "Dropbox 更新程序", es: "actualizador de Dropbox", de: "Dropbox-Updater", fr: "Programme de mise à jour de Dropbox", tr: "Dropbox güncelleyici", tw: "Dropbox 更新程式", uk: "Засіб оновлення Dropbox", it: "Updater di Dropbox")),
        ("ccleaner", t!("Обновлятор CCleaner", "CCleaner updater", ar: "أداة تحديث CCleaner", ja: "CCleaner のアップデーター", pt: "Atualizador do CCleaner", zh: "CCleaner 更新程序", es: "actualizador de CCleaner", de: "CCleaner-Updater", fr: "Programme de mise à jour de CCleaner", tr: "CCleaner güncelleyici", tw: "CCleaner 更新程式", uk: "Засіб оновлення CCleaner", it: "Updater di CCleaner")),
        ("ccleanerm", t!("Обновлятор CCleaner", "CCleaner updater", ar: "أداة تحديث CCleaner", ja: "CCleaner のアップデーター", pt: "Atualizador do CCleaner", zh: "CCleaner 更新程序", es: "actualizador de CCleaner", de: "CCleaner-Updater", fr: "Programme de mise à jour de CCleaner", tr: "CCleaner güncelleyici", tw: "CCleaner 更新程式", uk: "Засіб оновлення CCleaner", it: "Updater di CCleaner")),
    ]
}

/// Scheduled tasks whose path starts with one of these (case ignored).
pub(crate) const UPD_TASKS: &[&str] = &[
    r"\Adobe Acrobat Update Task",
    r"\AdobeGCInvoker",
    r"\Mozilla\Firefox Background Update",
    r"\Mozilla\Firefox Default Browser Agent",
    r"\DropboxUpdateTaskMachine",
    r"\CCleaner Update",
    r"\CCleanerSkipUAC",
    r"\Opera scheduled Autoupdate",
    r"\Opera GX scheduled Autoupdate",
    r"\Opera scheduled assistant Autoupdate",
    r"\AppleSoftwareUpdate",
    r"\OneDrive Standalone Update Task",
    r"\OneDrive Reporting Task",
    r"\ZoomUpdateTask",
];

pub(crate) const WINGET_TASK: &str = r"\WinRust\Update apps";

pub(crate) const DEF_PROCS: &[&str] = &["cargo.exe", "rustc.exe"];

pub(crate) const HOSTS_BEGIN: &str = "# >>> WinRust DNS block >>>";
pub(crate) const HOSTS_END: &str = "# <<< WinRust DNS block <<<";

/// Ad and tracker hosts. No Microsoft domains: Defender reports hosts entries for them as SettingsModifier:Win32/HostsFileHijack.
pub(crate) const BLOCK: &[&str] = &[
    "doubleclick.net", "ad.doubleclick.net", "static.doubleclick.net", "stats.g.doubleclick.net", "googleads.g.doubleclick.net",
    "pubads.g.doubleclick.net", "securepubads.g.doubleclick.net", "cm.g.doubleclick.net", "googleadservices.com", "www.googleadservices.com",
    "pagead2.googlesyndication.com", "tpc.googlesyndication.com", "adservice.google.com", "partner.googleadservices.com",
    "google-analytics.com", "www.google-analytics.com", "ssl.google-analytics.com", "analytics.google.com", "googletagservices.com",
    "www.googletagservices.com", "app-measurement.com", "adnxs.com", "ib.adnxs.com", "secure.adnxs.com", "acdn.adnxs.com",
    "ads.yahoo.com", "analytics.yahoo.com", "advertising.com", "ads.pubmatic.com", "image6.pubmatic.com", "simage2.pubmatic.com",
    "ads.rubiconproject.com", "fastlane.rubiconproject.com", "pixel.rubiconproject.com", "openx.net", "us-ads.openx.net",
    "rtb.openx.net", "criteo.com", "static.criteo.net", "bidder.criteo.com", "dis.criteo.com", "taboola.com", "cdn.taboola.com",
    "trc.taboola.com", "outbrain.com", "widgets.outbrain.com", "log.outbrain.com", "amazon-adsystem.com", "aax.amazon-adsystem.com",
    "c.amazon-adsystem.com", "s.amazon-adsystem.com", "adsrvr.org", "match.adsrvr.org", "insight.adsrvr.org", "casalemedia.com",
    "as.casalemedia.com", "smartadserver.com", "www.smartadserver.com", "moatads.com", "z.moatads.com", "px.moatads.com",
    "scorecardresearch.com", "sb.scorecardresearch.com", "b.scorecardresearch.com", "quantserve.com", "pixel.quantserve.com",
    "quantcount.com", "hotjar.com", "static.hotjar.com", "script.hotjar.com", "vars.hotjar.com", "mouseflow.com", "cdn.mouseflow.com",
    "crazyegg.com", "script.crazyegg.com", "mixpanel.com", "api.mixpanel.com", "cdn.mxpnl.com", "segment.io", "api.segment.io",
    "cdn.segment.com", "amplitude.com", "api.amplitude.com", "api2.amplitude.com", "branch.io", "api2.branch.io", "app.adjust.com",
    "adjust.com", "appsflyer.com", "t.appsflyer.com", "inapps.appsflyer.com", "adcolony.com", "ads30.adcolony.com", "unityads.unity3d.com",
    "auction.unityads.unity3d.com", "applovin.com", "ms.applovin.com", "rt.applovin.com", "mopub.com", "ads.mopub.com", "inmobi.com",
    "chartboost.com", "live.chartboost.com", "vungle.com", "api.vungle.com", "yieldmo.com", "sharethrough.com", "btlr.sharethrough.com",
    "33across.com", "ssc.33across.com", "media.net", "contextual.media.net", "zedo.com", "revcontent.com", "trends.revcontent.com",
    "mgid.com", "servicer.mgid.com", "propellerads.com", "popads.net", "popcash.net", "exoclick.com", "syndication.exoclick.com",
    "adform.net", "track.adform.net", "serving-sys.com", "bs.serving-sys.com", "flashtalking.com", "servedby.flashtalking.com",
    "bluekai.com", "tags.bluekai.com", "krxd.net", "cdn.krxd.net", "demdex.net", "dpm.demdex.net", "everesttech.net",
    "omtrdc.net", "2o7.net", "tapad.com", "addthis.com", "s7.addthis.com", "sharethis.com", "w.sharethis.com", "ads.tiktok.com",
    "analytics.tiktok.com", "ads-api.tiktok.com", "an.facebook.com", "pixel.facebook.com", "ads.linkedin.com", "px.ads.linkedin.com",
    "ads.twitter.com", "static.ads-twitter.com", "ads-api.twitter.com", "analytics.twitter.com", "ads.reddit.com", "events.reddit.com",
    "ads.pinterest.com", "ct.pinterest.com", "an.yandex.ru", "mc.yandex.ru", "adfox.yandex.ru", "ads.adfox.ru", "top-fwz1.mail.ru",
    "ad.mail.ru", "rs.mail.ru", "counter.yadro.ru", "ssp.rambler.ru", "kraken.rambler.ru",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Group {
    Base,
    Updaters,
    Defender,
    Ntfs,
    Dns,
    Background,
    Vbs,
}

impl Group {
    pub(crate) fn parse(s: &str) -> Option<Group> {
        Some(match s.to_ascii_lowercase().as_str() {
            "updaters" => Group::Updaters,
            "defender" => Group::Defender,
            "ntfs" => Group::Ntfs,
            "dns" => Group::Dns,
            "background" => Group::Background,
            "vbs" => Group::Vbs,
            _ => return None,
        })
    }
    pub(crate) fn file(self) -> &'static str {
        match self {
            Group::Base => "undo.txt",
            Group::Updaters => "undo-updaters.txt",
            Group::Defender => "undo-defender.txt",
            Group::Ntfs => "undo-ntfs.txt",
            Group::Dns => "undo-dns.txt",
            Group::Background => "undo-background.txt",
            Group::Vbs => "undo-vbs.txt",
        }
    }
}

