//! WLAN XML profile generation (PSK/WEP/open and 802.1X PEAP-MSCHAPv2) and profile installation.

use super::{Client, Sec, connect, forget, open_all, reason_text, same_iface, wide};
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::{Foundation::ERROR_ACCESS_DENIED, NetworkManagement::WiFi::*},
    core::GUID,
};

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

impl Sec {
    /// (authentication, encryption) as the profile schema names them.
    fn names(self) -> (&'static str, &'static str) {
        let enc = |tkip| if tkip { "TKIP" } else { "AES" };
        match self {
            Sec::Open => ("open", "none"),
            Sec::Owe => ("OWE", "AES"),
            Sec::Wep { shared } => (if shared { "shared" } else { "open" }, "WEP"),
            Sec::Wpa { tkip } => ("WPAPSK", enc(tkip)),
            Sec::Wpa2 { tkip } => ("WPA2PSK", enc(tkip)),
            Sec::Wpa3 => ("WPA3SAE", "AES"),
        }
    }

    /// The profile's keyType for `key`, or why the key cannot be right (checked before Windows sees it).
    pub(super) fn key_type(self, key: &str) -> Result<&'static str, String> {
        let hex = |n: usize| key.len() == n && key.bytes().all(|b| b.is_ascii_hexdigit());
        match self {
            Sec::Open | Sec::Owe => Ok(""),
            Sec::Wep { .. } if [5, 13].contains(&key.len()) && key.is_ascii() || hex(10) || hex(26) => Ok("networkKey"),
            Sec::Wep { .. } => Err(t!("Ключ WEP: 5 или 13 символов (или 10/26 шестнадцатеричных)", "WEP key: 5 or 13 characters (or 10/26 hex digits)", ar: "مفتاح WEP: 5 أو 13 حرفًا (أو 10/26 من الأرقام الست عشرية)", ja: "WEP キー: 5 または 13 文字 (または 10/26 桁の 16 進数)", pt: "Chave WEP: 5 ou 13 caracteres (ou 10/26 dígitos hexadecimais)", zh: "WEP 密钥：5 或 13 个字符（或 10/26 位十六进制数字）", es: "Clave WEP: 5 o 13 caracteres (o 10/26 dígitos hexadecimales)", de: "WEP-Schlüssel: 5 oder 13 Zeichen (oder 10/26 Hexadezimalziffern)", fr: "Clé WEP : 5 ou 13 caractères (ou 10/26 chiffres hexadécimaux)", tr: "WEP anahtarı: 5 veya 13 karakter (ya da 10/26 onaltılık basamak)", tw: "WEP 金鑰：5 或 13 個字元（或 10/26 位十六進位數字）", uk: "Ключ WEP: 5 або 13 символів (або 10/26 шістнадцяткових цифр)", it: "Chiave WEP: 5 o 13 caratteri (oppure 10/26 cifre esadecimali)").into()),
            Sec::Wpa { .. } | Sec::Wpa2 { .. } if hex(64) => Ok("networkKey"),
            _ if (8..=63).contains(&key.len()) => Ok("passPhrase"),
            _ => Err(t!("Пароль: от 8 до 63 символов", "Password: 8 to 63 characters", ar: "كلمة المرور: من 8 إلى 63 حرفًا", ja: "パスワード: 8 ～ 63 文字", pt: "Senha: de 8 a 63 caracteres", zh: "密码：8 到 63 个字符", es: "Contraseña: de 8 a 63 caracteres", de: "Kennwort: 8 bis 63 Zeichen", fr: "Mot de passe : 8 à 63 caractères", tr: "Parola: 8-63 karakter", tw: "密碼：8 至 63 個字元", uk: "Пароль: від 8 до 63 символів", it: "Password: da 8 a 63 caratteri").into()),
        }
    }
}

/// A WLAN profile (schema v1) for one network. The SSID goes in as hex too, so any bytes are matched exactly;
/// every text is escaped, a password with `<` or `&` cannot change the document.
pub(super) fn profile_xml(name: &str, raw: &[u8], sec: Sec, key: &str, key_type: &str, hidden: bool) -> String {
    let hex: String = raw.iter().map(|b| format!("{b:02X}")).collect();
    let (auth, enc) = sec.names();
    let name = xml_escape(name);
    let hidden = if hidden { "<nonBroadcast>true</nonBroadcast>" } else { "" };
    let shared = if sec.needs_key() {
        let idx = if matches!(sec, Sec::Wep { .. }) { "<keyIndex>0</keyIndex>" } else { "" };
        format!("<sharedKey><keyType>{key_type}</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>{idx}", xml_escape(key))
    } else {
        String::new()
    };
    format!(
        r#"<?xml version="1.0"?><WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1"><name>{name}</name><SSIDConfig><SSID><hex>{hex}</hex><name>{name}</name></SSID>{hidden}</SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode><MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{enc}</encryption><useOneX>false</useOneX></authEncryption>{shared}</security></MSM></WLANProfile>"#
    )
}

