//! Who may do what with a key: the list, and granting or removing one account.
use crate::gui::*;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Security::{Authorization::*, *};
use windows_sys::Win32::System::Registry::{KEY_ALL_ACCESS, KEY_EXECUTE, KEY_READ, KEY_WRITE};
use windows_sys::Win32::System::SystemServices::{
    ACCESS_ALLOWED_ACE_TYPE, ACCESS_DENIED_ACE_TYPE, ACCESS_DENIED_CALLBACK_ACE_TYPE,
    ACCESS_DENIED_CALLBACK_OBJECT_ACE_TYPE, ACCESS_DENIED_OBJECT_ACE_TYPE,
};
use winrust_common::{t, tf};

/// The path as the security functions spell it.
fn object(path: &str) -> Vec<u16> {
    let (root, sub) = path.split_once('\\').unwrap_or((path, ""));
    let root = match root {
        "HKEY_CLASSES_ROOT" => "CLASSES_ROOT",
        "HKEY_CURRENT_USER" => "CURRENT_USER",
        "HKEY_LOCAL_MACHINE" => "MACHINE",
        "HKEY_USERS" => "USERS",
        _ => "CONFIG",
    };
    w(&if sub.is_empty() { root.to_string() } else { format!("{root}\\{sub}") })
}

fn account(sid: PSID) -> String {
    let (mut name, mut domain) = ([0u16; 256], [0u16; 256]);
    let (mut n, mut d, mut kind) = (256u32, 256u32, 0);
    if unsafe { LookupAccountSidW(null(), sid, name.as_mut_ptr(), &mut n, domain.as_mut_ptr(), &mut d, &mut kind) } == 0 {
        return "?".into();
    }
    let (name, domain) = (from_w(&name), from_w(&domain));
    if domain.is_empty() { name } else { format!("{domain}\\{name}") }
}

struct Dacl {
    acl: *mut ACL,
    descriptor: PSECURITY_DESCRIPTOR,
}
impl Drop for Dacl {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::LocalFree(self.descriptor) };
    }
}

fn read(path: &str) -> Result<Dacl, u32> {
    let mut d = Dacl { acl: null_mut(), descriptor: null_mut() };
    let e = unsafe { GetNamedSecurityInfoW(object(path).as_ptr(), SE_REGISTRY_KEY, DACL_SECURITY_INFORMATION, null_mut(), null_mut(), &mut d.acl, null_mut(), &mut d.descriptor) };
    if e == 0 { Ok(d) } else { Err(e) }
}

fn list(path: &str) -> Result<String, u32> {
    let d = read(path)?;
    let mut out = String::new();
    let count = if d.acl.is_null() { 0 } else { unsafe { (*d.acl).AceCount } };
    for i in 0..count as u32 {
        let mut ace = null_mut();
        if unsafe { GetAce(d.acl, i, &mut ace) } == 0 {
            continue;
        }
        // allow (0) and deny (1) entries share this layout; others are not listed
        let a = unsafe { &*(ace as *const ACCESS_ALLOWED_ACE) };
        if a.Header.AceType > 1 {
            continue;
        }
        let rights = if a.Mask & KEY_ALL_ACCESS == KEY_ALL_ACCESS || a.Mask & 0x1000_0000 != 0 {
            t!("полный доступ", "full control", ar: "التحكم الكامل", tw: "完全控制", uk: "повний доступ", es: "control total", fr: "contrôle total", de: "Vollzugriff", tr: "tam denetim", pl: "pełna kontrola")
        } else if a.Mask & KEY_READ == KEY_READ || a.Mask & 0x8000_0000 != 0 {
            t!("чтение", "read", ar: "القراءة", tw: "讀取", uk: "читання", es: "lectura", fr: "lecture", de: "Lesen", tr: "okuma", pl: "odczyt")
        } else {
            t!("особые права", "special rights", ar: "حقوق خاصة", tw: "特殊權限", uk: "особливі права", es: "derechos especiales", fr: "droits particuliers", de: "spezielle Rechte", tr: "özel haklar", pl: "uprawnienia specjalne")
        };
        let deny = if a.Header.AceType == 1 { t!("ЗАПРЕТ: ", "DENY: ", ar: "رفض: ", tw: "拒絕: ", uk: "ЗАБОРОНА: ", es: "DENEGAR: ", fr: "REFUS : ", de: "VERWEIGERT: ", tr: "ENGELLENDİ: ", pl: "ODMOWA: ") } else { "" };
        let inherited = if a.Header.AceFlags & INHERITED_ACE as u8 != 0 { t!(" (унаследовано)", " (inherited)", ar: " (موروث)", tw: " (繼承)", uk: " (успадковано)", es: " (heredado)", fr: " (hérité)", de: " (geerbt)", tr: " (devralındı)", pl: " (dziedziczone)") } else { "" };
        out += &format!("{}: {deny}{rights}{inherited}\n", account((&a.SidStart as *const u32 as *mut u32).cast()));
    }
    Ok(out)
}

