//! Raw reading of a volume's $MFT and of the names in its records.
use crate::{mft::{MASK, data_runs, fixup, rd}, t, tf};
use std::{mem::size_of, ptr};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{IO::DeviceIoControl, Ioctl::*}};

/// Where the file table of an open volume lies.
pub struct Table { runs: Vec<(u64, u64)>, cluster: u64, record: usize, bytes: u64 }

impl Table {
    /// `h`: the volume, opened for reading.
    pub fn open(h: HANDLE, drive: char) -> Result<Self, String> {
        let mut vd: NTFS_VOLUME_DATA_BUFFER = unsafe { std::mem::zeroed() };
        let mut n = 0u32;
        let ok = unsafe { DeviceIoControl(h, FSCTL_GET_NTFS_VOLUME_DATA, ptr::null(), 0, &mut vd as *mut _ as _, size_of::<NTFS_VOLUME_DATA_BUFFER>() as u32, &mut n, ptr::null_mut()) };
        if ok == 0 { return Err(tf!("{0}: не NTFS (код {1})", "{0}: is not NTFS (error {1})", ja: "{0}: は NTFS ではありません (エラー {1})", pt: "{0}: não é NTFS (erro {1})", zh: "{0}: 不是 NTFS（错误 {1}）", es: "{0}: no es NTFS (error {1})", de: "{0}: ist nicht NTFS (Fehler {1})", tr: "{0}: NTFS değil (hata {1})", tw: "{0}: 不是 NTFS（錯誤 {1}）", uk: "{0}: не NTFS (код {1})", pl: "{0}: nie jest systemem plików NTFS (błąd {1})", drive, unsafe { GetLastError() })); }
        let (rs, cl) = (vd.BytesPerFileRecordSegment as usize, vd.BytesPerCluster as u64);
        if rs == 0 { return Err(t!("размер записи MFT равен нулю", "the MFT record size is zero", tw: "MFT 記錄大小為零", zh: "MFT 记录大小为零", es: "el tamaño del registro MFT es cero", uk: "розмір запису MFT дорівнює нулю", pl: "rozmiar rekordu MFT wynosi zero").to_string()); }
        // Record 0 is $MFT itself: its data runs say where the whole table lives, then we read it in big chunks.
        let mut out = vec![0u8; 12 + rs];
        let inp = NTFS_FILE_RECORD_INPUT_BUFFER { FileReferenceNumber: 0 };
        let ok = unsafe { DeviceIoControl(h, FSCTL_GET_NTFS_FILE_RECORD, &inp as *const _ as _, size_of::<NTFS_FILE_RECORD_INPUT_BUFFER>() as u32, out.as_mut_ptr() as _, out.len() as u32, &mut n, ptr::null_mut()) };
        if ok == 0 { return Err(tf!("не удалось прочитать запись $MFT, код {0}", "cannot read the $MFT record, error {0}", ja: "$MFT レコードを読めません、エラー {0}", pt: "não foi possível ler o registro $MFT, erro {0}", zh: "无法读取 $MFT 记录，错误 {0}", es: "no se puede leer el registro de $MFT, error {0}", de: "Der $MFT-Eintrag kann nicht gelesen werden, Fehler {0}", tr: "$MFT kaydı okunamadı, hata {0}", tw: "無法讀取 $MFT 記錄，錯誤 {0}", uk: "не вдалося прочитати запис $MFT, код {0}", pl: "nie można odczytać rekordu $MFT, błąd {0}", unsafe { GetLastError() })); }
        let rec0 = out[12..12 + rs].to_vec();
        // the ioctl already hands back a record with the fixups undone (raw reads below do not)
        let runs = data_runs(&rec0).ok_or_else(|| t!("в записи $MFT нет потоков $DATA", "no $DATA runs in the $MFT record", ja: "$MFT レコードに $DATA のランがありません", pt: "não há runs $DATA no registro $MFT", zh: "$MFT 记录里没有 $DATA 数据运行", es: "el registro de $MFT no tiene tramos de $DATA", de: "keine $DATA-Läufe im $MFT-Eintrag", tr: "$MFT kaydında $DATA akışı yok", tw: "$MFT 記錄中沒有 $DATA 資料區段", uk: "у записі $MFT немає потоків $DATA", pl: "brak przebiegów $DATA w rekordzie $MFT").to_string())?;
        if vd.MftValidDataLength <= 0 { return Err(t!("размер таблицы MFT равен нулю", "the MFT valid data length is zero", tw: "MFT 有效資料長度為零", uk: "розмір таблиці MFT дорівнює нулю", es: "la longitud de datos válidos de la MFT es cero", pl: "prawidłowa długość danych MFT wynosi zero").to_string()); }
        Ok(Self { runs, cluster: cl, record: rs, bytes: vd.MftValidDataLength as u64 })
    }

    pub fn records(&self) -> usize { self.bytes as usize / self.record }