/// Saves a profile for a network that has none and starts connecting. Ok: the profile's name (delete it if the connection
/// fails, so a wrong password is not kept). Err: a text for the user.
pub fn add_and_connect(ssid: &str, raw: &[u8], sec: Sec, key: &str, hidden: bool, iface: Option<&GUID>) -> Result<String, String> {
    let kt = sec.key_type(key)?;
    let Some((c, guid)) = pick(iface) else { return Err(t!("Нет адаптера Wi-Fi", "No Wi-Fi adapter", ar: "لا يوجد محوّل Wi-Fi", ja: "Wi-Fi アダプターがありません", pt: "Sem adaptador Wi-Fi", zh: "没有 Wi-Fi 适配器", es: "No hay adaptador Wi-Fi", de: "Kein Wi-Fi-Adapter", fr: "Aucun adaptateur Wi-Fi", tr: "Wi-Fi bağdaştırıcısı yok", tw: "沒有 Wi-Fi 介面卡", uk: "Немає адаптера Wi-Fi", it: "Nessuna scheda Wi-Fi").into()) };
    let mut xml = wide(&profile_xml(ssid, raw, sec, key, kt, hidden));
    let mut reason = 0u32;
    let rc = unsafe { WlanSetProfile(c.0, &guid, 0, xml.as_ptr(), null(), 1, null(), &mut reason) };
    xml.iter_mut().for_each(|w| *w = 0); // the password is in there: not left in freed memory
    if rc != 0 {
        return Err(if rc == ERROR_ACCESS_DENIED { t!("Windows запретила сохранять сети (политика)", "Windows refused to save networks (policy)", ar: "رفض Windows حفظ الشبكات (النهج)", ja: "Windows がネットワークの保存を拒否しました (ポリシー)", pt: "O Windows recusou salvar redes (política)", zh: "Windows 拒绝保存网络（策略限制）", es: "Windows se negó a guardar redes (directiva)", de: "Windows verweigert das Speichern von Netzwerken (Richtlinie)", fr: "Windows a refusé d’enregistrer les réseaux (stratégie)", tr: "Windows ağları kaydetmeyi reddetti (ilke)", tw: "Windows 拒絕儲存網路（原則）", uk: "Windows заборонила зберігати мережі (політика)", it: "Windows ha rifiutato di salvare le reti (criterio)").into() } else { tf!("Профиль не принят: {}", "Profile rejected: {}", ar: "رُفض ملف التعريف: {}", ja: "プロファイルが受け付けられませんでした: {}", pt: "Perfil rejeitado: {}", zh: "配置文件被拒绝：{}", es: "Perfil rechazado: {}", de: "Profil abgelehnt: {}", fr: "Profil refusé : {}", tr: "Profil reddedildi: {}", tw: "設定檔遭到拒絕：{}", uk: "Профіль відхилено: {}", it: "Profilo rifiutato: {}", reason_text(reason)) });
    }
    if !connect(ssid, &guid) {
        forget(ssid);
        return Err(t!("Не удалось начать подключение", "Could not start connecting", ar: "تعذّر بدء الاتصال", ja: "接続を開始できませんでした", pt: "Não foi possível iniciar a conexão", zh: "无法开始连接", es: "No se pudo iniciar la conexión", de: "Verbindungsaufbau konnte nicht gestartet werden", fr: "Impossible de démarrer la connexion", tr: "Bağlantı başlatılamadı", tw: "無法開始連線", uk: "Не вдалося розпочати підключення", it: "Impossibile avviare la connessione").into());
    }
    Ok(ssid.to_string())
}

/// The adapter that has a saved profile of this name, if there is one.
pub fn saved(profile: &str, iface: Option<&GUID>) -> Option<GUID> {
    let (c, guid) = pick(iface)?;
    let mut xml = null_mut();
    if unsafe { WlanGetProfile(c.0, &guid, wide(profile).as_ptr(), null(), &mut xml, null_mut(), null_mut()) } != 0 {
        return None;
    }
    unsafe { WlanFreeMemory(xml as _) };
    Some(guid)
}

/// The handle and the adapter to use: `iface` when it is still there, else the first one.
fn pick(iface: Option<&GUID>) -> Option<(Client, GUID)> {
    let (c, guids) = open_all()?;
    let g = iface.and_then(|w| guids.iter().find(|g| same_iface(g, w))).or(guids.first()).copied()?;
    Some((c, g))
}

