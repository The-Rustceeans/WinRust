//! Downloading with WinINet: limits, redirects, and whether the answer arrived whole.

use super::{address::follow, image::{image_kind, is_whole}};
use crate::*;
use std::{ffi::c_void, time::{Duration, Instant}};
use windows_sys::Win32::Networking::WinInet::*;

/// The largest picture downloaded; it is held in memory until it is known to be one.
const MAX_BYTES: usize = 64 << 20;
const MAX_REDIRECTS: usize = 5;
/// How long a click may keep the row busy, however slowly the server sends. Looked at before every request and every read, so
/// the last one can go past it.
pub(super) const MAX_TIME: Duration = Duration::from_secs(5 * 60);

pub(super) fn not_opened() -> String {
    t!("Не удалось открыть ссылку", "Could not open the link", ar: "تعذّر فتح الرابط", ja: "リンクを開けませんでした", pt: "Não foi possível abrir o link", zh: "无法打开该链接", es: "No se pudo abrir el enlace", de: "Der Link konnte nicht geöffnet werden", fr: "Impossible d’ouvrir le lien", tr: "Bağlantı açılamadı", tw: "無法開啟連結", ko: "링크를 열 수 없습니다", uk: "Не вдалося відкрити посилання", it: "Impossibile aprire il link").into()
}

fn stopped() -> String {
    t!("Загрузка прервалась", "The download stopped", ar: "توقّف التنزيل", ja: "ダウンロードが中断しました", pt: "O download foi interrompido", zh: "下载已中断", es: "La descarga se interrumpió", de: "Der Download wurde abgebrochen", fr: "Le téléchargement s’est interrompu", tr: "İndirme yarıda kesildi", tw: "下載已中斷", ko: "다운로드가 중단되었습니다", uk: "Завантаження перервалося", it: "Il download si è interrotto").into()
}

fn too_large() -> String {
    t!("Файл больше 64 МБ", "The file is larger than 64 MB", ar: "الملف أكبر من 64 MB", ja: "ファイルが 64 MB を超えています", pt: "O arquivo tem mais de 64 MB", zh: "文件大于 64 MB", es: "El archivo ocupa más de 64 MB", de: "Die Datei ist größer als 64 MB", fr: "Le fichier dépasse 64 Mo", tr: "Dosya 64 MB'tan büyük", tw: "檔案大於 64 MB", ko: "파일이 64MB보다 큽니다", uk: "Файл більший за 64 МБ", it: "Il file è più grande di 64 MB").into()
}

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { InternetCloseHandle(self.0) };
        }
    }
}

impl Handle {
    /// A number of the answer: its status code or a length.
    fn number(&self, what: u32) -> Option<u32> {
        let (mut v, mut n) = (0u32, 4u32);
        (unsafe { HttpQueryInfoW(self.0, what | HTTP_QUERY_FLAG_NUMBER, &mut v as *mut u32 as _, &mut n, null_mut()) } != 0).then_some(v)
    }

    fn location(&self) -> Option<String> {
        let mut buf = [0u16; 2100];
        let mut n = size_of_val(&buf) as u32;
        let ok = unsafe { HttpQueryInfoW(self.0, HTTP_QUERY_LOCATION, buf.as_mut_ptr() as _, &mut n, null_mut()) } != 0;
        ok.then(|| String::from_utf16_lossy(&buf[..n as usize / 2]))
    }
}

