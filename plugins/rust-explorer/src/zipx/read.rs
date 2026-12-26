use super::*; use super::pick::chosen; use super::inflate::{bad, inflate}; use super::names::decode_name; use super::write::{U32_MAX, from_dos, set_mtime}; use std::{fs, io::{self, BufWriter, Read, Seek, SeekFrom}, path::{Component, Path, PathBuf}, time::{UNIX_EPOCH}};
// ---------- ZIP container: reading ----------

use std::borrow::Cow;

pub(super) struct Entry {
    time: (u16, u16),
    method: u16,
    flags: u16,
    crc: u32,
    csize: u64,
    pub(super) usize: u64,
    offset: u64,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}

fn read_at<F: Read + Seek>(f: &mut F, pos: u64, n: usize) -> io::Result<Vec<u8>> {
    f.seek(SeekFrom::Start(pos))?;
    let mut v = vec![0; n];
    f.read_exact(&mut v)?;
    Ok(v)
}

// Browsing can borrow UTF-8 names directly from the directory buffer. Only extraction
// needs to keep every entry after the directory has been validated.
pub(super) fn central_directory<F: Read + Seek>(f: &mut F, mut visit: impl FnMut(Cow<'_, str>, Entry)) -> io::Result<()> {
    #[cfg(windows)]
    let code_page = unsafe { windows_sys::Win32::Globalization::GetOEMCP() };
    #[cfg(not(windows))]
    let code_page = 0;
    let end = f.seek(SeekFrom::End(0))?;
    let tail_len = end.min(22 + 65535);
    let tail = read_at(f, end - tail_len, tail_len as usize)?;
    let at = (0..tail.len().saturating_sub(21)).rev().find(|&i| u32_at(&tail, i) == 0x0605_4b50).ok_or_else(|| bad(winrust_common::t!("Это не ZIP-архив", "not a ZIP archive", ar: "ليس أرشيف ZIP", zh: "文件不是 ZIP 压缩包", tw: "檔案不是 ZIP 壓縮檔", ja: "ZIP ファイルではありません", pt: "Não é um arquivo ZIP", cs: "Nejde o archiv ZIP", es: "No es un archivo ZIP", de: "Kein ZIP-Archiv", fr: "Ce fichier n’est pas une archive ZIP", tr: "ZIP arşivi değil", ko: "ZIP 파일이 아닙니다", uk: "Це не ZIP-архів", it: "non è un archivio ZIP")))?;
    let eocd = end - tail_len + at as u64;
    let (mut count, mut size, mut start) = (u16_at(&tail, at + 10) as u64, u32_at(&tail, at + 12) as u64, u32_at(&tail, at + 16) as u64);
    let mut dir_end = eocd; // what stands right after the directory
    if (count == 0xFFFF || size == U32_MAX || start == U32_MAX) && eocd >= 20 {
        let loc = read_at(f, eocd - 20, 20)?;
        if u32_at(&loc, 0) == 0x0706_4b50 {
            dir_end = u64_at(&loc, 8);
            let mut z = read_at(f, dir_end, 56)?;
            if u32_at(&z, 0) != 0x0606_4b50 && eocd >= 76 { // moved by data before the archive: it stands right before its locator
                dir_end = eocd - 76;
                z = read_at(f, dir_end, 56)?;
            }
            if u32_at(&z, 0) != 0x0606_4b50 {
                return Err(bad(winrust_common::t!("Каталог ZIP64 повреждён", "broken ZIP64 directory", ar: "دليل ZIP64 تالف", zh: "ZIP64 目录已损坏", tw: "ZIP64 目錄已損毀", ja: "ZIP64 ディレクトリが破損しています", pt: "Diretório ZIP64 danificado", cs: "Poškozený adresář ZIP64", es: "Directorio ZIP64 dañado", de: "ZIP64-Verzeichnis beschädigt", fr: "Répertoire ZIP64 endommagé", tr: "ZIP64 dizini bozuk", ko: "ZIP64 디렉터리 손상", uk: "Каталог ZIP64 пошкоджено", it: "directory ZIP64 danneggiata")));
            }
            (count, size, start) = (u64_at(&z, 32), u64_at(&z, 40), u64_at(&z, 48));
        }
    }
    if size > 1 << 30 {
        return Err(bad(winrust_common::t!("Центральный каталог слишком велик", "central directory is too big", ar: "الدليل المركزي كبير جدًا", zh: "压缩包中央目录过大", tw: "壓縮檔中央目錄過大", ja: "中央ディレクトリが大きすぎます", pt: "Diretório central muito grande", cs: "Příliš velký centrální adresář", es: "Directorio central demasiado grande", de: "Zentrales Verzeichnis zu groß", fr: "Répertoire central trop volumineux", tr: "Merkez dizin çok büyük", ko: "중앙 디렉터리가 너무 큽니다", uk: "Центральний каталог завеликий", it: "la directory centrale è troppo grande")));
    }
    // A self-extracting archive has a program before it, and its offsets may not count that: then the directory is not at `start`.
    let in_place = count == 0 || read_at(f, start, 4).is_ok_and(|b| u32_at(&b, 0) == 0x0201_4b50);
    let before = if in_place { 0 } else { dir_end.saturating_sub(start.saturating_add(size)) };
    let cd = read_at(f, start + before, size as usize)?;
    let mut i = 0usize;
    for _ in 0..count {
        if i + 46 > cd.len() || u32_at(&cd, i) != 0x0201_4b50 {
            return Err(bad(winrust_common::t!("Повреждён центральный каталог", "broken central directory", ar: "دليل مركزي تالف", zh: "压缩包中央目录已损坏", tw: "壓縮檔中央目錄已損毀", ja: "中央ディレクトリが破損しています", pt: "Diretório central danificado", cs: "Poškozený centrální adresář", es: "Directorio central dañado", de: "Zentrales Verzeichnis beschädigt", fr: "Répertoire central endommagé", tr: "Merkez dizin bozuk", ko: "중앙 디렉터리 손상", uk: "Центральний каталог пошкоджено", it: "directory centrale danneggiata")));
        }
        let (flags, method) = (u16_at(&cd, i + 8), u16_at(&cd, i + 10));
        let (nl, el, cl) = (u16_at(&cd, i + 28) as usize, u16_at(&cd, i + 30) as usize, u16_at(&cd, i + 32) as usize);
        if i + 46 + nl + el + cl > cd.len() {
            return Err(bad(winrust_common::t!("Повреждён центральный каталог", "broken central directory", ar: "دليل مركزي تالف", zh: "压缩包中央目录已损坏", tw: "壓縮檔中央目錄已損毀", ja: "中央ディレクトリが破損しています", pt: "Diretório central danificado", cs: "Poškozený centrální adresář", es: "Directorio central dañado", de: "Zentrales Verzeichnis beschädigt", fr: "Répertoire central endommagé", tr: "Merkez dizin bozuk", ko: "중앙 디렉터리 손상", uk: "Центральний каталог пошкоджено", it: "directory centrale danneggiata")));
        }
        let mut e = Entry {
            time: (u16_at(&cd, i + 12), u16_at(&cd, i + 14)),
            method,
            flags,
            crc: u32_at(&cd, i + 16),
            csize: u32_at(&cd, i + 20) as u64,
            usize: u32_at(&cd, i + 24) as u64,
            offset: u32_at(&cd, i + 42) as u64,
        };
        let mut x = &cd[i + 46 + nl..i + 46 + nl + el];
        while x.len() >= 4 {
            let (id, sz) = (u16_at(x, 0), u16_at(x, 2) as usize);
            if x.len() < 4 + sz {
                break;
            }
            if id == 1 {
                let mut f = &x[4..4 + sz];
                for field in [&mut e.usize, &mut e.csize, &mut e.offset] {
                    if *field == U32_MAX && f.len() >= 8 {
                        *field = u64_at(f, 0);
                        f = &f[8..];
                    }
                }
            }
            x = &x[4 + sz..];
        }
        e.offset = e.offset.saturating_add(before);
        visit(decode_name(&cd[i + 46..i + 46 + nl], flags, code_page), e);
        i += 46 + nl + el + cl;
    }
    Ok(())
}

/// The path of an entry under `out`, or None for one that would land outside it (zip-slip) or has no name.
pub fn safe_path(out: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let mut p = out.to_path_buf();
    let mut any = false;
    for c in name.replace('\\', "/").split('/') {
        match c {
            "" | "." => continue,
            ".." => return Err(format!("{name}: {}", winrust_common::t!("Имя ведёт за пределы папки", "the name leads out of the folder", ar: "يؤدي الاسم إلى خارج المجلد", zh: "路径超出目标文件夹", tw: "路徑超出目的資料夾", ja: "パスが展開先の外を指しています", pt: "Caminho fora da pasta de destino", cs: "Cesta vede mimo cílovou složku", es: "La ruta sale de la carpeta de destino", de: "Pfad außerhalb des Zielordners", fr: "Chemin hors du dossier cible", tr: "Yol hedef klasörün dışında", ko: "대상 폴더를 벗어난 경로", uk: "Шлях виходить за межі теки", it: "il nome porta fuori dalla cartella"))),
            _ if Path::new(c).components().any(|k| !matches!(k, Component::Normal(_))) || c.contains(':') => return Err(format!("{name}: {}", winrust_common::t!("Неверное имя", "bad name", ar: "اسم غير صالح", zh: "文件名无效", tw: "檔名無效", ja: "ファイル名が無効です", pt: "Nome inválido", cs: "Neplatný název", es: "Nombre no válido", de: "Ungültiger Name", fr: "Nom invalide", tr: "Geçersiz ad", ko: "잘못된 이름", uk: "Хибне ім’я", it: "nome non valido"))),
            _ => {
                p.push(plain_name(c));
                any = true;
            }
        }
    }
    Ok(any.then_some(p))
}

/// One row of an archive browsed like a folder.
pub struct Item {
    pub name: String,
    pub dir: bool,
    pub size: u64,
    pub time: (u16, u16),
}

/// What is directly inside the folder `inner` ('/' separated, "" = the top) of the archive. Folders that exist only as a part
/// of a file's path are listed too.
pub fn list_dir(archive: &Path, inner: &str) -> Result<Vec<Item>, String> {
    let mut f = fs::File::open(archive).map_err(|e| e.to_string())?;
    let prefix = if inner.is_empty() { String::new() } else { format!("{}/", inner.trim_matches('/')) };
    let mut rows = std::collections::BTreeMap::<String, _>::new();
    central_directory(&mut f, |name, e| {
        let normalized;
        let name = if name.contains('\\') {
            normalized = name.replace('\\', "/");
            normalized.as_str()
        } else { name.as_ref() };
        let (path, direct) = entry_path(name);
        let Some(rest) = path.strip_prefix(&prefix) else { return };
        let mut parts = rest.splitn(2, '/');
        let Some(first) = parts.next().filter(|n| !n.is_empty()) else { return };
        let (dir, size, time, exact) = match rows.get_mut(first) {
            Some(row) => row,
            None => rows.entry(first.to_owned()).or_insert((false, 0, (0, 0x21), false)),
        };
        if let Some(s) = parts.next() {
            *dir = true;
            if s.trim_end_matches('/').is_empty() { *time = e.time; }
        } else if direct || !*exact {
            *exact = direct;
            *size = e.usize;
            *time = e.time;
        }
    }).map_err(|e| e.to_string())?;
    Ok(rows.into_iter().map(|(name, (dir, size, time, _))| Item { name, dir, size, time }).collect())
}

/// `C:\a\b.zip\x\y` -> (`C:\a\b.zip`, "x/y"): a path that goes into a .zip FILE (so it is no real folder path). The
/// archive itself gives ("", ...).
pub fn split_zip(p: &Path) -> Option<(PathBuf, String)> {
    let anc: Vec<&Path> = p.ancestors().collect();
    let a = anc.iter().rev().find(|a| a.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) && a.is_file())?;
    let inner = p.strip_prefix(a).ok()?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
    Some((a.to_path_buf(), inner))
}

