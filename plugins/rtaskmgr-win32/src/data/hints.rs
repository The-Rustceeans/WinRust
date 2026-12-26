use crate::{store::RuleAct, sys};
use std::collections::HashMap;
use super::{CRITICAL, Data, Proc, group_key};

impl Data {
    pub(super) fn apply_rules(&mut self, step: u32) -> Vec<String> {
        let mut notes: Vec<String> = vec![];
        for ri in 0..self.rules.len() {
            let rule = self.rules[ri].clone();
            for p in self.procs.iter().filter(|p| rule.matches(&p.name)) {
                if let RuleAct::Priority(class) = rule.act {
                    if !CRITICAL.contains(&p.name.to_lowercase().as_str()) && sys::ensure_priority(p.pid, &p.name, class) {
                        self.rules[ri].hits += 1;
                    }
                    continue;
                }
                // An explicit priority takes precedence over the CPU-threshold lowering rule.
                if rule.act == RuleAct::Lower && self.rules.iter().any(|r| matches!(r.act, RuleAct::Priority(_)) && r.matches(&p.name)) {
                    self.rule_cnt.remove(&(ri, p.pid));
                    continue;
                }
                if p.cpu > rule.cpu && !CRITICAL.contains(&p.name.to_lowercase().as_str()) {
                    let c = self.rule_cnt.entry((ri, p.pid)).or_insert(0);
                    *c += step;
                    if *c >= rule.secs {
                        *c = 0;
                        match rule.act {
                            RuleAct::Priority(_) => unreachable!(),
                            RuleAct::Lower => {
                                let now = sys::priority_name(p.pid); // «Низкий» уже ниже: не повышать
                                if now != sys::PRIORITIES[0].0 && now != sys::PRIORITIES[1].0 && sys::set_priority(p.pid, sys::PRIORITIES[1].1) {
                                    notes.push(tf!("Правило: «{}» (PID {}) грузил ЦП > {:.0}% — приоритет понижен", "Rule: '{}' (PID {}) used CPU > {:.0}% - priority lowered", ar: "القاعدة: «{}» (PID {}) استخدم CPU > {:.0}% - خُفضت الأولوية", ja: "ルール: '{}' (PID {}) が CPU {:.0}% 超を使用 - 優先度を下げました", pt: "Regra: '{}' (PID {}) usou CPU > {:.0}% - prioridade reduzida", zh: "规则：「{}」（PID {}）CPU 占用超过 {:.0}%——已降低优先级", es: "Regla: «{}» (PID {}) usó CPU > {:.0}%; prioridad reducida", de: "Regel: „{}“ (PID {}) hat CPU > {:.0} % genutzt - Priorität gesenkt", fr: "Règle : la priorité de '{}' (PID {}) a été réduite après une utilisation du processeur > { :.0} %", tr: "Kural: '{}' (PID {}) CPU'yu %{:.0} kullandı; önceliği düşürüldü", tw: "規則：「{}」（PID {}）的 CPU 使用率超過 {:.0}%——已降低優先順序", uk: "Правило: «{}» (PID {}) навантажував ЦП > {:.0}% — пріоритет знижено", it: "Regola: '{}' (PID {}) ha usato la CPU > {:.0}% - priorità abbassata", p.name, p.pid, rule.cpu));
                                    self.rules[ri].hits += 1;
                                }
                            }
                            RuleAct::Notify => {
                                notes.push(tf!("«{}» (PID {}) грузит ЦП больше {:.0}% уже {} с", "'{}' (PID {}) has used more than {:.0}% CPU for {} s", ar: "«{}» (PID {}) استخدم أكثر من {:.0}% من CPU لمدة {} ث", ja: "'{}' (PID {}) が CPU を {:.0}% 超、{} 秒間使用しています", pt: "'{}' (PID {}) usa mais de {:.0}% da CPU há {} s", zh: "「{}」（PID {}）已占用超过 {:.0}% 的 CPU，持续 {} 秒", es: "«{}» (PID {}) ha usado más del {:.0}% de CPU durante {} s", de: "„{}“ (PID {}) hat mehr als {:.0} % CPU für {} s genutzt", fr: "'{}' (PID {}) a utilisé plus de { :.0} % du processeur pendant {} s", tr: "'{}' (PID {}) CPU'yu %{:.0} üzerinde {} sn kullandı", tw: "「{}」（PID {}）的 CPU 使用率已超過 {:.0}% 達 {} 秒", uk: "«{}» (PID {}) навантажує ЦП понад {:.0}% уже {} с", it: "'{}' (PID {}) usa più del {:.0}% della CPU da {} s", p.name, p.pid, rule.cpu, rule.secs));
                                self.rules[ri].hits += 1;
                            }
                        }
                    }
                } else {
                    self.rule_cnt.remove(&(ri, p.pid));
                }
            }
        }
        notes
    }

    /// Главный потребитель ЦП по среднему за 30 с: «имя (N%)».
    pub(super) fn top_consumer(&self) -> String {
        let mut g: HashMap<String, (String, f32)> = HashMap::new();
        for p in &self.procs {
            let e = g.entry(group_key(&p.name)).or_insert((p.name.clone(), 0.0));
            e.1 += p.avg;
        }
        g.into_values().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(String::new(), |(n, v)| format!("{n} ({v:.0}%)"))
    }