/// The profile of an 802.1X network: WPA/WPA2-Enterprise with PEAP and MSCHAPv2 inside; the credentials come separately (user data).
/// The server certificate is checked against the system's trusted roots without a prompt (a prompt cannot show in this window).
pub(super) fn eap_profile_xml(name: &str, raw: &[u8], auth: &str, hidden: bool) -> String {
    let hex: String = raw.iter().map(|b| format!("{b:02X}")).collect();
    let name = xml_escape(name);
    let enc = if auth == "WPA" { "TKIP" } else { "AES" };
    let hidden = if hidden { "<nonBroadcast>true</nonBroadcast>" } else { "" };
    format!(
        r#"<?xml version="1.0"?><WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1"><name>{name}</name><SSIDConfig><SSID><hex>{hex}</hex><name>{name}</name></SSID>{hidden}</SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode><MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{enc}</encryption><useOneX>true</useOneX></authEncryption><OneX xmlns="http://www.microsoft.com/networking/OneX/v1"><authMode>user</authMode><EAPConfig><EapHostConfig xmlns="http://www.microsoft.com/provisioning/EapHostConfig" xmlns:eapCommon="http://www.microsoft.com/provisioning/EapCommon" xmlns:baseEap="http://www.microsoft.com/provisioning/BaseEapConnectionPropertiesV1"><EapMethod><eapCommon:Type>25</eapCommon:Type><eapCommon:AuthorId>0</eapCommon:AuthorId></EapMethod><Config xmlns:baseEap="http://www.microsoft.com/provisioning/BaseEapConnectionPropertiesV1" xmlns:msPeap="http://www.microsoft.com/provisioning/MsPeapConnectionPropertiesV1" xmlns:msChapV2="http://www.microsoft.com/provisioning/MsChapV2ConnectionPropertiesV1"><baseEap:Eap><baseEap:Type>25</baseEap:Type><msPeap:EapType><msPeap:ServerValidation><msPeap:DisableUserPromptForServerValidation>true</msPeap:DisableUserPromptForServerValidation><msPeap:ServerNames></msPeap:ServerNames></msPeap:ServerValidation><msPeap:FastReconnect>true</msPeap:FastReconnect><msPeap:InnerEapOptional>false</msPeap:InnerEapOptional><baseEap:Eap><baseEap:Type>26</baseEap:Type><msChapV2:EapType><msChapV2:UseWinLogonCredentials>false</msChapV2:UseWinLogonCredentials></msChapV2:EapType></baseEap:Eap><msPeap:EnableQuarantineChecks>false</msPeap:EnableQuarantineChecks><msPeap:RequireCryptoBinding>false</msPeap:RequireCryptoBinding><msPeap:PeapExtensions/></msPeap:EapType></baseEap:Eap></Config></EapHostConfig></EAPConfig></OneX></security></MSM></WLANProfile>"#
    )
}

/// The per-user credentials of a PEAP-MSCHAPv2 profile (`domain\user` is split; every text is escaped).
pub(super) fn eap_user_xml(user: &str, pass: &str) -> String {
    let (domain, user) = user.split_once('\\').unwrap_or(("", user));
    let (d, u, p) = (xml_escape(domain), xml_escape(user), xml_escape(pass));
    format!(
        r#"<?xml version="1.0"?><EapHostUserCredentials xmlns="http://www.microsoft.com/provisioning/EapHostUserCredentials" xmlns:eapCommon="http://www.microsoft.com/provisioning/EapCommon" xmlns:baseEap="http://www.microsoft.com/provisioning/BaseEapMethodUserCredentials"><EapMethod><eapCommon:Type>25</eapCommon:Type><eapCommon:AuthorId>0</eapCommon:AuthorId></EapMethod><Credentials xmlns:eapUser="http://www.microsoft.com/provisioning/EapUserPropertiesV1" xmlns:baseEap="http://www.microsoft.com/provisioning/BaseEapUserPropertiesV1" xmlns:MsPeap="http://www.microsoft.com/provisioning/MsPeapUserPropertiesV1" xmlns:MsChapV2="http://www.microsoft.com/provisioning/MsChapV2UserPropertiesV1"><baseEap:Eap><baseEap:Type>25</baseEap:Type><MsPeap:EapType><baseEap:Eap><baseEap:Type>26</baseEap:Type><MsChapV2:EapType><MsChapV2:Username>{u}</MsChapV2:Username><MsChapV2:Password>{p}</MsChapV2:Password><MsChapV2:LogonDomain>{d}</MsChapV2:LogonDomain></MsChapV2:EapType></baseEap:Eap></MsPeap:EapType></baseEap:Eap></Credentials></EapHostUserCredentials>"#
    )
}