/// A DOS time as FILETIME ticks (what the file list sorts and shows); 0 for none.
pub fn dos_to_filetime(t: (u16, u16)) -> u64 {
    from_dos(t).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() * 10_000_000 + 116_444_736_000_000_000)
}

/// Unpacks the archive into `out` (created) and gives files and folders their stored times. Stops at the first bad entry.
/// `total` is told the unpacked size of everything up front; `step` the bytes written in each step (false = stop, "cancelled").
pub fn extract(archive: &Path, out: &Path, total: impl FnOnce(u64), step: impl FnMut(u64) -> bool) -> Result<(), String> {
    extract_where(archive, out, None, total, step)
}

/// Only the entries under the given archive paths (files or folders, '/' separated): each lands in `out` under its own name,
/// with the path above it cut off. Used to take a few things out of an archive that is browsed like a folder.
pub fn extract_some(archive: &Path, names: &[String], out: &Path) -> Result<(), String> {
    extract_some_with(archive, names, out, |_| {}, |_| true)
}

/// `extract_some` with progress: `total` gets the unpacked size once, `step` every chunk (false cancels).
pub fn extract_some_with(archive: &Path, names: &[String], out: &Path, total: impl FnOnce(u64), step: impl FnMut(u64) -> bool) -> Result<(), String> {
    extract_where(archive, out, Some(names), total, step)
}