    /// `f(record number, raw record)` over the table as it is on the disk, fixups not undone. Returns how many bytes of it were
    /// out of reach: a table in very many pieces keeps the places of some of them outside its first record.
    pub fn each(&self, h: HANDLE, mut f: impl FnMut(u32, &mut [u8])) -> Result<u64, String> {
        let (rs, mut left) = (self.record, self.bytes);
        let (mut idx, mut buf) = (0u32, vec![0u8; 4 << 20]);
        for &(lcn, clusters) in &self.runs {
            let mut len = clusters.saturating_mul(self.cluster).min(left);
            left -= len;
            if lcn == 0 { idx += (len / rs as u64) as u32; continue; } // sparse hole
            let mut pos = run_byte_offset(lcn, self.cluster, len).ok_or_else(|| t!("смещение фрагмента MFT выходит за пределы допустимого диапазона", "MFT data run byte offset overflow", ja: "MFT データランのバイトオフセットがオーバーフローしました", pt: "estouro no deslocamento de bytes do trecho de dados da MFT", zh: "MFT 数据运行的字节偏移溢出", cs: "přetečení bajtového posunu úseku dat MFT", es: "desbordamiento del desplazamiento de bytes del tramo de datos de la MFT", de: "Byte-Offset-Überlauf im MFT-Datenlauf", fr: "dépassement du décalage d’octets d’un segment de données MFT", tr: "MFT veri akışı bayt konumu taşması", tw: "MFT 資料區段的位元組位移溢位", ko: "MFT 데이터 런의 바이트 오프셋이 오버플로되었습니다", uk: "зміщення фрагмента MFT виходить за межі допустимого діапазону", pl: "Przepełnienie przesunięcia bajtowego przebiegu danych MFT").to_string())?;
            while len > 0 {
                let want = len.min(buf.len() as u64) as usize;
                let mut got = 0u32;
                let ok = unsafe { SetFilePointerEx(h, pos, ptr::null_mut(), FILE_BEGIN) != 0 && ReadFile(h, buf.as_mut_ptr() as _, want as u32, &mut got, ptr::null_mut()) != 0 };
                if !ok || got as usize != want { return Err(tf!("не удалось прочитать MFT на байте {0}, код {1}", "reading the MFT failed at byte {0}, error {1}", ja: "バイト {0} で MFT を読めません、エラー {1}", pt: "falha ao ler a MFT no byte {0}, erro {1}", zh: "读取 MFT 在字节 {0} 处失败，错误 {1}", es: "falló la lectura de la MFT en el byte {0}, error {1}", de: "Lesen der MFT bei Byte {0} fehlgeschlagen, Fehler {1}", tr: "MFT okuması {0} bayt konumunda başarısız, hata {1}", tw: "讀取 MFT 時在位元組 {0} 處失敗，錯誤 {1}", uk: "не вдалося прочитати MFT на байті {0}, код {1}", pl: "odczyt tablicy MFT nie powiódł się przy bajcie {0}, błąd {1}", pos, unsafe { GetLastError() })); }
                for c in buf[..want].chunks_exact_mut(rs) {
                    f(idx, c);
                    idx += 1;
                }
                pos += want as i64;
                len -= want as u64;
            }
        }
        Ok(left)
    }
}

fn run_byte_offset(lcn: u64, cl: u64, len: u64) -> Option<i64> {
    let pos = i64::try_from(lcn.checked_mul(cl)?).ok()?;
    pos.checked_add(i64::try_from(len).ok()?)?;
    Some(pos)
}

/// (parent reference, namespace, UTF-16 name) of a whole resident $FILE_NAME attribute; namespace 2 = only the 8.3 name.
pub(crate) fn file_name(attr: &[u8]) -> Option<(u64, u64, &[u8])> {
    if rd(attr, 0, 4)? != 0x30 || rd(attr, 8, 1)? != 0 { return None; }
    let (at, len) = (rd(attr, 0x14, 2)? as usize, rd(attr, 0x10, 4)? as usize);
    let v = attr.get(at..at.checked_add(len)?.min(attr.len()))?;
    Some((rd(v, 0, 8)?, rd(v, 0x41, 1)?, v.get(0x42..0x42 + 2 * rd(v, 0x40, 1)? as usize)?))
}

pub(crate) fn text(utf16: &[u8]) -> String {
    let units: Vec<u16> = utf16.as_chunks::<2>().0.iter().map(|&c| u16::from_le_bytes(c)).collect();
    String::from_utf16_lossy(&units)
}

