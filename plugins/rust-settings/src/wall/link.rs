//! Wallpapers from the web: two free collections opened in the browser, and the picture behind a link copied there.

use super::{address::{og_image, picture_url}, apply, download::{MAX_TIME, fetch, not_opened}, image::image_kind};
use crate::*;
use std::{sync::atomic::{AtomicBool, Ordering::SeqCst}, time::Instant};

/// Free wallpaper collections: name, host, address.
const SITES: [(&str, &str, &str); 2] = [("Unsplash", "unsplash.com", "https://unsplash.com/wallpapers"), ("Pexels", "pexels.com", "https://www.pexels.com/search/wallpaper/")];

/// How much of a web page is searched for its preview picture.
const PAGE_BYTES: usize = 512 << 10;

pub(crate) fn rows() -> Vec<Row> {
    let mut rows = vec![Row::Cycle(t!("Картинка по скопированной ссылке", "Picture from a copied link", ar: "صورة من رابط منسوخ", ja: "コピーしたリンクの画像", pt: "Imagem de um link copiado", zh: "来自已复制链接的图片", es: "Imagen desde un enlace copiado", de: "Bild aus einem kopierten Link", fr: "Image depuis un lien copié", tr: "Kopyalanan bağlantıdaki resim", tw: "來自已複製連結的圖片", ko: "복사한 링크의 사진", uk: "Зображення за скопійованим посиланням", it: "Immagine da un link copiato").into(), link_text, Op::WallpaperLink)];
    rows.extend(SITES.map(|(name, host, url)| Row::Item(tf!("Обои на {}", "Wallpapers on {}", ar: "خلفيات على {}", ja: "{} の壁紙", pt: "Papéis de parede no {}", zh: "{} 上的壁纸", es: "Fondos de pantalla en {}", de: "Hintergrundbilder auf {}", fr: "Fonds d’écran sur {}", tr: "{} üzerindeki duvar kâğıtları", tw: "{} 上的桌布", ko: "{}의 배경 화면", uk: "Шпалери на {}", it: "Sfondi su {}", name), host.into(), Cmd::WallpaperSite(url))));
    rows
}

fn how() -> String {
    t!("В браузере нажмите на картинку правой кнопкой, выберите «Копировать адрес изображения», затем нажмите «Картинка по скопированной ссылке»", "In the browser, right-click a picture and choose \"Copy image address\", then click \"Picture from a copied link\"", ar: "في المتصفح، انقر بزر الفأرة الأيمن على صورة واختر «نسخ عنوان الصورة»، ثم انقر «صورة من رابط منسوخ»", ja: "ブラウザーで画像を右クリックして「画像アドレスをコピー」を選び、「コピーしたリンクの画像」をクリックしてください", pt: "No navegador, clique com o botão direito em uma imagem, escolha \"Copiar endereço da imagem\" e clique em \"Imagem de um link copiado\"", zh: "在浏览器中右键单击图片，选择“复制图片地址”，然后点击“来自已复制链接的图片”", es: "En el navegador, haz clic derecho en una imagen, elige «Copiar dirección de imagen» y haz clic en «Imagen desde un enlace copiado»", de: "Klicken Sie im Browser mit der rechten Maustaste auf ein Bild, wählen Sie „Bildadresse kopieren“ und klicken Sie dann auf „Bild aus einem kopierten Link“", fr: "Dans le navigateur, faites un clic droit sur une image, choisissez « Copier l’adresse de l’image », puis cliquez sur « Image depuis un lien copié »", tr: "Tarayıcıda bir resme sağ tıklayıp \"Resim adresini kopyala\" seçeneğini seç, sonra \"Kopyalanan bağlantıdaki resim\" öğesine tıkla", tw: "在瀏覽器中以滑鼠右鍵按一下圖片，選擇「複製圖片位址」，然後按一下「來自已複製連結的圖片」", ko: "브라우저에서 사진을 마우스 오른쪽 단추로 클릭해 \"이미지 주소 복사\"를 선택한 다음 \"복사한 링크의 사진\"을 클릭하세요", uk: "У браузері клацніть зображення правою кнопкою, виберіть «Копіювати адресу зображення», а потім натисніть «Зображення за скопійованим посиланням»", it: "Nel browser, fai clic destro su un'immagine e scegli \"Copia indirizzo immagine\", poi fai clic su \"Immagine da un link copiato\"").into()
}