struct LocalAcl(*mut ACL);
impl Drop for LocalAcl {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { LocalFree(self.0.cast()) };
        }
    }
}

struct BuiltDacl {
    acl: LocalAcl,
    protect: bool,
}

fn lookup_sid(user: &str) -> Result<Vec<u8>, u32> {
    let name = w(user);
    let (mut sid_len, mut dom_len, mut kind) = (0u32, 0u32, 0);
    if unsafe { LookupAccountNameW(null(), name.as_ptr(), null_mut(), &mut sid_len, null_mut(), &mut dom_len, &mut kind) } == 0 {
        let e = unsafe { GetLastError() };
        if e != ERROR_INSUFFICIENT_BUFFER {
            return Err(e);
        }
    }
    let (mut sid, mut dom) = (vec![0u8; sid_len as usize], vec![0u16; dom_len as usize]);
    if unsafe { LookupAccountNameW(null(), name.as_ptr(), sid.as_mut_ptr().cast(), &mut sid_len, dom.as_mut_ptr(), &mut dom_len, &mut kind) } == 0 {
        return Err(unsafe { GetLastError() });
    }
    Ok(sid)
}

/// Maps generic bits to registry key rights so inherited generic masks compare cleanly with KEY_*.
fn expand_mask(mut mask: u32) -> u32 {
    if mask & GENERIC_ALL != 0 { mask |= KEY_ALL_ACCESS; }
    if mask & GENERIC_READ != 0 { mask |= KEY_READ; }
    if mask & GENERIC_WRITE != 0 { mask |= KEY_WRITE; }
    if mask & GENERIC_EXECUTE != 0 { mask |= KEY_EXECUTE; }
    mask & !(GENERIC_ALL | GENERIC_READ | GENERIC_WRITE | GENERIC_EXECUTE)
}

unsafe fn ace_parts(ace: *const std::ffi::c_void) -> Option<(u8, u8, u32, PSID)> {
    let hdr = unsafe { &*(ace as *const ACE_HEADER) };
    if hdr.AceType > 1 || (hdr.AceSize as usize) < size_of::<ACCESS_ALLOWED_ACE>() {
        return None;
    }
    let a = unsafe { &*(ace as *const ACCESS_ALLOWED_ACE) };
    Some((a.Header.AceType, a.Header.AceFlags, a.Mask, (&a.SidStart as *const u32 as *mut u32).cast()))
}

fn is_deny_ace(ace_type: u8) -> bool {
    matches!(
        ace_type as u32,
        ACCESS_DENIED_ACE_TYPE
            | ACCESS_DENIED_OBJECT_ACE_TYPE
            | ACCESS_DENIED_CALLBACK_ACE_TYPE
            | ACCESS_DENIED_CALLBACK_OBJECT_ACE_TYPE
    )
}