/// Saves an 802.1X profile with the user's credentials and starts connecting. Ok: the profile's name (deleted again if the
/// connection fails, so wrong credentials are not kept).
pub fn add_eap_and_connect(ssid: &str, raw: &[u8], auth: &str, user: &str, pass: &str, hidden: bool, iface: Option<&GUID>) -> Result<String, String> {
    let Some((c, guid)) = pick(iface) else { return Err(t!("Нет адаптера Wi-Fi", "No Wi-Fi adapter", ar: "لا يوجد محوّل Wi-Fi", ja: "Wi-Fi アダプターがありません", pt: "Sem adaptador Wi-Fi", zh: "没有 Wi-Fi 适配器", es: "No hay adaptador Wi-Fi", de: "Kein Wi-Fi-Adapter", fr: "Aucun adaptateur Wi-Fi", tr: "Wi-Fi bağdaştırıcısı yok", tw: "沒有 Wi-Fi 介面卡", uk: "Немає адаптера Wi-Fi", it: "Nessuna scheda Wi-Fi").into()) };
    let xml = wide(&eap_profile_xml(ssid, raw, auth, hidden));
    let mut reason = 0u32;
    let rc = unsafe { WlanSetProfile(c.0, &guid, 0, xml.as_ptr(), null(), 1, null(), &mut reason) };
    if rc != 0 {
        return Err(if rc == ERROR_ACCESS_DENIED { t!("Windows запретила сохранять сети (политика)", "Windows refused to save networks (policy)", ar: "رفض Windows حفظ الشبكات (النهج)", ja: "Windows がネットワークの保存を拒否しました (ポリシー)", pt: "O Windows recusou salvar redes (política)", zh: "Windows 拒绝保存网络（策略限制）", es: "Windows se negó a guardar redes (directiva)", de: "Windows verweigert das Speichern von Netzwerken (Richtlinie)", fr: "Windows a refusé d’enregistrer les réseaux (stratégie)", tr: "Windows ağları kaydetmeyi reddetti (ilke)", tw: "Windows 拒絕儲存網路（原則）", uk: "Windows заборонила зберігати мережі (політика)", it: "Windows ha rifiutato di salvare le reti (criterio)").into() } else { tf!("Профиль не принят: {}", "Profile rejected: {}", ar: "رُفض ملف التعريف: {}", ja: "プロファイルが受け付けられませんでした: {}", pt: "Perfil rejeitado: {}", zh: "配置文件被拒绝：{}", es: "Perfil rechazado: {}", de: "Profil abgelehnt: {}", fr: "Profil refusé : {}", tr: "Profil reddedildi: {}", tw: "設定檔遭到拒絕：{}", uk: "Профіль відхилено: {}", it: "Profilo rifiutato: {}", reason_text(reason)) });
    }
    let mut creds = wide(&eap_user_xml(user, pass));
    let rc = unsafe { WlanSetProfileEapXmlUserData(c.0, &guid, wide(ssid).as_ptr(), 0, creds.as_ptr(), null()) };
    creds.fill(0); // the password is in there: not left in freed memory
    if rc != 0 {
        forget(ssid);
        return Err(tf!("Не удалось сохранить учётные данные: {}", "Could not save the credentials: {}", ar: "تعذّر حفظ بيانات الاعتماد: {}", ja: "資格情報を保存できませんでした: {}", pt: "Não foi possível salvar as credenciais: {}", zh: "无法保存凭据：{}", es: "No se pudieron guardar las credenciales: {}", de: "Die Anmeldeinformationen konnten nicht gespeichert werden: {}", fr: "Impossible d’enregistrer les identifiants : {}", tr: "Kimlik bilgileri kaydedilemedi: {}", tw: "無法儲存認證：{}", uk: "Не вдалося зберегти облікові дані: {}", it: "Impossibile salvare le credenziali: {}", reason_text(rc)));
    }
    if !connect(ssid, &guid) {
        forget(ssid);
        return Err(t!("Не удалось начать подключение", "Could not start connecting", ar: "تعذّر بدء الاتصال", ja: "接続を開始できませんでした", pt: "Não foi possível iniciar a conexão", zh: "无法开始连接", es: "No se pudo iniciar la conexión", de: "Verbindungsaufbau konnte nicht gestartet werden", fr: "Impossible de démarrer la connexion", tr: "Bağlantı başlatılamadı", tw: "無法開始連線", uk: "Не вдалося розпочати підключення", it: "Impossibile avviare la connessione").into());
    }
    Ok(ssid.to_string())
}