/// (file reference, names with their parents) of a record that can hold a second name of its file (a hard link): one of a file
/// with several, or an extension record. None: any other. No names at all: the record was read while it was being written.
pub fn linked_names(b: &mut [u8], rec: u32) -> Option<(u64, Option<Vec<(u64, String)>>)> {
    if b.get(..4)? != b"FILE" || rd(b, 0x16, 2)? & 1 == 0 { return None; }
    let base = rd(b, 0x20, 8)?;
    if base == 0 && rd(b, 0x12, 2)? < 2 { return None; }
    // the header lies before the first fixup
    let file = if base == 0 { u64::from(rec) | rd(b, 0x10, 2)? << 48 } else { base };
    if fixup(b).is_none() { return Some((file, None)); }
    let used = (rd(b, 0x18, 4)? as usize).min(b.len());
    let (mut o, mut names) = (rd(b, 0x14, 2)? as usize, vec![]);
    while let (Some(ty), Some(len)) = (rd(b, o, 4), rd(b, o + 4, 4)) {
        let end = o + len as usize;
        if ty == 0xFFFF_FFFF || len == 0 || end > used { break; }
        if let Some((parent, ns, name)) = file_name(&b[o..end]) && ns != 2 { names.push((parent & MASK, text(name))); }
        o = end;
    }
    Some((file, Some(names)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1 KB record with these names (parent, namespace, name).
    fn record(seq: u16, links: u16, base: u64, names: &[(u64, u8, &str)]) -> Vec<u8> {
        let mut b = vec![0u8; 1024];
        b[..4].copy_from_slice(b"FILE");
        b[4..6].copy_from_slice(&0x30u16.to_le_bytes());
        b[6..8].copy_from_slice(&3u16.to_le_bytes()); // two sectors
        b[0x10..0x12].copy_from_slice(&seq.to_le_bytes());
        b[0x12..0x14].copy_from_slice(&links.to_le_bytes());
        b[0x14..0x16].copy_from_slice(&0x38u16.to_le_bytes());
        b[0x16] = 1; // in use
        b[0x20..0x28].copy_from_slice(&base.to_le_bytes());
        let mut o = 0x38;
        for (parent, ns, name) in names {
            let units: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let len = (0x18 + 0x42 + units.len()).next_multiple_of(8);
            b[o..o + 4].copy_from_slice(&0x30u32.to_le_bytes());
            b[o + 4..o + 8].copy_from_slice(&(len as u32).to_le_bytes());
            b[o + 0x10..o + 0x14].copy_from_slice(&(0x42 + units.len() as u32).to_le_bytes());
            b[o + 0x14] = 0x18;
            let v = o + 0x18;
            b[v..v + 8].copy_from_slice(&parent.to_le_bytes());
            b[v + 0x40] = (units.len() / 2) as u8;
            b[v + 0x41] = *ns;
            b[v + 0x42..v + 0x42 + units.len()].copy_from_slice(&units);
            o += len;
        }
        b[o..o + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        b[0x18..0x1C].copy_from_slice(&(o as u32 + 8).to_le_bytes());
        b
    }

    #[test]
    fn a_record_gives_every_name_but_the_short_ones() {
        let parent = |p: u64| (7 << 48) | p; // with a sequence number up top
        let mut b = record(3, 3, 0, &[(parent(40), 1, "notepad.exe"), (parent(41), 2, "NOTEPA~1.EXE"), (parent(41), 0, "блокнот.exe")]);
        assert_eq!(linked_names(&mut b, 9), Some(((3 << 48) | 9, Some(vec![(40, "notepad.exe".into()), (41, "блокнот.exe".into())]))));
        // an extension record: the names belong to its base record
        let mut b = record(1, 0, (5 << 48) | 77, &[(40, 1, "x")]);
        assert_eq!(linked_names(&mut b, 9), Some(((5 << 48) | 77, Some(vec![(40, "x".into())]))));
    }

    #[test]
    fn single_unused_torn_and_damaged_records() {
        assert_eq!(linked_names(&mut record(3, 1, 0, &[(40, 1, "one")]), 9), None, "one name: the index has it");
        let mut unused = record(3, 2, 0, &[(40, 1, "one")]);
        unused[0x16] = 0;
        assert_eq!(linked_names(&mut unused, 9), None);
        let mut torn = record(3, 2, 0, &[(40, 1, "one")]);
        torn[1022] = 1; // the second sector is of another write
        assert_eq!(linked_names(&mut torn, 9), Some(((3 << 48) | 9, None)));
        let mut long = record(3, 2, 0, &[(40, 1, "one")]);
        long[0x38 + 0x18 + 0x40] = 200; // longer than its attribute
        assert_eq!(linked_names(&mut long, 9), Some(((3 << 48) | 9, Some(vec![]))));
        assert_eq!(linked_names(&mut [0; 1024], 9), None);
        assert_eq!(linked_names(&mut [], 9), None);
    }

    #[test]
    fn run_byte_offset_checks_multiplication_and_i64_bounds() {
        assert_eq!(run_byte_offset(16, 4096, 8192), Some(65536));
        // lcn * cl overflows u64
        assert_eq!(run_byte_offset(u64::MAX, 4096, 4096), None);
        // lcn * cl fits in u64 but exceeds i64::MAX
        assert_eq!(run_byte_offset((i64::MAX as u64 / 4096) + 1, 4096, 0), None);
        // pos fits in i64, but pos + len overflows i64
        assert_eq!(run_byte_offset(i64::MAX as u64, 1, 1), None);
        assert_eq!(run_byte_offset(i64::MAX as u64 - 4096, 1, 4096), Some(i64::MAX - 4096));
    }
}