/// Opens one of `SITES`. Through explorer.exe with the desktop user's token: the bar runs elevated and starts this window, and
/// the browser must not inherit that.
pub(crate) fn open_site(url: &'static str) {
    use winrust_common::launch::{executable_args, system_program};
    note(if executable_args(system_program("explorer.exe").as_ref(), &[url]) { how() } else { not_opened() });
}

static BUSY: AtomicBool = AtomicBool::new(false);

/// One download at a time; dropping it, on every way out of the thread, lets the next one start.
struct Busy;

impl Busy {
    fn take() -> Option<Busy> {
        (!BUSY.swap(true, SeqCst)).then_some(Busy)
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, SeqCst);
    }
}

/// The value of the "Picture from a copied link" row. The window keeps the rows' values between paints and reads them again
/// after any message that may have changed one (draw/values.rs): the click that starts a download and the note that ends it do.
fn link_text() -> String {
    if BUSY.load(SeqCst) {
        t!("загрузка…", "downloading…", ar: "جارٍ التنزيل…", ja: "ダウンロード中…", pt: "baixando…", zh: "正在下载…", es: "descargando…", de: "wird heruntergeladen …", fr: "téléchargement…", tr: "indiriliyor…", tw: "正在下載…", ko: "다운로드 중…", uk: "завантаження…", it: "download…").into()
    } else {
        t!("сначала скопируйте адрес картинки", "copy a picture's address first", ar: "انسخ عنوان صورة أولًا", ja: "先に画像のアドレスをコピー", pt: "copie antes o endereço de uma imagem", zh: "请先复制图片地址", es: "copia antes la dirección de una imagen", de: "zuerst die Adresse eines Bildes kopieren", fr: "copiez d’abord l’adresse d’une image", tr: "önce bir resmin adresini kopyala", tw: "請先複製圖片位址", ko: "먼저 사진 주소를 복사하세요", uk: "спочатку скопіюйте адресу зображення", it: "copia prima l'indirizzo di un'immagine").into()
    }
}

/// A click on the "Picture from a copied link" row. The download runs on a thread; the bottom bar gets its result.
pub(crate) fn start(hwnd: HWND) {
    let Some(url) = clipboard_text(hwnd).and_then(|s| picture_url(&s)) else { return note(how()) };
    let Some(busy) = Busy::take() else { return }; // the row says so
    std::thread::spawn(move || {
        let done = download_and_set(&url);
        drop(busy);
        note(done.unwrap_or_else(|e| e));
    });
}

fn clipboard_text(owner: HWND) -> Option<String> {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        if OpenClipboard(owner) == 0 {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        let p = if h.is_null() { null() } else { GlobalLock(h) as *const u16 };
        let text = (!p.is_null()).then(|| {
            // never read past the block, even without a closing NUL
            let all = std::slice::from_raw_parts(p, GlobalSize(h) / 2);
            let text = String::from_utf16_lossy(&all[..all.iter().position(|&c| c == 0).unwrap_or(all.len())]);
            GlobalUnlock(h);
            text
        });
        CloseClipboard();
        text
    }
}

