//! What only Windows itself can shrink: the component store and the hibernation file.
use super::*;
use winrust_common::launch::system_program;

/// What cleaning the item would give back at `p`.
pub(super) fn measure(how: How, p: &Path) -> u64 {
    match how {
        How::Hibernation => size_of(p) / 2, // a full file is 40% of the RAM, a reduced one 20%
        How::Components => 0, // only DISM knows, and asking it takes minutes
        _ => size_of(p),
    }
}

pub(super) fn free_space(drive: char) -> u64 {
    let root: Vec<u16> = format!("{drive}:\\\0").encode_utf16().collect();
    let mut free = 0;
    unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(root.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    free
}

pub(super) fn system_tool(name: &str, args: &[&str]) -> bool {
    std::process::Command::new(system_program(name)).args(args).status().is_ok_and(|s| s.success())
}

/// NtfsDisableLastAccessUpdate: the low bit is "off", the others say who decided it. Unset = Windows' default, on.
pub(super) fn records_access(value: Option<u32>) -> bool { value.is_none_or(|v| v & 1 == 0) }

/// What only Windows itself can shrink, on the drive it runs from.
pub(super) fn system_items(drive: char) -> Vec<Item> {
    let Some(win) = env::var_os("SystemRoot").map(PathBuf::from).filter(|w| on_drive(w, drive)) else { return vec![] };
    let mut v = vec![Item { risk: Risk::Ask, how: How::Components, label: t!("Старые версии компонентов Windows (WinSxS)", "Old versions of Windows components (WinSxS)", ar: "الإصدارات القديمة لمكونات Windows (WinSxS)", ja: "Windows コンポーネントの古いバージョン (WinSxS)", pt: "Versões antigas de componentes do Windows (WinSxS)", zh: "Windows 组件的旧版本 (WinSxS)", es: "Versiones antiguas de componentes de Windows (WinSxS)", de: "Alte Versionen von Windows-Komponenten (WinSxS)", fr: "Anciennes versions des composants de Windows (WinSxS)", tr: "Windows bileşenlerinin eski sürümleri (WinSxS)", tw: "Windows 元件的舊版本 (WinSxS)", uk: "Старі версії компонентів Windows (WinSxS)", it: "Vecchie versioni dei componenti di Windows (WinSxS)").into(),
        note: t!("Остались после обновлений, вернуться к ним будет нельзя. Чистит сама Windows (DISM), это занимает несколько минут.", "Left behind by updates; you can no longer go back to them. Windows cleans them itself (DISM), which takes several minutes.", ar: "تركتها التحديثات؛ ولم يعد بإمكانك الرجوع إليها. ينظّفها Windows بنفسه (DISM)، ويستغرق ذلك عدة دقائق.", ja: "更新後に残ったもので、削除すると元に戻せません。Windows 自身 (DISM) が削除し、数分かかります。", pt: "Sobraram de atualizações; não será possível voltar a elas. O próprio Windows (DISM) limpa, o que leva alguns minutos.", zh: "更新后留下的内容，清理后无法再回退。由 Windows 自身 (DISM) 清理，需要几分钟。", es: "Quedaron tras las actualizaciones; ya no se podrá volver a ellas. Las limpia el propio Windows (DISM) y tarda varios minutos.", de: "Reste von Updates; ein Zurück zu ihnen gibt es dann nicht mehr. Windows räumt selbst auf (DISM), das dauert mehrere Minuten.", fr: "Restes des mises à jour ; il ne sera plus possible d’y revenir. Windows les nettoie lui-même (DISM), ce qui prend plusieurs minutes.", tr: "Güncellemelerden kalanlar; artık bunlara geri dönülemez. Windows kendisi temizler (DISM), birkaç dakika sürer.", tw: "更新後留下的內容，清理後無法再復原。由 Windows 本身 (DISM) 清理，需要幾分鐘。", uk: "Лишилися після оновлень, повернутися до них буде неможливо. Чистить сама Windows (DISM), це триває кілька хвилин.", it: "Lasciate dagli aggiornamenti; non è più possibile tornare a quelle versioni. Windows le pulisce da solo (DISM), e ci vogliono alcuni minuti."), paths: vec![win.join("WinSxS")], bytes: 0, min_age: Duration::ZERO }];
    if winrust_common::power::can_hibernate() {
        v.push(Item { risk: Risk::Ask, how: How::Hibernation, label: t!("Файл гибернации: уменьшить вдвое", "Hibernation file: halve it", ar: "ملف الإسبات: تقليصه إلى النصف", ja: "休止状態ファイル: 半分に縮小", pt: "Arquivo de hibernação: reduzir à metade", zh: "休眠文件：缩小一半", es: "Archivo de hibernación: reducirlo a la mitad", de: "Ruhezustandsdatei: halbieren", fr: "Fichier de veille prolongée : le réduire de moitié", tr: "Hazırda bekletme dosyası: yarıya indir", tw: "休眠檔案：縮小一半", uk: "Файл гібернації: зменшити вдвічі", it: "File di ibernazione: dimezzalo").into(),
            note: t!("Быстрый запуск останется, а гибернация пропадёт: ноутбук с севшей батареей выключится, и несохранённое потеряется. Вернуть: powercfg /h /type full.", "Fast Startup stays, hibernation goes: a laptop whose battery runs out turns off and unsaved work is lost. To undo: powercfg /h /type full.", ar: "يبقى بدء التشغيل السريع، ويذهب الإسبات: الحاسوب المحمول الذي تنفد بطاريته ينطفئ ويضيع العمل غير المحفوظ. للتراجع: powercfg /h /type full.", ja: "高速スタートアップは残りますが、休止状態は使えなくなります。バッテリーが切れたノート PC は電源が切れ、保存していない作業は失われます。元に戻す: powercfg /h /type full", pt: "A Inicialização Rápida continua, a hibernação some: um notebook sem bateria desliga e o que não foi salvo se perde. Para desfazer: powercfg /h /type full.", zh: "快速启动保留，但休眠不再可用：笔记本电量耗尽时会直接关机，未保存的内容会丢失。恢复：powercfg /h /type full", es: "El inicio rápido se mantiene, la hibernación desaparece: un portátil sin batería se apaga y se pierde lo no guardado. Para deshacerlo: powercfg /h /type full.", de: "Der Schnellstart bleibt, der Ruhezustand entfällt: Ein Laptop mit leerem Akku schaltet sich aus, nicht Gespeichertes geht verloren. Rückgängig: powercfg /h /type full.", fr: "Le démarrage rapide reste, la veille prolongée disparaît : un portable à la batterie vide s’éteint et le travail non enregistré est perdu. Pour annuler : powercfg /h /type full.", tr: "Hızlı Başlatma kalır, hazırda bekletme gider: pili biten dizüstü kapanır ve kaydedilmemiş işler kaybolur. Geri almak için: powercfg /h /type full.", tw: "快速啟動會保留，但無法再使用休眠：筆電電量耗盡時會直接關機，未儲存的內容會遺失。還原：powercfg /h /type full", uk: "Швидкий запуск залишиться, а гібернація зникне: ноутбук із розрядженою батареєю вимкнеться, і незбережене буде втрачено. Повернути: powercfg /h /type full.", it: "L'avvio rapido resta, l'ibernazione no: un portatile a cui si scarica la batteria si spegne e il lavoro non salvato va perso. Per annullare: powercfg /h /type full."), paths: vec![PathBuf::from(format!("{drive}:\\hiberfil.sys"))], bytes: 0, min_age: Duration::ZERO });
    }
    v
}