    /// Подсказки «что сейчас тормозит» по текущим данным.
    pub fn hints(&self) -> Vec<String> {
        let mut out = vec![];
        let mut groups: HashMap<String, Vec<&Proc>> = HashMap::new();
        for p in &self.procs {
            groups.entry(group_key(&p.name)).or_default().push(p);
        }
        let disp = |g: &[&Proc]| if g.len() > 1 { tf!("{} ({} шт.)", "{} ({} pcs)", ar: "{} ({} قطعة)", ja: "{} ({} 個)", pt: "{} ({} un.)", zh: "{}（{} 个）", es: "{} ({} uds.)", de: "{} ({} Stk.)", fr: "{} ({})", tr: "{} ({} adet)", tw: "{}（{} 個）", uk: "{} ({} шт.)", it: "{} ({} pz)", g[0].name, g.len()) } else { g[0].name.clone() };
        let avg = |g: &Vec<&Proc>| g.iter().map(|p| p.avg).sum::<f32>();
        let mut gs: Vec<&Vec<&Proc>> = groups.values().collect();
        gs.sort_by(|a, b| avg(b).total_cmp(&avg(a)));
        for g in gs.iter().take(3) {
            let (a, now): (f32, f32) = (avg(g), g.iter().map(|p| p.cpu).sum());
            if a >= 8.0 {
                let mut t = tf!("ЦП: «{}» занимает в среднем {a:.0}% за последние 30 с (сейчас {now:.0}%).", "CPU: '{}' averages {a:.0}% over the last 30 s (now {now:.0}%).", ar: "CPU: متوسط «{}» هو {a:.0}% خلال آخر 30 ثانية (الآن {now:.0}%).", ja: "CPU: '{}' は直近 30 秒の平均で {a:.0}% を使用 (現在 {now:.0}%)。", pt: "CPU: '{}' usa em média {a:.0}% nos últimos 30 s (agora {now:.0}%).", zh: "CPU：「{}」最近 30 秒平均 {a:.0}%（当前 {now:.0}%）。", es: "CPU: «{}» promedia {a:.0}% en los últimos 30 s (ahora {now:.0}%).", de: "CPU: „{}“ liegt in den letzten 30 s im Durchschnitt bei {a:.0} % (jetzt {now:.0} %).", fr: "Processeur : '{}' a une moyenne de {a :.0} % sur les 30 dernières s (actuellement {now :.0} %).", tr: "CPU: '{}' son 30 sn ortalaması %{a:.0} (şimdi %{now:.0}).", tw: "CPU：「{}」過去 30 秒平均為 {a:.0}%（目前 {now:.0}%）。", uk: "ЦП: «{}» займає в середньому {a:.0}% за останні 30 с (зараз {now:.0}%).", it: "CPU: '{}' ha una media del {a:.0}% negli ultimi 30 s (ora {now:.0}%).", disp(g));
                if g[0].name.eq_ignore_ascii_case("svchost.exe") {
                    let top = g.iter().max_by(|x, y| x.avg.total_cmp(&y.avg)).unwrap();
                    if let Some(s) = self.svc_pids.get(&top.pid) {
                        t += &tf!(" Самый занятый svchost (PID {}) держит службы: {}.", " The busiest svchost (PID {}) hosts services: {}.", ar: " يستضيف svchost الأكثر انشغالًا (PID {}) الخدمات: {}.", ja: " 最も負荷の高い svchost (PID {}) のサービス: {}。", pt: " O svchost mais ocupado (PID {}) hospeda os serviços: {}.", zh: " 最繁忙的 svchost（PID {}）承载了这些服务：{}。", es: " El svchost más ocupado (PID {}) aloja los servicios: {}.", de: " Der aktivste svchost (PID {}) hostet die Dienste: {}.", fr: " Le svchost le plus actif (PID {}) héberge les services : {}.", tr: " En yoğun svchost (PID {}) şu hizmetleri barındırıyor: {}.", tw: " 最忙碌的 svchost（PID {}）承載的服務：{}。", uk: " Найбільш завантажений svchost (PID {}) утримує служби: {}.", it: " L'svchost più impegnato (PID {}) ospita i servizi: {}.", top.pid, s.iter().take(5).cloned().collect::<Vec<_>>().join(", "));
                    }
                }
                out.push(t);
            }
        }
        if self.mem_pct >= 80.0 {
            gs.sort_by_key(|g| std::cmp::Reverse(g.iter().map(|p| p.mem).sum::<u64>()));
            let top: Vec<String> = gs.iter().take(3).map(|g| format!("{} — {}", disp(g), crate::ui::fmt_mem(g.iter().map(|p| p.mem).sum()))).collect();
            out.push(tf!("Память занята на {:.0}%. Больше всего у: {}.", "Memory is {:.0}% used. Biggest users: {}.", ar: "الذاكرة مستخدمة بنسبة {:.0}%. أكبر المستخدمين: {}.", ja: "メモリ使用率 {:.0}%。使用量の多いもの: {}。", pt: "Memória {:.0}% em uso. Maiores consumidores: {}.", zh: "内存已使用 {:.0}%。占用最多的进程：{}。", es: "La memoria está usada al {:.0}%. Los que más usan: {}.", de: "Der Arbeitsspeicher ist zu {:.0} % belegt. Größte Verbraucher: {}.", fr: "La mémoire est utilisée à { :.0} %. Principaux consommateurs : {}.", tr: "Belleğin %{:.0} kadarı kullanımda. En büyük kullanıcılar: {}.", tw: "記憶體已使用 {:.0}%。佔用最多者：{}。", uk: "Пам'ять зайнята на {:.0}%. Найбільше у: {}.", it: "La memoria è usata al {:.0}%. Chi ne usa di più: {}.", self.mem_pct, top.join("; ")));
        }
        let io = self.sample.disk_read + self.sample.disk_write;
        if io > 150.0 * 1_048_576.0 || self.sample.disk_active > 90.0 {
            out.push(tf!("Диск загружен на {:.0}% (чтение+запись {:.0} МБ/с).", "Disk is {:.0}% busy (read+write {:.0} MB/s).", ar: "القرص مشغول بنسبة {:.0}% (قراءة+كتابة {:.0} MB/s).", ja: "ディスクの使用率 {:.0}% (読み取り+書き込み {:.0} MB/秒)。", pt: "O disco está {:.0}% ocupado (leitura+gravação {:.0} MB/s).", zh: "磁盘忙碌 {:.0}%（读+写 {:.0} MB/s）。", es: "El disco está ocupado al {:.0}% (lectura+escritura {:.0} MB/s).", de: "Der Datenträger ist zu {:.0} % ausgelastet (Lesen+Schreiben {:.0} MB/s).", fr: "Le disque est actif à { :.0} % (lecture + écriture : { :.0} Mo/s).", tr: "Disk %{:.0} meşgul (okuma+yazma {:.0} MB/sn).", tw: "磁碟忙碌度 {:.0}%（讀寫合計 {:.0} MB/s）。", uk: "Диск завантажено на {:.0}% (читання+запис {:.0} МБ/с).", it: "Il disco è occupato al {:.0}% (lettura+scrittura {:.0} MB/s).", self.sample.disk_active, io / 1_048_576.0));
        }
        if self.etw.is_some() {
            gs.sort_by(|a, b| b.iter().map(|p| p.net).sum::<f64>().total_cmp(&a.iter().map(|p| p.net).sum::<f64>()));
            if let Some(g) = gs.first() {
                let n: f64 = g.iter().map(|p| p.net).sum();
                if n > 1_000_000.0 {
                    out.push(tf!("Сеть: «{}» передаёт {:.1} МБ/с — больше всех остальных.", "Network: '{}' moves {:.1} MB/s - more than any other.", ar: "الشبكة: «{}» ينقل {:.1} MB/s - أكثر من أي عملية أخرى.", ja: "ネットワーク: '{}' が {:.1} MB/秒を転送中 - 他のどれよりも多い。", pt: "Rede: '{}' transfere {:.1} MB/s - mais que qualquer outro.", zh: "网络：「{}」传输 {:.1} MB/s——比其他任何进程都多。", es: "Red: «{}» mueve {:.1} MB/s, más que ningún otro.", de: "Netzwerk: „{}“ überträgt {:.1} MB/s - mehr als jeder andere.", fr: "Réseau : '{}' transfère { :.1} Mo/s, plus que tout autre processus.", tr: "Ağ: '{}' {:.1} MB/sn aktarıyor; diğerlerinden fazla.", tw: "網路：「{}」傳輸速度達 {:.1} MB/s——高於其他所有處理程序。", uk: "Мережа: «{}» передає {:.1} МБ/с — більше за всіх інших.", it: "Rete: '{}' trasferisce {:.1} MB/s, più di chiunque altro.", disp(g), n / 1e6));
                }
            }
        }
        let high: Vec<String> = gs.iter().filter(|g| g.iter().any(|p| p.reasons.iter().any(|r| r.sev == 3))).map(|g| disp(g)).take(5).collect();
        if !high.is_empty() {
            out.push(tf!("Подозрительные процессы (высокая степень): {}. Наведите курсор на метку в колонке «Подозрительное» — там причина.", "Suspicious processes (high severity): {}. Hover the label in the 'Suspicious' column to see the reason.", ar: "عمليات مشبوهة (خطورة عالية): {}. مرّر المؤشر فوق التسمية في عمود «مشبوه» لمعرفة السبب.", ja: "不審なプロセス (重要度: 高): {}。「不審」列のラベルにカーソルを合わせると理由が表示されます。", pt: "Processos suspeitos (gravidade alta): {}. Passe o mouse sobre o rótulo na coluna 'Suspeito' para ver o motivo.", zh: "可疑进程（高严重性）：{}。将鼠标悬停在「可疑」列的标记上可查看原因。", es: "Procesos sospechosos (gravedad alta): {}. Pasa el puntero por la etiqueta de la columna «Sospechoso» para ver el motivo.", de: "Verdächtige Prozesse (hoher Schweregrad): {}. Zeigen Sie in der Spalte „Verdächtig“ auf die Markierung, um den Grund zu sehen.", fr: "Processus suspects (gravité élevée) : {}. Survolez l’étiquette dans la colonne « Suspect » pour voir la raison.", tr: "Şüpheli işlemler (yüksek önem): {}. Nedeni görmek için 'Şüpheli' sütunundaki etiketin üzerine gel.", tw: "可疑處理程序（高風險）：{}。將滑鼠游標停在「可疑」欄的標籤上可檢視原因。", uk: "Підозрілі процеси (високий ступінь): {}. Наведіть курсор на мітку в колонці «Підозріле» — там причина.", it: "Processi sospetti (gravità alta): {}. Passa il puntatore sull'etichetta nella colonna 'Sospetto' per vedere il motivo.", high.join(", ")));
        }
        if self.cpu_total > 90.0 {
            out.push(t!("ЦП почти полностью занят — отсортируйте процессы по ЦП, чтобы увидеть виновника.", "CPU is almost fully used - sort processes by CPU to see the culprit.", ar: "CPU مستخدم بالكامل تقريبًا - رتّب العمليات حسب CPU لمعرفة المتسبب.", ja: "CPU がほぼ使い切られています。CPU で並べ替えて原因を確認してください。", pt: "A CPU está quase toda em uso - ordene os processos por CPU para ver o culpado.", zh: "CPU 几乎满载——按 CPU 排序进程，找出占用最多的那个。", es: "La CPU está casi al máximo: ordena los procesos por CPU para ver al culpable.", de: "Die CPU ist fast vollständig ausgelastet - sortieren Sie die Prozesse nach CPU, um den Verursacher zu sehen.", fr: "Le processeur est presque entièrement utilisé : triez les processus par processeur pour trouver le responsable.", tr: "CPU neredeyse tamamen dolu; suçluyu bulmak için işlemleri CPU'ya göre sırala.", tw: "CPU 幾乎滿載——請依 CPU 排序處理程序以找出元兇。", uk: "ЦП майже повністю зайнятий — відсортуйте процеси за ЦП, щоб побачити винуватця.", it: "La CPU è usata quasi al massimo: ordina i processi per CPU per trovare il responsabile.").into());
        }
        for (pid, title) in &self.hung {
            let name = self.procs.iter().find(|p| p.pid == *pid).map_or_else(|| format!("PID {pid}"), |p| p.name.clone());
            out.push(tf!("Не отвечает: «{title}» ({name}). Окно зависло: подождите или снимите задачу на странице «Процессы».", "Not responding: '{title}' ({name}). The window hangs: wait or end the task on the 'Processes' page.", ar: "لا يستجيب: «{title}» ({name}). النافذة معلّقة: انتظر أو أنهِ المهمة في صفحة «العمليات».", ja: "応答なし: '{title}' ({name})。ウィンドウがハングしています。待つか、「プロセス」ページでタスクを終了してください。", pt: "Sem resposta: '{title}' ({name}). A janela travou: aguarde ou finalize a tarefa na página 'Processos'.", zh: "无响应：「{title}」（{name}）。窗口已挂起：请等待，或在「进程」页面结束该任务。", es: "No responde: «{title}» ({name}). La ventana está colgada: espera o finaliza la tarea en la página «Procesos».", de: "Reagiert nicht: „{title}“ ({name}). Das Fenster hängt: Warten Sie oder beenden Sie den Task auf der Seite „Prozesse“.", fr: "Ne répond pas : « {title} » ({name}). La fenêtre est bloquée : patientez ou terminez la tâche dans la page « Processus ».", tr: "Yanıt vermiyor: '{title}' ({name}). Pencere takıldı; bekle veya 'İşlemler' sayfasından görevi sonlandır.", tw: "沒有回應：「{title}」（{name}）。視窗已當掉：請稍候，或在「處理程序」頁面結束該工作。", uk: "Не відповідає: «{title}» ({name}). Вікно зависло: зачекайте або зніміть завдання на сторінці «Процеси».", it: "Non risponde: '{title}' ({name}). La finestra è bloccata: attendi oppure termina l'attività nella pagina 'Processi'."));
        }
        let drv = self.dpc_pct + self.intr_pct;
        if drv >= 5.0 {
            out.push(tf!("Драйверы заняли {:.1}% времени ЦП (DPC {:.1}%, прерывания {:.1}%; норма — до 2%). Так выглядит «драйвер тормозит систему»: трещит звук, дёргается мышь, проседают кадры. Чаще всего виноваты Wi-Fi/сеть, звук, видеодрайвер или USB: обновите их или отключайте по очереди в диспетчере устройств.", "Drivers took {:.1}% of CPU time (DPC {:.1}%, interrupts {:.1}%; normal is under 2%). This is what 'a driver slows the system down' looks like: crackling audio, jerky mouse, frame drops. Usually Wi-Fi/network, audio, graphics or USB drivers: update them or disable them one by one in Device Manager.", ar: "استغرقت برامج التشغيل {:.1}% من وقت CPU (DPC {:.1}%، والمقاطعات {:.1}%؛ الطبيعي أقل من 2%). هكذا يبدو «برنامج تشغيل يبطئ النظام»: صوت متقطع، وماوس متعثر، وانخفاض الإطارات. عادةً برامج تشغيل Wi-Fi/الشبكة أو الصوت أو الرسومات أو USB: حدّثها أو عطّلها واحدًا تلو الآخر في إدارة الأجهزة.", ja: "ドライバーが CPU 時間の {:.1}% を使用 (DPC {:.1}%、割り込み {:.1}%。正常値は 2% 未満)。これが「ドライバーがシステムを遅くする」状態です: 音が途切れる、マウスがぎこちない、フレーム落ち。多くは Wi-Fi/ネットワーク、オーディオ、グラフィックス、USB のドライバーが原因です。更新するか、デバイス マネージャーで 1 つずつ無効にしてください。", pt: "Os drivers consumiram {:.1}% do tempo da CPU (DPC {:.1}%, interrupções {:.1}%; o normal é menos de 2%). É assim que parece 'um driver deixa o sistema lento': áudio chiando, mouse travando, queda de quadros. Em geral são drivers de Wi-Fi/rede, áudio, vídeo ou USB: atualize-os ou desative-os um a um no Gerenciador de Dispositivos.", zh: "驱动程序占用了 {:.1}% 的 CPU 时间（DPC {:.1}%，中断 {:.1}%；正常应低于 2%）。这就是「驱动程序拖慢系统」的样子：音频爆音、鼠标卡顿、掉帧。通常是 Wi-Fi/网络、声卡、显卡或 USB 驱动：请更新它们，或在设备管理器中逐个禁用排查。", es: "Los controladores se llevaron el {:.1}% del tiempo de CPU (DPC {:.1}%, interrupciones {:.1}%; lo normal es menos del 2%). Así se ve «un controlador ralentiza el sistema»: audio con chasquidos, mouse a saltos, caídas de fotogramas. Suelen ser los controladores de Wi-Fi/red, audio, gráficos o USB: actualízalos o desactívalos de uno en uno en el Administrador de dispositivos.", de: "Treiber haben {:.1} % der CPU-Zeit beansprucht (DPC {:.1} %, Interrupts {:.1} %; normal ist unter 2 %). So sieht es aus, wenn „ein Treiber das System ausbremst“: knisterndes Audio, ruckelnde Maus, Bildaussetzer. Meist sind es WLAN-/Netzwerk-, Audio-, Grafik- oder USB-Treiber: Aktualisieren Sie sie oder deaktivieren Sie sie nacheinander im Geräte-Manager.", fr: "Les pilotes ont consommé { :.1} % du temps processeur (DPC { :.1} %, interruptions { :.1} % ; la normale est inférieure à 2 %). Cela peut provoquer des grésillements audio, une souris saccadée ou des pertes d’images. Les pilotes Wi-Fi/réseau, audio, graphiques ou USB sont souvent en cause : mettez-les à jour ou désactivez-les un à un dans le Gestionnaire de périphériques.", tr: "Sürücüler CPU süresinin %{:.1} kadarını kullandı (DPC %{:.1}, kesmeler %{:.1}; normalde %2'nin altında). Ses cızırtısı, takılan fare ve FPS düşüşü buna işaret edebilir. Genellikle Wi-Fi/ağ, ses, ekran kartı veya USB sürücüleri sorumludur; Aygıt Yöneticisi'nde güncelleyerek ya da tek tek kapatarak kontrol et.", tw: "驅動程式佔用了 {:.1}% 的 CPU 時間（DPC {:.1}%、中斷 {:.1}%；正常應低於 2%）。這就是「驅動程式拖慢系統」的典型現象：音效爆音、滑鼠頓挫、畫面掉幀。通常是 Wi-Fi／網路、音效、顯示卡或 USB 驅動程式所致：請更新它們，或在裝置管理員中逐一停用以排查。", uk: "Драйвери зайняли {:.1}% часу ЦП (DPC {:.1}%, переривання {:.1}%; норма — до 2%). Так виглядає «драйвер гальмує систему»: тріщить звук, сіпається миша, падає частота кадрів. Найчастіше винні Wi-Fi/мережа, звук, відеодрайвер або USB: оновіть їх або вимикайте по черзі в Диспетчері пристроїв.", it: "I driver hanno occupato il {:.1}% del tempo di CPU (DPC {:.1}%, interrupt {:.1}%; il normale è sotto il 2%). È così che appare 'un driver rallenta il sistema': audio gracchiante, mouse a scatti, cali di frame. Di solito sono i driver Wi-Fi/di rete, audio, grafici o USB: aggiornali oppure disabilitali uno alla volta in Gestione dispositivi.", drv, self.dpc_pct, self.intr_pct));
        }
        if self.sample.disk_ms > 50.0 && self.sample.disk_active > 50.0 {
            out.push(tf!("Диск отвечает медленно: {:.0} мс на запрос при загрузке {:.0}% (у SSD норма — единицы мс). Если это HDD, программы и игры с него будут грузиться долго; если SSD — проверьте его здоровье и свободное место.", "The disk responds slowly: {:.0} ms per request at {:.0}% busy (an SSD normally takes a few ms). On an HDD apps and games load slowly; on an SSD check its health and free space.", ar: "يستجيب القرص ببطء: {:.0} ms لكل طلب عند انشغال {:.0}% (يستغرق SSD عادةً بضع ms). على HDD تُحمّل التطبيقات والألعاب ببطء؛ وعلى SSD تحقق من صحته ومساحته الحرة.", ja: "ディスクの応答が遅い: 使用率 {1:.0}% で 1 要求あたり {0:.0} ms (SSD は通常数 ms)。HDD ではアプリやゲームの読み込みが遅くなります。SSD では健康状態と空き容量を確認してください。", pt: "O disco responde devagar: {:.0} ms por solicitação com {:.0}% de uso (um SSD normalmente leva poucos ms). Em um HDD, apps e jogos carregam devagar; em um SSD, verifique a saúde e o espaço livre.", zh: "磁盘响应缓慢：忙碌 {1:.0}% 时每次请求 {0:.0} ms（SSD 通常只需几毫秒）。在 HDD 上应用和游戏加载会变慢；在 SSD 上请检查其健康状态和可用空间。", es: "El disco responde lento: {:.0} ms por solicitud con un {:.0}% de ocupación (un SSD suele tardar unos pocos ms). En un HDD las apps y los juegos cargan lento; en un SSD revisa su estado y el espacio libre.", de: "Der Datenträger reagiert langsam: {:.0} ms pro Anforderung bei {:.0} % Auslastung (eine SSD braucht normalerweise wenige ms). Auf einer HDD laden Apps und Spiele langsam; bei einer SSD prüfen Sie deren Zustand und freien Speicher.", fr: "Le disque répond lentement : { :.0} ms par requête avec { :.0} % d’activité (un SSD met normalement quelques ms). Sur un HDD, les applications et les jeux se chargent lentement ; sur un SSD, vérifiez son état et l’espace libre.", tr: "Disk her isteğe {:.0} ms'de yanıt veriyor ve %{:.0} meşgul (SSD normalde birkaç ms sürer). HDD'de uygulamalar/oyunlar yavaş açılır; SSD'de sağlık ve boş alanı kontrol et.", tw: "磁碟回應緩慢，平均回應時間為 {:.0} ms，忙碌度為 {:.0}%（SSD 正常僅需數毫秒）。若為 HDD，應用程式與遊戲載入會較慢；若為 SSD，請檢查其健康狀況與可用空間。", uk: "Диск відповідає повільно: {:.0} мс на запит за навантаження {:.0}% (для SSD норма — кілька мс). Якщо це HDD, програми й ігри з нього завантажуватимуться довго; якщо SSD — перевірте його стан і вільне місце.", it: "Il disco risponde lentamente: {:.0} ms per richiesta con il {:.0}% di occupazione (un SSD normalmente impiega pochi ms). Su un HDD app e giochi si caricano lentamente; su un SSD controllane lo stato e lo spazio libero.", self.sample.disk_ms, self.sample.disk_active));
        }
        let total = self.mem_total;
        if total > 0 && self.sample.mem_free < total / 20 && self.sample.mem_standby > 1 << 30 {
            out.push(tf!("Свободной памяти почти нет ({}), а кэш (standby) занимает {}. В играх это даёт рывки: включите «Очистить кэш памяти» на странице «Ускорение».", "Almost no free memory ({}) while the standby cache holds {}. In games this shows as stutter: use 'Clear memory cache' on the 'Speed' page.", ar: "لا توجد ذاكرة حرة تقريبًا ({}) بينما تحتوي ذاكرة الاستعداد المؤقتة على {}. يظهر هذا في الألعاب على شكل تقطيع: استخدم «مسح ذاكرة التخزين المؤقت» في صفحة «السرعة».", ja: "空きメモリがほとんどありません ({})。スタンバイ キャッシュが {} を占めています。ゲームではカクつきとして現れます。「速度」ページの「メモリ キャッシュをクリア」を使ってください。", pt: "Quase sem memória livre ({}) enquanto o cache em espera ocupa {}. Em jogos isso aparece como engasgos: use 'Limpar o cache de memória' na página 'Velocidade'.", zh: "几乎没有可用内存（{}），而备用缓存占用了 {}。游戏中表现为卡顿：请到「速度」页面使用「清理内存缓存」。", es: "Casi no queda memoria libre ({}) mientras la caché en espera ocupa {}. En los juegos se nota en forma de tirones: usa «Vaciar la caché de memoria» en la página «Velocidad».", de: "Fast kein freier Speicher ({}), während der Standby-Cache {} belegt. In Spielen zeigt sich das als Ruckeln: Verwenden Sie „Arbeitsspeicher-Cache leeren“ auf der Seite „Beschleunigung“.", fr: "La mémoire libre est presque épuisée ({}) alors que le cache en attente contient {}. Dans les jeux, cela provoque des saccades : utilisez « Vider le cache mémoire » dans la page « Vitesse ».", tr: "Boş bellek neredeyse yok ({}), standby önbelleği ise {}. Oyunlarda takılma yapabilir: 'Hız' sayfasındaki 'Bellek önbelleğini temizle' seçeneğini kullan.", tw: "可用記憶體所剩無幾（{}），而待命快取佔用了 {}。這在遊戲中會表現為卡頓：請至「速度」頁面使用「清除記憶體快取」。", uk: "Вільної пам'яті майже немає ({}), а кеш (standby) займає {}. В іграх це спричиняє ривки: увімкніть «Очистити кеш пам'яті» на сторінці «Прискорення».", it: "Quasi nessuna memoria libera ({}) mentre la cache di standby occupa {}. Nei giochi si manifesta con scatti: usa 'Svuota la cache della memoria' nella pagina 'Velocità'.", crate::ui::fmt_mem(self.sample.mem_free), crate::ui::fmt_mem(self.sample.mem_standby)));
        }
        if out.is_empty() {
            out.push(t!("Всё в порядке: ни один процесс не потребляет заметно больше обычного.", "All good: no process uses noticeably more than usual.", ar: "كل شيء على ما يرام: لا تستخدم أي عملية أكثر من المعتاد بشكل ملحوظ.", ja: "問題なし: 通常より大幅に多く使用しているプロセスはありません。", pt: "Tudo certo: nenhum processo usa visivelmente mais que o normal.", zh: "一切正常：没有进程的占用明显高于平时。", es: "Todo bien: ningún proceso usa bastante más de lo normal.", de: "Alles in Ordnung: Kein Prozess verbraucht spürbar mehr als üblich.", fr: "Tout va bien : aucun processus n’utilise sensiblement plus de ressources que d’habitude.", tr: "Her şey yolunda: hiçbir işlem normalden belirgin biçimde fazla kaynak kullanmıyor.", tw: "一切正常：沒有任何處理程序的資源佔用明顯高於平時。", uk: "Усе гаразд: жоден процес не споживає помітно більше звичайного.", it: "Tutto bene: nessun processo usa sensibilmente più del solito.").into());
        }
        if self.cpu_has_prev && drv < 5.0 {
            out.push(tf!("Драйверы в норме: DPC {:.1}%, прерывания {:.1}% времени ЦП.", "Drivers are fine: DPC {:.1}%, interrupts {:.1}% of CPU time.", ar: "برامج التشغيل سليمة: DPC {:.1}%، والمقاطعات {:.1}% من وقت CPU.", ja: "ドライバーは正常: DPC {:.1}%、割り込み {:.1}% (CPU 時間に対して)。", pt: "Drivers em ordem: DPC {:.1}%, interrupções {:.1}% do tempo da CPU.", zh: "驱动程序正常：DPC 占 {:.1}%，中断占 CPU 时间的 {:.1}%。", es: "Los controladores están bien: DPC {:.1}%, interrupciones {:.1}% del tiempo de CPU.", de: "Treiber sind in Ordnung: DPC {:.1} %, Interrupts {:.1} % der CPU-Zeit.", fr: "Les pilotes fonctionnent normalement : DPC { :.1} %, interruptions { :.1} % du temps processeur.", tr: "Sürücüler iyi durumda: DPC %{:.1}, kesmeler CPU süresinin %{:.1} kadarı.", tw: "驅動程式正常：DPC 佔 {:.1}%，中斷佔 CPU 時間的 {:.1}%。", uk: "Драйвери в нормі: DPC {:.1}%, переривання {:.1}% часу ЦП.", it: "I driver sono a posto: DPC {:.1}%, interrupt {:.1}% del tempo di CPU.", self.dpc_pct, self.intr_pct));
        }
        if self.is_admin {
            out.extend(boot_hint(crate::startup::boot_log()));
        }
        out
    }
}