/// Downloads the picture `link` points to and makes it the wallpaper. A web page will do when it names a picture for link
/// previews. What is kept is decided by the content, not by the name or the type the server gives.
fn download_and_set(link: &str) -> Result<String, String> {
    let until = Instant::now() + MAX_TIME;
    let (url, mut data) = fetch(link, until)?;
    if image_kind(&data).is_none() && is_html(&data) {
        let page = String::from_utf8_lossy(&data[..data.len().min(PAGE_BYTES)]).into_owned();
        drop(data); // before the next download: one at a time in memory
        data = fetch(&og_image(&page, &url).ok_or_else(how)?, until)?.1;
    }
    let kind = image_kind(&data).ok_or_else(|| t!("Рабочий стол показывает только JPG, PNG, BMP и GIF", "The desktop can show only JPG, PNG, BMP and GIF pictures", ar: "لا يستطيع سطح المكتب عرض سوى صور JPG وPNG وBMP وGIF", ja: "デスクトップに表示できるのは JPG、PNG、BMP、GIF の画像だけです", pt: "A área de trabalho só mostra imagens JPG, PNG, BMP e GIF", zh: "桌面只能显示 JPG、PNG、BMP 和 GIF 图片", es: "El escritorio solo muestra imágenes JPG, PNG, BMP y GIF", de: "Der Desktop kann nur JPG-, PNG-, BMP- und GIF-Bilder anzeigen", fr: "Le bureau n’affiche que les images JPG, PNG, BMP et GIF", tr: "Masaüstü yalnızca JPG, PNG, BMP ve GIF resimlerini gösterebilir", tw: "桌面只能顯示 JPG、PNG、BMP 和 GIF 圖片", ko: "바탕 화면에는 JPG, PNG, BMP, GIF 사진만 표시할 수 있습니다", uk: "Робочий стіл показує лише JPG, PNG, BMP і GIF", it: "Il desktop può mostrare solo immagini JPG, PNG, BMP e GIF"))?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let file = apply(&format!("wallpaper-{stamp}"), kind, &data)?;
    Ok(tf!("Обои изменены: {}", "Wallpaper changed: {}", ar: "تغيّرت الخلفية: {}", ja: "壁紙を変更しました: {}", pt: "Plano de fundo alterado: {}", zh: "壁纸已更改：{}", es: "Fondo de pantalla cambiado: {}", de: "Hintergrundbild geändert: {}", fr: "Fond d’écran modifié : {}", tr: "Duvar kâğıdı değiştirildi: {}", tw: "桌布已變更：{}", ko: "배경 화면을 변경했습니다: {}", uk: "Шпалери змінено: {}", it: "Sfondo modificato: {}", file.display()))
}

fn is_html(b: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&b[..b.len().min(2048)]).to_ascii_lowercase();
    ["<html", "<!doctype html", "<head"].iter().any(|t| head.contains(t))
}

#[cfg(test)]
mod tests {
    use super::{super::image::is_whole, *};

    #[test]
    fn a_web_page_is_told_from_a_file() {
        assert!(is_html(b"<!DOCTYPE html><html>") && !is_html(b"\0\0\0\x18ftypavif"));
    }

    #[test]
    fn a_panic_does_not_block_the_next_download() {
        let first = Busy::take().unwrap();
        assert!(Busy::take().is_none());
        drop(first);
        let _ = std::panic::catch_unwind(|| {
            let _busy = Busy::take().unwrap();
            panic!("on purpose");
        });
        assert!(Busy::take().is_some());
    }

    #[test]
    #[ignore] // downloads from the internet: cargo test -p rust-settings live_downloads -- --ignored --nocapture
    fn live_downloads() {
        for link in ["https://images.unsplash.com/photo-1506744038136-46273834b3fb?ixlib=rb-4.0.3&w=1200&q=80", "https://images.pexels.com/photos/417074/pexels-photo-417074.jpeg?auto=compress&cs=tinysrgb&w=1260"] {
            let (url, data) = fetch(&picture_url(link).unwrap(), Instant::now() + MAX_TIME).unwrap();
            println!("{url}: {} bytes", data.len());
            assert!(image_kind(&data) == Some("jpg") && is_whole("jpg", &data));
        }
        let (url, page) = fetch("http://en.wikipedia.org/wiki/Mount_Everest", Instant::now() + MAX_TIME).unwrap(); // redirects to https
        assert!(url.starts_with("https://"));
        let (url, data) = fetch(&og_image(&String::from_utf8_lossy(&page), &url).unwrap(), Instant::now() + MAX_TIME).unwrap();
        println!("{url}: {} bytes", data.len());
        assert!(image_kind(&data).is_some_and(|kind| is_whole(kind, &data)));
    }
}