/// Downloads `url`: where it was in the end, and at most MAX_BYTES. Redirects are followed here, not by WinINet, so that each
/// one is checked (`follow`). Nothing is written to the disk cache. `until`: when to give up.
pub(super) fn fetch(url: &str, until: Instant) -> Result<(String, Vec<u8>), String> {
    let net = Handle(unsafe { InternetOpenW(wide("WinRust-settings").as_ptr(), INTERNET_OPEN_TYPE_PRECONFIG, null(), null(), 0) });
    let ms = 30_000u32; // without an answer or data
    for opt in [INTERNET_OPTION_CONNECT_TIMEOUT, INTERNET_OPTION_RECEIVE_TIMEOUT] {
        unsafe { InternetSetOptionW(net.0, opt, &ms as *const u32 as _, 4) };
    }
    const FLAGS: u32 = INTERNET_FLAG_NO_AUTO_REDIRECT | INTERNET_FLAG_NO_AUTH | INTERNET_FLAG_NO_COOKIES | INTERNET_FLAG_NO_UI | INTERNET_FLAG_RELOAD | INTERNET_FLAG_NO_CACHE_WRITE;
    let mut url = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        if Instant::now() >= until {
            return Err(stopped());
        }
        let h = Handle(unsafe { InternetOpenUrlW(net.0, wide(&url).as_ptr(), null(), 0, FLAGS, 0) });
        // no connection and no readable status are the same here: there is nothing to trust
        match h.number(HTTP_QUERY_STATUS_CODE).ok_or_else(not_opened)? {
            200 => return Ok((url, read(&h, until)?)),
            301 | 302 | 303 | 307 | 308 => url = h.location().and_then(|to| follow(&url, &to)).ok_or_else(not_opened)?,
            code => return Err(tf!("Сервер ответил {}", "The server answered {}", ar: "ردّ الخادم: {}", ja: "サーバーの応答: {}", pt: "O servidor respondeu {}", zh: "服务器返回 {}", es: "El servidor respondió {}", de: "Der Server antwortete {}", fr: "Le serveur a répondu {}", tr: "Sunucunun yanıtı: {}", tw: "伺服器回應 {}", ko: "서버 응답: {}", uk: "Сервер відповів {}", it: "Il server ha risposto {}", code)),
        }
    }
    Err(not_opened())
}