/// Последние загрузки Windows и что их замедлило (журнал Diagnostics-Performance).
pub fn boot_hint(log: &crate::startup::BootLog) -> Option<String> {
    let s = |ms: u32| crate::model::dec(ms as f64 / 1000.0, 0);
    let first = log.boots.first()?;
    let times: Vec<String> = log.boots.iter().take(5).map(|b| s(b.1)).collect();
    let mut t = tf!("Загрузка Windows: последняя {} с ({}), до рабочего стола {} с. Предыдущие: {} с.", "Windows boot: last {} s ({}), {} s to the desktop. Before that: {} s.", ar: "إقلاع Windows: الأخير {} ث ({})، {} ث إلى سطح المكتب. قبله: {} ث.", ja: "Windows の起動: 前回 {} 秒 ({})、デスクトップまで {} 秒。その前: {} 秒。", pt: "Inicialização do Windows: última {} s ({}), {} s até a área de trabalho. Antes disso: {} s.", zh: "Windows 启动：上次 {} 秒（{}），到桌面 {} 秒。此前为 {} 秒。", es: "Arranque de Windows: el último {} s ({}), {} s hasta el escritorio. El anterior: {} s.", de: "Windows-Start: zuletzt {} s ({}), {} s bis zum Desktop. Davor: {} s.", fr: "Démarrage de Windows : {} s au dernier démarrage ({}), {} s jusqu’au Bureau. Auparavant : {} s.", tr: "Windows açılışı: son {} sn ({}), masaüstüne ulaşma {} sn. Öncesi: {} sn.", tw: "Windows 開機：上次耗時 {} 秒（{}），{} 秒進入桌面。再前一次為 {} 秒。", uk: "Завантаження Windows: останнє {} с ({}), до робочого столу {} с. Попередні: {} с.", it: "Avvio di Windows: ultimo {} s ({}), {} s fino al desktop. In precedenza: {} s.", s(first.1), first.0, s(first.2), times[1..].join(", "));
    if times.len() == 1 {
        t = tf!("Загрузка Windows: {} с ({}), до рабочего стола {} с.", "Windows boot: {} s ({}), {} s to the desktop.", ar: "إقلاع Windows: {} ث ({})، {} ث إلى سطح المكتب.", ja: "Windows の起動: {} 秒 ({})、デスクトップまで {} 秒。", pt: "Inicialização do Windows: {} s ({}), {} s até a área de trabalho.", zh: "Windows 启动：{} 秒（{}），到桌面 {} 秒。", es: "Arranque de Windows: {} s ({}), {} s hasta el escritorio.", de: "Windows-Start: {} s ({}), {} s bis zum Desktop.", fr: "Démarrage de Windows : {} s ({}), {} s jusqu’au Bureau.", tr: "Windows açılışı: {} sn ({}), masaüstüne ulaşma {} sn.", tw: "Windows 開機：{} 秒（{}），{} 秒進入桌面。", uk: "Завантаження Windows: {} с ({}), до робочого столу {} с.", it: "Avvio di Windows: {} s ({}), {} s fino al desktop.", s(first.1), first.0, s(first.2));
    }
    let slow: Vec<String> = log.slow.iter().take(5).map(|x| tf!("{} (+{} с)", "{} (+{} s)", ar: "{} (+{} ث)", ja: "{} (+{} 秒)", zh: "{} (+{} 秒)", tw: "{} (+{} 秒)", it: "{} (+{} s)", if x.1.is_empty() { &x.0 } else { &x.1 }, crate::model::dec(x.2 as f64 / 1000.0, 1))).collect();
    if !slow.is_empty() {
        t += &tf!(" Больше всего замедляли: {}. Отключить можно на странице «Автозагрузка» (колонка «Замедляет загрузку»).", " The worst slowdowns: {}. Disable them on the 'Startup' page ('Slows boot by' column).", ar: " أشد حالات البطء: {}. عطّلها في صفحة «بدء التشغيل» (عمود «يبطئ الإقلاع بمقدار»).", ja: " 特に遅くしているもの: {}。「スタートアップ」ページ (「起動を遅らせる時間」列) で無効にできます。", pt: " Maiores atrasos: {}. Desative-os na página 'Inicialização' (coluna 'Atrasa a inicialização em').", zh: " 拖慢最多的项目：{}。可在「启动项」页面（「拖慢启动」列）禁用。", es: " Lo que más lo ralentiza: {}. Deshabilítalos en la página «Inicio» (columna «Retrasa el arranque»).", de: " Die größten Bremsen: {}. Deaktivieren Sie sie auf der Seite „Autostart“ (Spalte „Verlangsamt den Start um“).", fr: " Les ralentissements les plus importants : {}. Désactivez-les dans la page « Démarrage » (colonne « Ralentit le démarrage de »).", tr: " En büyük gecikmeler: {}. 'Başlangıç' sayfasındaki 'Açılışı geciktirme' sütunundan devre dışı bırak.", tw: " 拖慢最多者：{}。可至「開機啟動」頁面（「拖慢開機」欄）將其停用。", uk: " Найбільше сповільнювали: {}. Вимкнути можна на сторінці «Автозавантаження» (стовпець «Сповільнює запуск»).", it: " I rallentamenti peggiori: {}. Disabilitali nella pagina 'Avvio' (colonna 'Rallenta l'avvio di').", slow.join(", "));
    }
    Some(t)
}