/// True when inherited ACEs for `sid` would survive `SetEntriesInAclW` and defeat a revoke or restriction.
fn needs_protect(acl: *mut ACL, sid: PSID, mode: ACCESS_MODE, mask: u32) -> bool {
    if acl.is_null() {
        return false;
    }
    let target = expand_mask(mask);
    let count = unsafe { (*acl).AceCount } as u32;
    for i in 0..count {
        let mut ace = null_mut();
        if unsafe { GetAce(acl, i, &mut ace) } == 0 {
            continue;
        }
        let Some((kind, flags, ace_mask, ace_sid)) = (unsafe { ace_parts(ace) }) else { continue };
        if flags & INHERITED_ACE as u8 == 0 || unsafe { EqualSid(ace_sid, sid) } == 0 {
            continue;
        }
        if mode == REVOKE_ACCESS {
            return true;
        }
        if mode == SET_ACCESS && kind as u32 == ACCESS_ALLOWED_ACE_TYPE && expand_mask(ace_mask) & !target != 0 {
            return true;
        }
    }
    false
}

/// Copies `acl` into a canonical explicit ACL (deny before allow, `INHERITED_ACE` cleared),
/// dropping ACEs for `drop_sid` that should not survive inheritance breaking.
fn to_explicit_acl(acl: *mut ACL, drop_sid: PSID, drop_all_for_sid: bool) -> Result<Vec<u32>, u32> {
    if acl.is_null() || unsafe { IsValidAcl(acl) } == 0 {
        return Err(ERROR_INVALID_PARAMETER);
    }
    let (acl_size, rev, count) = unsafe { ((*acl).AclSize as u32, (*acl).AclRevision as u32, (*acl).AceCount as u32) };
    let words = (acl_size as usize).div_ceil(4);
    let mut buf = vec![0u32; words];
    if unsafe { InitializeAcl(buf.as_mut_ptr().cast(), (words * 4) as u32, rev) } == 0 {
        return Err(unsafe { GetLastError() });
    }
    let mut scratch = Vec::<u32>::new();
    for deny_pass in [true, false] {
        for i in 0..count {
            let mut ace = null_mut();
            if unsafe { GetAce(acl, i, &mut ace) } == 0 {
                continue;
            }
            let hdr = unsafe { &*(ace as *const ACE_HEADER) };
            if is_deny_ace(hdr.AceType) != deny_pass {
                continue;
            }
            if let Some((_, flags, _, ace_sid)) = unsafe { ace_parts(ace) }
                && unsafe { EqualSid(ace_sid, drop_sid) } != 0
                && (drop_all_for_sid || flags & INHERITED_ACE as u8 != 0)
            {
                continue;
            }
            let len = hdr.AceSize as usize;
            scratch.resize(len.div_ceil(4), 0);
            unsafe {
                std::ptr::copy_nonoverlapping(ace as *const u8, scratch.as_mut_ptr().cast(), len);
                (*(scratch.as_mut_ptr() as *mut ACE_HEADER)).AceFlags &= !(INHERITED_ACE as u8);
                if AddAce(buf.as_mut_ptr().cast(), rev, u32::MAX, scratch.as_ptr().cast(), len as u32) == 0 {
                    return Err(GetLastError());
                }
            }
        }
    }
    Ok(buf)
}

fn build_dacl(old: *mut ACL, sid: PSID, mode: ACCESS_MODE, mask: u32) -> Result<BuiltDacl, u32> {
    if old.is_null() && mode == REVOKE_ACCESS {
        return Err(ERROR_INVALID_PARAMETER);
    }
    let protect = needs_protect(old, sid, mode, mask);
    let mut converted = if protect { Some(to_explicit_acl(old, sid, mode == REVOKE_ACCESS)?) } else { None };
    let base = converted.as_mut().map_or(old, |b| b.as_mut_ptr().cast());
    let mut entry: EXPLICIT_ACCESS_W = unsafe { std::mem::zeroed() };
    entry.grfAccessPermissions = mask;
    entry.grfAccessMode = mode;
    entry.grfInheritance = CONTAINER_INHERIT_ACE;
    unsafe { BuildTrusteeWithSidW(&mut entry.Trustee, sid) };
    let mut new: *mut ACL = null_mut();
    let e = unsafe { SetEntriesInAclW(1, &entry, base, &mut new) };
    if e != 0 {
        return Err(e);
    }
    Ok(BuiltDacl { acl: LocalAcl(new), protect })
}

