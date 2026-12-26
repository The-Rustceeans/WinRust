//! Bluetooth device pairing, audio endpoint connection/disconnection via Kernel Streaming, and unpairing.

use super::{BUSY, PIN_SHOWN, refresh, with};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use winrust_common::bt::{format_mac, matches_bt_endpoint};
use windows::{
    Devices::{
        Bluetooth::BluetoothDevice,
        Enumeration::{DeviceInformation, DevicePairingKinds, DevicePairingResultStatus, DeviceUnpairingResultStatus},
    },
    Foundation::TypedEventHandler,
    core::HSTRING,
};

fn pairing_text(code: i32) -> String {
    match DevicePairingResultStatus(code) {
        DevicePairingResultStatus::Paired => t!("Устройство подключено", "Device paired", ar: "اقترن الجهاز", ja: "デバイスをペアリングしました", pt: "Dispositivo pareado", zh: "设备已配对", es: "Dispositivo emparejado", de: "Gerät gekoppelt", fr: "Appareil associé", tr: "Cihaz eşleştirildi", tw: "裝置已配對", uk: "Пристрій сполучено", it: "Dispositivo associato").into(),
        DevicePairingResultStatus::AlreadyPaired => t!("Уже сопряжено", "Already paired", ar: "مقترن بالفعل", ja: "すでにペアリング済みです", pt: "Já pareado", zh: "已配对", es: "Ya está emparejado", de: "Bereits gekoppelt", fr: "Déjà associé", tr: "Zaten eşleştirilmiş", tw: "已配對", uk: "Уже сполучено", it: "Già associato").into(),
        DevicePairingResultStatus::AuthenticationFailure | DevicePairingResultStatus::AuthenticationNotAllowed => t!("Сопряжение отклонено устройством", "The device refused to pair", ar: "رفض الجهاز الاقتران", ja: "デバイスがペアリングを拒否しました", pt: "O dispositivo recusou o pareamento", zh: "设备拒绝配对", es: "El dispositivo rechazó el emparejamiento", de: "Das Gerät hat das Koppeln abgelehnt", fr: "L’appareil a refusé l’association", tr: "Cihaz eşleştirmeyi reddetti", tw: "裝置拒絕配對", uk: "Пристрій відхилив сполучення", it: "Il dispositivo ha rifiutato l'associazione").into(),
        DevicePairingResultStatus::RequiredHandlerNotRegistered | DevicePairingResultStatus::RejectedByHandler => t!("Для этого устройства нужен ввод PIN: сопрягите его в параметрах Windows", "This device needs a PIN: pair it in Windows' own settings", ar: "يحتاج هذا الجهاز إلى PIN: اقرنه في إعدادات Windows نفسها", ja: "このデバイスには PIN が必要です。Windows の設定でペアリングしてください", pt: "Este dispositivo precisa de um PIN: pareie-o nas configurações do próprio Windows", zh: "此设备需要 PIN：请在 Windows 设置中配对", es: "Este dispositivo necesita un PIN: emparéjalo desde la Configuración de Windows", de: "Dieses Gerät benötigt eine PIN: Koppeln Sie es in den Windows-Einstellungen", fr: "Cet appareil nécessite un code PIN : associez-le dans les paramètres de Windows", tr: "Bu cihaz PIN istiyor: Windows'un kendi ayarlarından eşleştir", tw: "此裝置需要 PIN 碼：請在 Windows 設定中進行配對", uk: "Цьому пристрою потрібен PIN-код: створіть пару в параметрах Windows", it: "Questo dispositivo richiede un PIN: associalo nelle impostazioni di Windows").into(),
        _ => tf!("Не удалось сопрячь (код {})", "Could not pair (code {})", ar: "تعذر الاقتران (الرمز {})", ja: "ペアリングできませんでした (コード {})", pt: "Não foi possível parear (código {})", zh: "无法配对（代码 {}）", es: "No se pudo emparejar (código {})", de: "Koppeln nicht möglich (Code {})", fr: "Impossible d’associer (code {})", tr: "Eşleştirilemedi (kod {})", tw: "無法配對（代碼 {}）", uk: "Не вдалося створити пару (код {})", it: "Impossibile associare (codice {})", code),
    }
}