#[cfg(test)]
mod boot_tests {
    #[test]
    fn boot_hint_text() {
        let mut log = crate::startup::BootLog::default();
        assert_eq!(super::boot_hint(&log), None);
        log.boots = vec![("2026-11-20 08:15".into(), 41_000, 15_000), ("2026-11-19 09:00".into(), 52_400, 18_000)];
        log.slow = vec![("onedrive.exe".into(), "Microsoft OneDrive".into(), 2100)];
        let h = super::boot_hint(&log).unwrap();
        assert!(h.contains("последняя 41 с") && h.contains("Предыдущие: 52 с") && h.contains("Microsoft OneDrive (+2,1 с)"), "{h}");
    }

    #[test]
    fn driver_hint_follows_cpu_has_prev_and_threshold() {
        let mut d = crate::data::Data::new(crate::store::Settings::default());
        d.cpu_has_prev = false;
        d.dpc_pct = 0.2;
        d.intr_pct = 0.1;
        assert!(!d.hints().iter().any(|h| h.contains("DPC")));

        d.cpu_has_prev = true;
        assert!(d.hints().iter().any(|h| h.contains("Драйверы в норме") && h.contains("DPC 0.2%")));

        d.dpc_pct = 4.0;
        d.intr_pct = 1.5;
        let hs = d.hints();
        assert!(hs.iter().any(|h| h.contains("Драйверы заняли")));
        assert!(!hs.iter().any(|h| h.contains("Драйверы в норме")));
    }
}