fn change(path: &str, user: &str, mode: ACCESS_MODE, mask: u32) -> Result<(), u32> {
    let d = read(path)?;
    let sid = lookup_sid(user)?;
    let built = build_dacl(d.acl, sid.as_ptr() as PSID, mode, mask)?;
    let info = DACL_SECURITY_INFORMATION | if built.protect { PROTECTED_DACL_SECURITY_INFORMATION } else { 0 };
    let e = unsafe { SetNamedSecurityInfoW(object(path).as_ptr(), SE_REGISTRY_KEY, info, null_mut(), null_mut(), built.acl.0, null()) };
    if e == 0 { Ok(()) } else { Err(e) }
}

/// Shows the list, then offers to change it.
pub fn dialog(h: HWND, path: &str) {
    let text = match list(path) {
        Ok(t) => t,
        Err(e) => return os_error(h, path, e),
    };
    if !confirm(h, &tf!("{path}\n\n{text}\nИзменить права?", "{path}\n\n{text}\nChange the permissions?", ar: "{path}\n\n{text}\nهل تريد تغيير الأذونات؟", tw: "{path}\n\n{text}\n要變更權限嗎？", uk: "{path}\n\n{text}\nЗмінити права?", es: "{path}\n\n{text}\n¿Cambiar los permisos?", fr: "{path}\n\n{text}\nModifier les autorisations ?", de: "{path}\n\n{text}\nDie Berechtigungen ändern?", tr: "{path}\n\n{text}\nİzinler değiştirilsin mi?", pl: "{path}\n\n{text}\nZmienić uprawnienia?")) {
        return;
    }
    let Some(user) = prompt(h, t!("Учётная запись", "Account", ar: "الحساب", tw: "帳戶", uk: "Обліковий запис", es: "Cuenta", fr: "Compte", de: "Konto", tr: "Hesap", pl: "Konto"), "").filter(|s| !s.is_empty()) else { return };
    let what = t!("Права: чтение, полный или убрать (r / f / -)", "Rights: read, full or remove (r / f / -)", ar: "الحقوق: القراءة أو التحكم الكامل أو الإزالة (r / f / -)", tw: "權限：讀取、完全控制或移除 (r / f / -)", uk: "Права: читання, повний або прибрати (r / f / -)", es: "Derechos: lectura, total o quitar (r / f / -)", fr: "Droits : lecture, total ou retirer (r / f / -)", de: "Rechte: Lesen, Vollzugriff oder entfernen (r / f / -)", tr: "Haklar: okuma, tam veya kaldır (r / f / -)", pl: "Uprawnienia: odczyt, pełna kontrola lub usunięcie (r / f / -)");
    let Some(choice) = prompt(h, what, "r") else { return };
    let (mode, mask) = match choice.trim() {
        // SET, not GRANT: that one adds to what the account has, and "read" left full control as it was
        "r" => (SET_ACCESS, KEY_READ),
        "f" => (SET_ACCESS, KEY_ALL_ACCESS),
        "-" => (REVOKE_ACCESS, 0),
        _ => return,
    };
    let ask = tf!("Изменить права «{user}» на этот раздел?\n{path}", "Change what '{user}' may do with this key?\n{path}", ar: "هل تريد تغيير ما يمكن لـ '{user}' فعله بهذا المفتاح؟\n{path}", tw: "要變更「{user}」對此機碼的權限嗎？\n{path}", uk: "Змінити права «{user}» на цей розділ?\n{path}", es: "¿Cambiar lo que «{user}» puede hacer con esta clave?\n{path}", fr: "Modifier ce que « {user} » peut faire avec cette clé ?\n{path}", de: "Ändern, was „{user}“ mit diesem Schlüssel tun darf?\n{path}", tr: "\"{user}\" hesabının bu anahtarda yapabilecekleri değiştirilsin mi?\n{path}", pl: "Zmienić uprawnienia użytkownika „{user}” do tego klucza?\n{path}");
    if !confirm(h, &ask) {
        return;
    }
    match change(path, &user, mode, mask) {
        Ok(()) => info(h, &list(path).unwrap_or_default()),
        Err(e) => os_error(h, path, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn well_known_sid(kind: WELL_KNOWN_SID_TYPE) -> Vec<u8> {
        let mut len = SECURITY_MAX_SID_SIZE;
        let mut sid = vec![0u8; len as usize];
        assert_ne!(unsafe { CreateWellKnownSid(kind, null_mut(), sid.as_mut_ptr().cast(), &mut len) }, 0);
        sid.truncate(len as usize);
        sid
    }

    /// Builds an in-memory ACL from `(deny, flags, mask, sid)` tuples without touching the registry.
    fn make_acl(entries: &[(bool, u32, u32, &[u8])]) -> Vec<u32> {
        let mut buf = vec![0u32; 512];
        assert_ne!(unsafe { InitializeAcl(buf.as_mut_ptr().cast(), (buf.len() * 4) as u32, ACL_REVISION) }, 0);
        for &(deny, flags, mask, sid) in entries {
            let ok = unsafe {
                if deny {
                    AddAccessDeniedAceEx(buf.as_mut_ptr().cast(), ACL_REVISION, flags, mask, sid.as_ptr() as PSID)
                } else {
                    AddAccessAllowedAceEx(buf.as_mut_ptr().cast(), ACL_REVISION, flags, mask, sid.as_ptr() as PSID)
                }
            };
            assert_ne!(ok, 0);
        }
        buf
    }

    struct AceView {
        deny: bool,
        flags: u8,
        mask: u32,
        sid: Vec<u8>,
    }

    fn inspect_acl(acl: *mut ACL) -> Vec<AceView> {
        assert!(!acl.is_null());
        let count = unsafe { (*acl).AceCount } as u32;
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let mut ace = null_mut();
            assert_ne!(unsafe { GetAce(acl, i, &mut ace) }, 0);
            let (kind, flags, mask, psid) = unsafe { ace_parts(ace) }.expect("allow/deny ACE");
            let len = unsafe { GetLengthSid(psid) } as usize;
            let sid = unsafe { std::slice::from_raw_parts(psid as *const u8, len) }.to_vec();
            out.push(AceView { deny: kind as u32 == ACCESS_DENIED_ACE_TYPE, flags, mask, sid });
        }
        out
    }

    fn same_sid(a: &[u8], b: &[u8]) -> bool {
        unsafe { EqualSid(a.as_ptr() as PSID, b.as_ptr() as PSID) != 0 }
    }

    #[test]
    fn null_dacl_refuses_revoke() {
        let users = well_known_sid(WinBuiltinUsersSid);
        assert_eq!(build_dacl(null_mut(), users.as_ptr() as PSID, REVOKE_ACCESS, 0).err(), Some(ERROR_INVALID_PARAMETER));
    }

    #[test]
    fn revoke_inherited_ace_breaks_inheritance_and_preserves_other_sids() {
        let admins = well_known_sid(WinBuiltinAdministratorsSid);
        let users = well_known_sid(WinBuiltinUsersSid);
        let inh = INHERITED_ACE | CONTAINER_INHERIT_ACE;
        let mut acl = make_acl(&[(false, inh, KEY_ALL_ACCESS, &admins), (false, inh, KEY_READ, &users)]);

        let built = build_dacl(acl.as_mut_ptr().cast(), users.as_ptr() as PSID, REVOKE_ACCESS, 0).expect("revoke");
        assert!(built.protect);
        let aces = inspect_acl(built.acl.0);
        assert!(aces.iter().all(|a| !same_sid(&a.sid, &users)), "Users ACE must be removed");
        assert_eq!(aces.len(), 1);
        assert!(same_sid(&aces[0].sid, &admins));
        assert_eq!(aces[0].mask, KEY_ALL_ACCESS);
        assert_eq!(aces[0].flags & INHERITED_ACE as u8, 0, "Administrators ACE must become explicit");
        assert_ne!(aces[0].flags & CONTAINER_INHERIT_ACE as u8, 0);
    }

    #[test]
    fn restrict_inherited_full_control_to_read_breaks_inheritance() {
        let admins = well_known_sid(WinBuiltinAdministratorsSid);
        let users = well_known_sid(WinBuiltinUsersSid);
        let inh = INHERITED_ACE | CONTAINER_INHERIT_ACE;
        let mut acl = make_acl(&[(false, inh, KEY_ALL_ACCESS, &admins), (false, inh, KEY_ALL_ACCESS, &users)]);

        let built = build_dacl(acl.as_mut_ptr().cast(), users.as_ptr() as PSID, SET_ACCESS, KEY_READ).expect("set read");
        assert!(built.protect);
        let aces = inspect_acl(built.acl.0);
        assert!(aces.iter().all(|a| a.flags & INHERITED_ACE as u8 == 0));
        let user_aces: Vec<_> = aces.iter().filter(|a| same_sid(&a.sid, &users)).collect();
        assert_eq!(user_aces.len(), 1);
        assert!(!user_aces[0].deny);
        assert_eq!(user_aces[0].mask, KEY_READ);
        assert_ne!(user_aces[0].flags & CONTAINER_INHERIT_ACE as u8, 0);
        let admin_aces: Vec<_> = aces.iter().filter(|a| same_sid(&a.sid, &admins)).collect();
        assert_eq!(admin_aces.len(), 1);
        assert_eq!(admin_aces[0].mask, KEY_ALL_ACCESS);
    }

    #[test]
    fn restrict_inherited_generic_all_to_read_breaks_inheritance() {
        let admins = well_known_sid(WinBuiltinAdministratorsSid);
        let users = well_known_sid(WinBuiltinUsersSid);
        let inh = INHERITED_ACE | CONTAINER_INHERIT_ACE;
        let mut acl = make_acl(&[(false, inh, KEY_ALL_ACCESS, &admins), (false, inh, GENERIC_ALL, &users)]);

        let built = build_dacl(acl.as_mut_ptr().cast(), users.as_ptr() as PSID, SET_ACCESS, KEY_READ).expect("set read");
        assert!(built.protect);
        let aces = inspect_acl(built.acl.0);
        let user_aces: Vec<_> = aces.iter().filter(|a| same_sid(&a.sid, &users)).collect();
        assert_eq!(user_aces.len(), 1);
        assert_eq!(user_aces[0].mask, KEY_READ);
    }

    #[test]
    fn without_matching_inherited_ace_keeps_inheritance() {
        let admins = well_known_sid(WinBuiltinAdministratorsSid);
        let users = well_known_sid(WinBuiltinUsersSid);
        let inh = INHERITED_ACE | CONTAINER_INHERIT_ACE;
        let mut acl = make_acl(&[(false, CONTAINER_INHERIT_ACE, KEY_ALL_ACCESS, &users), (false, inh, KEY_ALL_ACCESS, &admins)]);

        let revoked = build_dacl(acl.as_mut_ptr().cast(), users.as_ptr() as PSID, REVOKE_ACCESS, 0).expect("revoke explicit");
        assert!(!revoked.protect);
        let aces = inspect_acl(revoked.acl.0);
        assert!(aces.iter().all(|a| !same_sid(&a.sid, &users)));
        assert_eq!(aces.len(), 1);
        assert_ne!(aces[0].flags & INHERITED_ACE as u8, 0, "unrelated inherited ACE stays inherited");

        let downgraded = build_dacl(acl.as_mut_ptr().cast(), users.as_ptr() as PSID, SET_ACCESS, KEY_READ).expect("set read explicit");
        assert!(!downgraded.protect);
        let aces = inspect_acl(downgraded.acl.0);
        let user_aces: Vec<_> = aces.iter().filter(|a| same_sid(&a.sid, &users)).collect();
        assert_eq!(user_aces.len(), 1);
        assert_eq!(user_aces[0].mask, KEY_READ);
    }

    #[test]
    fn elevating_inherited_read_to_full_keeps_inheritance() {
        let admins = well_known_sid(WinBuiltinAdministratorsSid);
        let users = well_known_sid(WinBuiltinUsersSid);
        let inh = INHERITED_ACE | CONTAINER_INHERIT_ACE;
        let mut acl = make_acl(&[(false, inh, KEY_ALL_ACCESS, &admins), (false, inh, KEY_READ, &users)]);

        let built = build_dacl(acl.as_mut_ptr().cast(), users.as_ptr() as PSID, SET_ACCESS, KEY_ALL_ACCESS).expect("grant full");
        assert!(!built.protect);
        let aces = inspect_acl(built.acl.0);
        assert!(aces.iter().any(|a| same_sid(&a.sid, &users) && a.mask == KEY_ALL_ACCESS && a.flags & INHERITED_ACE as u8 == 0));
    }

    #[test]
    fn breaking_inheritance_preserves_canonical_deny_before_allow_order() {
        let system = well_known_sid(WinLocalSystemSid);
        let admins = well_known_sid(WinBuiltinAdministratorsSid);
        let world = well_known_sid(WinWorldSid);
        let users = well_known_sid(WinBuiltinUsersSid);
        let inh = INHERITED_ACE | CONTAINER_INHERIT_ACE;
        // Canonical input: explicit allow (SYSTEM), then inherited deny (Everyone), then inherited allows (Admins, Users).
        let mut acl = make_acl(&[
            (false, CONTAINER_INHERIT_ACE, KEY_ALL_ACCESS, &system),
            (true, inh, KEY_WRITE, &world),
            (false, inh, KEY_ALL_ACCESS, &admins),
            (false, inh, KEY_ALL_ACCESS, &users),
        ]);

        let built = build_dacl(acl.as_mut_ptr().cast(), users.as_ptr() as PSID, REVOKE_ACCESS, 0).expect("revoke");
        assert!(built.protect);
        let aces = inspect_acl(built.acl.0);
        assert_eq!(aces.len(), 3);
        assert!(aces.iter().all(|a| a.flags & INHERITED_ACE as u8 == 0));
        assert!(aces.iter().all(|a| !same_sid(&a.sid, &users)));
        // Converted deny ACE must precede all allow ACEs (canonical Windows order).
        assert!(aces[0].deny && same_sid(&aces[0].sid, &world) && aces[0].mask == KEY_WRITE);
        assert!(!aces[1].deny && same_sid(&aces[1].sid, &system));
        assert!(!aces[2].deny && same_sid(&aces[2].sid, &admins));
    }

    #[test]
    fn lookup_sid_roundtrips_builtin_users_and_rejects_unknown() {
        let users = well_known_sid(WinBuiltinUsersSid);
        let name = account(users.as_ptr() as PSID);
        assert_ne!(name, "?");
        let resolved = lookup_sid(&name).expect("lookup localized Users account");
        assert!(same_sid(&resolved, &users));
        assert!(lookup_sid("NonExistentWinRustAccount_2830").is_err());
    }
}