fn extract_where(archive: &Path, out: &Path, names: Option<&[String]>, total: impl FnOnce(u64), step: impl FnMut(u64) -> bool) -> Result<(), String> {
    let mut made = Made::default();
    let r = unpack(archive, out, names, total, step, &mut made);
    if r.as_ref().is_err_and(|e| e == "cancelled") { made.remove(); }
    r
}

fn unpack(archive: &Path, out: &Path, names: Option<&[String]>, total: impl FnOnce(u64), mut step: impl FnMut(u64) -> bool, made: &mut Made) -> Result<(), String> {
    let mut f = fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut entries = vec![];
    chosen(&mut f, names, |name, e| entries.push((name, e))).map_err(|e| e.to_string())?;
    made.add(out);
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    total(entries.iter().map(|(_, e)| e.usize).sum());
    let mut dirs = vec![];
    for (name, e) in entries {
        let Some(path) = safe_path(out, &name)? else { continue };
        if name.ends_with('/') || name.ends_with('\\') {
            made.add(&path);
            fs::create_dir_all(&path).map_err(|x| format!("{name}: {x}"))?;
            dirs.push((path, from_dos(e.time)));
            continue;
        }
        if e.flags & 1 != 0 {
            return Err(format!("{name}: {}", winrust_common::t!("Зашифрованные файлы не поддерживаются", "encrypted entries are not supported", ar: "الإدخالات المشفرة غير مدعومة", zh: "暂不支持加密文件", tw: "不支援加密檔案", ja: "暗号化ファイルはサポートされていません", pt: "Entradas criptografadas não são aceitas", cs: "Šifrované položky nejsou podporovány", es: "No se admiten entradas cifradas", de: "Verschlüsselte Einträge werden nicht unterstützt", fr: "Entrées chiffrées non prises en charge", tr: "Şifreli girdiler desteklenmiyor", ko: "암호화된 항목은 지원되지 않습니다", uk: "Зашифровані файли не підтримуються", it: "le voci crittografate non sono supportate")));
        }
        let ctx = |x: io::Error| if x.kind() == io::ErrorKind::Interrupted { "cancelled".to_string() } else { format!("{name}: {x}") };
        let lh = read_at(&mut f, e.offset, 30).map_err(ctx)?;
        if u32_at(&lh, 0) != 0x0403_4b50 {
            return Err(format!("{name}: {}", winrust_common::t!("Повреждён локальный заголовок", "broken local header", ar: "ترويسة محلية تالفة", zh: "本地文件头已损坏", tw: "本機檔頭已損毀", ja: "ローカルヘッダーが破損しています", pt: "Cabeçalho local danificado", cs: "Poškozená místní hlavička", es: "Encabezado local dañado", de: "Lokaler Dateikopf beschädigt", fr: "En-tête local endommagé", tr: "Yerel başlık bozuk", ko: "로컬 헤더 손상", uk: "Пошкоджено локальний заголовок", it: "intestazione locale danneggiata")));
        }
        let data = e.offset + 30 + u16_at(&lh, 26) as u64 + u16_at(&lh, 28) as u64;
        f.seek(SeekFrom::Start(data)).map_err(ctx)?;
        let path = unused(path);
        made.add(&path);
        if let Some(d) = path.parent() {
            fs::create_dir_all(d).map_err(ctx)?;
        }
        let mut w = BufWriter::with_capacity(1 << 20, fs::File::create(&path).map_err(ctx)?);
        let src = io::BufReader::with_capacity(1 << 16, (&mut f).take(e.csize));
        let (crc, size) = match e.method {
            0 => {
                let mut src = src;
                let (mut crc, mut n, mut buf) = (0u32, 0u64, vec![0u8; 1 << 16]);
                loop {
                    let k = src.read(&mut buf).map_err(ctx)?;
                    if k == 0 {
                        break;
                    }
                    crc = crc32(crc, &buf[..k]);
                    n += k as u64;
                    w.write_all(&buf[..k]).map_err(ctx)?;
                    if !step(k as u64) {
                        return Err("cancelled".into());
                    }
                }
                (crc, n)
            }
            8 => inflate(src, &mut w, &mut step).map_err(ctx)?,
            m => return Err(format!("{name}: {}", winrust_common::tf!("Метод сжатия {m} не поддерживается", "compression method {m} is not supported", ar: "طريقة الضغط {m} غير مدعومة", zh: "不支持压缩方法 {m}", tw: "不支援壓縮方法 {m}", ja: "圧縮方式 {m} はサポートされていません", pt: "Método de compressão {m} não aceito", cs: "Metoda komprese {m} není podporována", es: "Método de compresión {m} no admitido", de: "Kompressionsmethode {m} wird nicht unterstützt", fr: "Méthode de compression {m} non prise en charge", tr: "{m} sıkıştırma yöntemi desteklenmiyor", ko: "압축 방식 {m}은 지원되지 않습니다", uk: "Метод стиснення {m} не підтримується", it: "il metodo di compressione {m} non è supportato"))),
        };
        let file = w.into_inner().map_err(|x| ctx(x.into_error()))?;
        if let Some(t) = from_dos(e.time) {
            let _ = file.set_modified(t);
        }
        drop(file);
        if crc != e.crc || size != e.usize {
            return Err(format!("{name}: {}", winrust_common::t!("Данные повреждены (не совпадает контрольная сумма или размер)", "the data is damaged (checksum or size differs)", ar: "البيانات تالفة (يختلف المجموع الاختباري أو الحجم)", zh: "数据已损坏（校验和或大小不符）", tw: "資料已損毀（總和檢查碼或大小不符）", ja: "データが破損しています（チェックサムまたはサイズが不一致）", pt: "Dados danificados (soma de verificação ou tamanho incorreto)", cs: "Poškozená data (nesouhlasí kontrolní součet nebo velikost)", es: "Datos dañados (suma de comprobación o tamaño distinto)", de: "Daten beschädigt (Prüfsumme oder Größe weicht ab)", fr: "Données endommagées (somme de contrôle ou taille incorrecte)", tr: "Veri bozuk (sağlama toplamı veya boyut farklı)", ko: "데이터 손상(체크섬 또는 크기 불일치)", uk: "Дані пошкоджено (контрольна сума або розмір не збігається)", it: "i dati sono danneggiati (checksum o dimensione diversi)")));
        }
    }
    for (p, t) in dirs.into_iter().rev().filter_map(|(p, t)| Some((p, t?))) {
        set_mtime(&p, t); // last and deepest first: writing into a folder changes its time
    }
    Ok(())
}