/// Asks whether the code the device shows is this one. Without the answer anyone's device in range could pose as it.
fn pin_matches(pin: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MessageBoxW};
    let text = tf!("PIN: {}\n\nТот же код показан на устройстве?", "PIN: {}\n\nDoes the device show the same code?", ar: "PIN: {}\n\nهل يعرض الجهاز الرمز نفسه؟", ja: "PIN: {}\n\nデバイスに同じコードが表示されていますか?", pt: "PIN: {}\n\nO dispositivo mostra o mesmo código?", zh: "PIN：{}\n\n设备上显示的是同一个代码吗？", es: "PIN: {}\n\n¿El dispositivo muestra el mismo código?", de: "PIN: {}\n\nZeigt das Gerät denselben Code?", fr: "PIN : {}\n\nL’appareil affiche-t-il le même code ?", tr: "PIN: {}\n\nCihaz aynı kodu gösteriyor mu?", tw: "PIN 碼：{}\n\n裝置上顯示的是同一組代碼嗎？", uk: "PIN: {}\n\nТакий самий код показано на пристрої?", it: "PIN: {}\n\nIl dispositivo mostra lo stesso codice?", pin);
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let flags = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST;
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(&text).as_ptr(), wide("Bluetooth").as_ptr(), flags) == IDYES }
}

/// Pairs a device from `nearby`: a matching code is confirmed by the user, a PIN to type on the device is shown in the note;
/// a device that wants a PIN typed in here is reported.
pub fn pair(id: String, done: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let msg = (|| -> windows::core::Result<String> {
            let info = DeviceInformation::CreateFromIdAsync(&HSTRING::from(&id))?.join()?;
            let custom = info.Pairing()?.Custom()?;
            let declined = std::sync::Arc::new(AtomicBool::new(false));
            let no = declined.clone();
            custom.PairingRequested(&TypedEventHandler::new(move |_, args: windows::core::Ref<windows::Devices::Enumeration::DevicePairingRequestedEventArgs>| {
                if let Some(a) = args.as_ref() {
                    let kind = a.PairingKind()?;
                    if kind == DevicePairingKinds::ConfirmPinMatch {
                        if !pin_matches(&a.Pin().map(|p| p.to_string()).unwrap_or_default()) {
                            no.store(true, Relaxed);
                            return Ok(()); // not accepted: the pairing fails
                        }
                    } else if kind == DevicePairingKinds::DisplayPin {
                        let pin = a.Pin().map(|p| p.to_string()).unwrap_or_default();
                        with(|s| s.note = tf!("Введите PIN {} на устройстве и нажмите Enter", "Type PIN {} on the device, then press Enter", ar: "اكتب PIN {} على الجهاز، ثم اضغط Enter", ja: "デバイスで PIN {} を入力し、Enter を押してください", pt: "Digite o PIN {} no dispositivo e pressione Enter", zh: "请在设备上输入 PIN {}，然后按 Enter", es: "Escribe el PIN {} en el dispositivo y pulsa Intro", de: "PIN {} auf dem Gerät eingeben und Eingabetaste drücken", fr: "Tapez le code PIN {} sur l’appareil, puis Entrée", tr: "Cihazda {} PIN kodunu yazıp Enter tuşuna basın", tw: "請在裝置上輸入 PIN 碼 {}，然後按 Enter", uk: "Введіть PIN {} на пристрої та натисніть Enter", it: "Digita il PIN {} sul dispositivo, poi premi Invio", pin));
                        PIN_SHOWN.store(true, Relaxed);
                        crate::ping(); // now: the device waits for it
                    }
                    a.Accept()?;
                }
                Ok(())
            }))?;
            let kinds = DevicePairingKinds::ConfirmOnly | DevicePairingKinds::DisplayPin | DevicePairingKinds::ConfirmPinMatch;
            let r = custom.PairAsync(kinds)?.join()?;
            if declined.load(Relaxed) {
                return Ok(t!("Сопряжение отменено", "Pairing cancelled", ar: "أُلغي الاقتران", ja: "ペアリングをキャンセルしました", pt: "Pareamento cancelado", zh: "已取消配对", es: "Emparejamiento cancelado", de: "Koppeln abgebrochen", fr: "Association annulée", tr: "Eşleştirme iptal edildi", tw: "已取消配對", uk: "Сполучення скасовано", it: "Associazione annullata").into());
            }
            Ok(pairing_text(r.Status()?.0))
        })()
        .unwrap_or_else(|e| tf!("Не удалось сопрячь: {}", "Could not pair: {}", ar: "تعذر الاقتران: {}", ja: "ペアリングできませんでした: {}", pt: "Não foi possível parear: {}", zh: "无法配对：{}", es: "No se pudo emparejar: {}", de: "Koppeln nicht möglich: {}", fr: "Impossible d’associer : {}", tr: "Eşleştirilemedi: {}", tw: "無法配對：{}", uk: "Не вдалося створити пару: {}", it: "Impossibile associare: {}", e.message()));
        PIN_SHOWN.store(false, Relaxed);
        with(|s| s.note = msg);
        BUSY.store(false, Relaxed);
        refresh(|| {});
        done();
    });
}