fn read(h: &Handle, until: Instant) -> Result<Vec<u8>, String> {
    let size = h.number(HTTP_QUERY_CONTENT_LENGTH).map(|n| n as usize);
    if size.is_some_and(|n| n > MAX_BYTES) {
        return Err(too_large());
    }
    let (mut out, mut buf) = (Vec::with_capacity(size.unwrap_or(0)), vec![0u8; 64 << 10]);
    loop {
        // only what is there: InternetReadFile waits until it has filled the whole size it was given, however long that takes
        let (mut ready, mut got) = (0u32, 0u32);
        if Instant::now() >= until || unsafe { InternetQueryDataAvailable(h.0, &mut ready, 0, 0) == 0 || InternetReadFile(h.0, buf.as_mut_ptr() as _, ready.min(buf.len() as u32), &mut got) == 0 } {
            return Err(stopped());
        }
        if got == 0 {
            break;
        }
        if out.len() + got as usize > MAX_BYTES {
            return Err(too_large());
        }
        out.extend_from_slice(&buf[..got as usize]);
    }
    // a connection that closes early ends the data without an error: compare the length, or without one (a chunked answer)
    // see whether the picture has its end
    let whole = match size {
        Some(n) => n == out.len(),
        None => image_kind(&out).is_none_or(|kind| is_whole(kind, &out)),
    };
    if whole { Ok(out) } else { Err(stopped()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A web server on this PC with these answers, by path.
    fn serve(answers: &'static [(&str, &str)]) -> String {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut c in server.incoming().flatten() {
                let (mut ask, mut b) = (vec![], [0u8; 1024]);
                while !ask.ends_with(b"\r\n\r\n") {
                    match c.read(&mut b) {
                        Ok(n) if n > 0 => ask.extend_from_slice(&b[..n]),
                        _ => break,
                    }
                }
                let ask = String::from_utf8_lossy(&ask);
                let path = ask.split(' ').nth(1).unwrap_or("");
                let answer = answers.iter().find(|a| a.0 == path).map_or("404 Not Found\r\n\r\nBMno", |a| a.1);
                let _ = write!(c, "HTTP/1.1 {}", answer.replacen("\r\n", "\r\nConnection: close\r\n", 1));
            }
        });
        base
    }

    #[test]
    fn only_a_complete_200_is_a_download() {
        let base = serve(&[
            ("/ok", "200 OK\r\nContent-Length: 4\r\n\r\nBMok"),
            ("/unsized", "200 OK\r\n\r\npage"),
            ("/moved", "302 Found\r\nLocation: /ok\r\nContent-Length: 0\r\n\r\n"),
            ("/nowhere", "302 Found\r\nContent-Length: 0\r\n\r\n"),
            ("/file", "302 Found\r\nLocation: file:///C:/Windows/win.ini\r\nContent-Length: 0\r\n\r\n"),
            ("/loop", "302 Found\r\nLocation: /loop\r\nContent-Length: 0\r\n\r\n"),
            ("/empty", "204 No Content\r\n\r\n"),
            ("/part", "206 Partial Content\r\nContent-Length: 4\r\n\r\nBMpa"),
            ("/cut", "200 OK\r\nContent-Length: 400\r\n\r\nBMcut"),
            ("/chunks", "200 OK\r\nTransfer-Encoding: chunked\r\n\r\n8\r\nGIF89a\x01\0\r\n6\r\n\x01\0\0\0\0;\r\n0\r\n\r\n"),
            ("/cut-between-chunks", "200 OK\r\nTransfer-Encoding: chunked\r\n\r\n8\r\nGIF89a\x01\0\r\n"),
            ("/cut-in-a-chunk", "200 OK\r\nTransfer-Encoding: chunked\r\n\r\n8\r\nGIF89a\x01\0\r\n6\r\n\x01\0\0\0"),
            ("/huge", "200 OK\r\nContent-Length: 67108865\r\n\r\nBM"),
        ]);
        let get = |path: &str| fetch(&format!("{base}{path}"), Instant::now() + MAX_TIME);
        for (path, body) in [("/ok", &b"BMok"[..]), ("/unsized", b"page"), ("/chunks", b"GIF89a\x01\0\x01\0\0\0\0;")] {
            assert_eq!(get(path), Ok((format!("{base}{path}"), body.to_vec())));
        }
        assert_eq!(get("/moved"), Ok((format!("{base}/ok"), b"BMok".to_vec())));
        for path in ["/nowhere", "/file", "/loop"] {
            assert_eq!(get(path), Err(not_opened()), "{path}");
        }
        for (path, code) in [("/empty", "204"), ("/part", "206"), ("/missing", "404")] {
            assert!(get(path).unwrap_err().contains(code), "{path}");
        }
        for path in ["/cut", "/cut-between-chunks", "/cut-in-a-chunk"] {
            assert_eq!(get(path), Err(stopped()), "{path}");
        }
        assert_eq!(get("/huge"), Err(too_large()));
    }

    /// A server that does not say how much it sends: `count` times `piece` bytes, with `pause` after each.
    fn unsized_answer(count: usize, piece: usize, pause: Duration) -> String {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", server.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut c, _) = server.accept().unwrap();
            let _ = c.set_nodelay(true); // every piece at once
            let _ = c.read(&mut [0u8; 1024]);
            let _ = c.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
            let data = vec![b'x'; piece];
            for _ in 0..count {
                if c.write_all(&data).is_err() {
                    return; // the download gave up
                }
                std::thread::sleep(pause);
            }
        });
        base
    }

    #[test]
    fn a_download_without_a_length_stops_at_the_limit() {
        let get = |count| fetch(&unsized_answer(count, 1 << 20, Duration::ZERO), Instant::now() + MAX_TIME).map(|(_, data)| data.len());
        assert_eq!((get(64), get(65)), (Ok(MAX_BYTES), Err(too_large())));
    }

    #[test]
    fn a_slow_server_does_not_keep_the_row_busy() {
        // many full buffers, and single bytes that would take minutes to fill one; each goes on for twenty seconds
        for (count, piece, pause) in [(2000, 8 << 10, 10), (200, 1, 100)] {
            let (base, start) = (unsized_answer(count, piece, Duration::from_millis(pause)), Instant::now());
            assert_eq!(fetch(&base, start + Duration::from_millis(500)).map(|(_, data)| data.len()), Err(stopped()));
            assert!(start.elapsed() < Duration::from_secs(10), "{piece} bytes at a time: {:?}", start.elapsed());
            assert_eq!(fetch(&base, start), Err(stopped())); // no request after it either
        }
    }
}