/// Asks the Bluetooth audio driver to connect or disconnect a paired headset or speaker (#768):
/// matches every endpoint whose topology ID carries `mac` or whose friendly name contains `name`.
/// Returns how many accepted; 0 for a device without audio (a mouse, a keyboard: those connect by themselves).
unsafe fn audio_ks(mac: &str, name: &str, connect: bool) -> windows::core::Result<u32> {
    use windows::{
        Win32::{
            Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
            Media::{Audio::*, KernelStreaming::*},
            System::Com::*,
        },
        core::{GUID, Interface},
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let ends = all.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATEMASK_ALL))?;
        let mut done = 0;
        for i in 0..ends.GetCount()? {
            let one = (|| -> windows::core::Result<()> {
                let end = ends.Item(i)?;
                let label = end.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?.to_string();
                let topology: IDeviceTopology = end.Activate(CLSCTX_ALL, None)?;
                let filter: IPart = topology.GetConnector(0)?.GetConnectedTo()?.cast()?;
                let id_pwstr = filter.GetTopologyObject()?.GetDeviceId()?;
                let dev_id = id_pwstr.to_string().unwrap_or_default();
                if !matches_bt_endpoint(&dev_id, &label, mac, name) {
                    CoTaskMemFree(Some(id_pwstr.0 as _));
                    return Err(windows::core::Error::empty());
                }
                let driver = all.GetDevice(id_pwstr);
                CoTaskMemFree(Some(id_pwstr.0 as _));
                let control: IKsControl = driver?.Activate(CLSCTX_ALL, None)?;
                let mut property = KSIDENTIFIER::default();
                property.Anonymous.Anonymous = KSIDENTIFIER_0_0 {
                    Set: GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d), // KSPROPSETID_BtAudio
                    Id: if connect { 0 } else { 1 }, // KSPROPERTY_ONESHOT_RECONNECT / DISCONNECT
                    Flags: 1,                        // KSPROPERTY_TYPE_GET
                };
                let mut got = 0;
                control.KsProperty(&property, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut got)
            })();
            done += one.is_ok() as u32;
        }
        Ok(done)
    }
}

fn toggle_connection(id: String, name: String, connect: bool, done: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let mac = BluetoothDevice::FromIdAsync(&HSTRING::from(&id))
            .and_then(|a| a.join())
            .and_then(|b| b.BluetoothAddress())
            .map(format_mac)
            .unwrap_or_default();
        // by address first: the name alone also fits a second headset of the same model
        let accepted = [(mac.as_str(), ""), ("", name.as_str())].iter().any(|(mac, name)| unsafe { audio_ks(mac, name, connect) }.unwrap_or(0) > 0);
        let msg = if accepted {
            if connect {
                tf!("Подключаю «{}»…", "Connecting \"{}\"…", ar: "جارٍ الاتصال بـ\"{}\"…", ja: "「{}」に接続しています…", pt: "Conectando \"{}\"…", zh: "正在连接“{}”…", es: "Conectando «{}»…", de: "„{}“ wird verbunden …", fr: "Connexion de « {} »…", tr: "\"{}\" bağlanıyor…", tw: "正在連線「{}」…", uk: "Підключаю «{}»…", it: "Connessione di \"{}\"…", name)
            } else {
                tf!("Отключаю «{}»…", "Disconnecting \"{}\"…", ar: "جارٍ قطع اتصال \"{}\"…", ja: "「{}」を切断しています…", pt: "Desconectando \"{}\"…", zh: "正在断开“{}”…", es: "Desconectando «{}»…", de: "„{}“ wird getrennt …", fr: "Déconnexion de « {} »…", tr: "\"{}\" bağlantısı kesiliyor…", tw: "正在中斷「{}」的連線…", uk: "Відключаю «{}»…", it: "Disconnessione di \"{}\"…", name)
            }
        } else if connect {
            tf!("«{}» подключается сам, когда включён", "\"{}\" connects by itself when it is on", ar: "يتصل \"{}\" تلقائيًا عند تشغيله", ja: "「{}」は電源が入っていると自動で接続されます", pt: "\"{}\" conecta sozinho quando está ligado", zh: "“{}”开启后会自行连接", es: "«{}» se conecta solo cuando está encendido", de: "„{}“ verbindet sich selbst, wenn eingeschaltet", fr: "« {} » se connecte seul lorsqu’il est allumé", tr: "\"{}\" açıkken kendisi bağlanır", tw: "「{}」開啟後會自行連線", uk: "«{}» підключається автоматично, коли увімкнено", it: "\"{}\" si connette da solo quando è acceso", name)
        } else {
            tf!("Не удалось отключить «{}»", "Could not disconnect \"{}\"", ar: "تعذر قطع اتصال \"{}\"", ja: "「{}」を切断できませんでした", pt: "Não foi possível desconectar \"{}\"", zh: "无法断开“{}”", es: "No se pudo desconectar «{}»", de: "„{}“ konnte nicht getrennt werden", fr: "Impossible de déconnecter « {} »", tr: "\"{}\" bağlantısı kesilemedi", tw: "無法中斷「{}」的連線", uk: "Не вдалося від'єднати «{}»", it: "Impossibile disconnettere \"{}\"", name)
        };
        with(|s| s.note = msg);
        if accepted {
            std::thread::sleep(std::time::Duration::from_secs(2)); // the link takes a moment: then the list updates
        }
        BUSY.store(false, Relaxed);
        refresh(|| {});
        done();
    });
}

pub fn connect(id: String, name: String, done: impl FnOnce() + Send + 'static) {
    toggle_connection(id, name, true, done);
}

pub fn disconnect(id: String, name: String, done: impl FnOnce() + Send + 'static) {
    toggle_connection(id, name, false, done);
}

/// Removes a paired device.
pub fn unpair(id: String, done: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let msg = (|| -> windows::core::Result<String> {
            let info = DeviceInformation::CreateFromIdAsync(&HSTRING::from(&id))?.join()?;
            let r = info.Pairing()?.UnpairAsync()?.join()?;
            Ok(if r.Status()? == DeviceUnpairingResultStatus::Unpaired { t!("Устройство удалено", "Device removed", ar: "أُزيل الجهاز", ja: "デバイスを削除しました", pt: "Dispositivo removido", zh: "设备已移除", es: "Dispositivo quitado", de: "Gerät entfernt", fr: "Appareil supprimé", tr: "Cihaz kaldırıldı", tw: "裝置已移除", uk: "Пристрій видалено", it: "Dispositivo rimosso").into() } else { tf!("Не удалось удалить (код {})", "Could not remove (code {})", ar: "تعذرت الإزالة (الرمز {})", ja: "削除できませんでした (コード {})", pt: "Não foi possível remover (código {})", zh: "无法移除（代码 {}）", es: "No se pudo quitar (código {})", de: "Entfernen nicht möglich (Code {})", fr: "Impossible de supprimer (code {})", tr: "Kaldırılamadı (kod {})", tw: "無法移除（代碼 {}）", uk: "Не вдалося видалити (код {})", it: "Impossibile rimuovere (codice {})", r.Status()?.0) })
        })()
        .unwrap_or_else(|e| tf!("Не удалось удалить: {}", "Could not remove: {}", ar: "تعذرت الإزالة: {}", ja: "削除できませんでした: {}", pt: "Não foi possível remover: {}", zh: "无法移除：{}", es: "No se pudo quitar: {}", de: "Entfernen nicht möglich: {}", fr: "Impossible de supprimer : {}", tr: "Kaldırılamadı: {}", tw: "無法移除：{}", uk: "Не вдалося видалити: {}", it: "Impossibile rimuovere: {}", e.message()));
        with(|s| s.note = msg);
        BUSY.store(false, Relaxed);
        refresh(|| {});
        done();
    });
}
