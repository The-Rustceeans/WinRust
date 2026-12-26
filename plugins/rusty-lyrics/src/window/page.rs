//! What is in the settings window from top to bottom, and how it is drawn.
use super::Win;
use crate::bar::Area;
use crate::draw::{Canvas, Font, Mask};
use crate::options::{self, Opt};
use crate::settings::Settings;
use winrust_common::style;

// logical pixels
pub const WIDE: i32 = 460;
const PAD: i32 = 24;
const ROW: i32 = 40;
const HEAD: i32 = 42; // a title, with the air above it
const NOTE: i32 = 22;
const BOX: (i32, i32) = (210, 30); // the control of a choice
const SWITCH: (i32, i32) = (40, 20);
const BUTTONS: i32 = 60;
const ROUND: i32 = 6;

pub enum What {
    Head(&'static str),
    Note(&'static str),
    Set(Opt),
    File,
    Restore,
}

/// A part of the window, and its place there (logical).
pub struct Item {
    pub what: What,
    pub at: Area,
}

/// Everything from the top to the bottom, and how high that is.
pub fn layout(set: &Settings) -> (Vec<Item>, i32) {
    let (mut items, mut y) = (vec![], PAD / 2);
    let mut add = |what, h| {
        items.push(Item { what, at: Area { x: PAD, y, w: WIDE - 2 * PAD, h } });
        y += h;
    };
    for (title, opts) in options::all(set) {
        if !title.is_empty() { add(What::Head(title), HEAD); }
        for o in opts {
            let show = o.key == "show";
            add(What::Set(o), ROW);
            if show {
                add(What::Note(t!("Исполнитель и название песни отправляются на lrclib.net", "Artist and title of each song go to lrclib.net", ja: "曲のアーティストと曲名は lrclib.net に送信されます", pt: "O artista e o título de cada música vão para lrclib.net", zh: "每首歌的歌手和歌名会发送到 lrclib.net", cs: "Interpret a název každé skladby se posílají na lrclib.net", es: "El artista y el título de cada canción se envían a lrclib.net", de: "Interpret und Titel jedes Lieds gehen an lrclib.net", fr: "L’artiste et le titre de chaque chanson sont envoyés à lrclib.net", tr: "Her şarkının sanatçısı ve adı lrclib.net’e gönderilir", tw: "每首歌的歌手和歌名會傳送到 lrclib.net", ko: "각 노래의 아티스트와 제목이 lrclib.net으로 전송됩니다", uk: "Виконавець і назва кожної пісні надсилаються на lrclib.net", it: "Artista e titolo di ogni brano vengono inviati a lrclib.net")), NOTE);
            }
        }
    }
    let half = (WIDE - 2 * PAD - 12) / 2;
    let b = Area { x: PAD, y: y + 16, w: half, h: 32 };
    items.push(Item { what: What::File, at: b });
    items.push(Item { what: What::Restore, at: Area { x: PAD + half + 12, ..b } });
    (items, y + 16 + BUTTONS)
}

impl Item {
    pub fn is_control(&self) -> bool {
        !matches!(self.what, What::Head(_) | What::Note(_))
    }

    /// The part of it that is drawn as a control.
    pub fn control(&self) -> Area {
        let (w, h) = match &self.what {
            What::Set(o) if o.picks.is_empty() => SWITCH,
            What::Set(_) => BOX,
            _ => return self.at,
        };
        Area { x: self.at.x + self.at.w - w, y: self.at.y + (self.at.h - h) / 2, w, h }
    }
}

impl Win {
    pub fn picture(&self, w: i32, h: i32) -> Option<Canvas> {
        let mut c = Canvas::new(w, h)?;
        let (p, round) = (style::pal(), if style::style().square() { 0 } else { self.px(ROUND) });
        let text = |s: &str, size: i32, weight: i32, a: Area| Mask::line(s, &Font { face: style::ui_face(), px: self.px(size), weight }, a.w.max(1), a.h);
        c.round(Area { x: 0, y: 0, w, h }, 0.0, p.bg, 1.0);
        for (i, item) in self.items.iter().enumerate() {
            let (all, a) = (self.area(item.at), self.area(item.control()));
            let hot = self.hot == Some(i);
            let fill = if hot { p.hover } else { style::card() };
            match &item.what {
                What::Head(name) => {
                    let line = Area { y: all.y + self.px(12), h: all.h - self.px(12), ..all };
                    c.put(&text(name, 14, 600, line), all.x as f32, line.y as f32, p.text, |_, _| 1.0);
                }
                What::Note(note) => c.put(&text(note, 12, 400, Area { h: self.px(16), ..all }), all.x as f32, (all.y - self.px(6)) as f32, p.dim, |_, _| 1.0),
                What::Set(o) => {
                    let name = Area { w: a.x - all.x - self.px(12), ..all };
                    c.put(&text(o.name, 13, 400, name), all.x as f32, all.y as f32, p.text, |_, _| 1.0);
                    if o.picks.is_empty() {
                        let (r, gap) = (a.h / 2, self.px(4));
                        c.frame(a, r, if o.on { p.accent } else { p.dim }, if o.on { p.accent } else { fill }, 1.0);
                        let knob = a.h - 2 * gap;
                        let x = if o.on { a.x + a.w - gap - knob } else { a.x + gap };
                        c.round(Area { x, y: a.y + gap, w: knob, h: knob }, knob as f32 / 2.0, if o.on { style::on_accent() } else { p.dim }, 1.0);
                    } else {
                        c.frame(a, round, p.line, fill, 1.0);
                        let now = o.picks.iter().find(|p| p.on).map_or("", |p| &p.name);
                        c.put(&text(now, 13, 400, Area { w: a.w - self.px(40), ..a }), (a.x + self.px(11)) as f32, a.y as f32, p.text, |_, _| 1.0);
                        let arrow = Mask::line("\u{E70D}", &Font { face: style::icon_face(), px: self.px(9), weight: 400 }, a.h, a.h);
                        c.put(&arrow, (a.x + a.w - self.px(11) - arrow.w) as f32, a.y as f32, p.dim, |_, _| 1.0);
                    }
                }
                What::File | What::Restore => {
                    c.frame(a, round, p.line, fill, 1.0);
                    let name = if matches!(item.what, What::File) {
                        t!("Открыть файл", "Open the file", ja: "ファイルを開く", pt: "Abrir o arquivo", zh: "打开文件", cs: "Otevřít soubor", es: "Abrir el archivo", de: "Datei öffnen", fr: "Ouvrir le fichier", tr: "Dosyayı aç", tw: "開啟檔案", ko: "파일 열기", uk: "Відкрити файл", it: "Apri il file")
                    } else {
                        t!("Сбросить", "Restore defaults", ja: "既定に戻す", pt: "Restaurar padrões", zh: "恢复默认", cs: "Obnovit výchozí", es: "Restablecer valores", de: "Standard wiederherstellen", fr: "Rétablir par défaut", tr: "Varsayılana dön", tw: "還原預設值", ko: "기본값 복원", uk: "Скинути", it: "Ripristina predefiniti")
                    };
                    let m = text(name, 13, 400, a);
                    c.put(&m, (a.x + (a.w - m.w) / 2) as f32, a.y as f32, p.text, |_, _| 1.0);
                }
            }
            if self.focus == Some(i) {
                // a ring around the control: its line on the four sides
                let (o, t) = (self.px(3), self.px(2).max(1));
                let r = Area { x: a.x - o, y: a.y - o, w: a.w + 2 * o, h: a.h + 2 * o };
                for side in [Area { h: t, ..r }, Area { y: r.y + r.h - t, h: t, ..r }, Area { w: t, ..r }, Area { x: r.x + r.w - t, w: t, ..r }] { c.round(side, 0.0, p.text, 1.0); }
            }
        }
        Some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;
    use crate::settings::tests::FIRST;

    #[test]
    #[ignore = "writes pictures to look at into %SHOTS%, in the style of %WINRUST_STYLE%"]
    fn how_it_looks() {
        let dir = std::path::PathBuf::from(std::env::var_os("SHOTS").unwrap());
        let set = Settings { show: true, ..FIRST };
        let (items, high) = layout(&set);
        let win = Win { hwnd: null_mut(), dpi: 144, set, items, hot: Some(3), down: None, focus: Some(5) };
        win.picture(WIDE * 3 / 2, high * 3 / 2).unwrap().save(&dir.join("window.bmp"));
        crate::menu::tests::picture(&set, 144).save(&dir.join("menu.bmp"));
    }

    #[test]
    fn the_parts_follow_each_other_and_fit_in() {
        let (items, high) = layout(&FIRST);
        let mut y = 0;
        for i in &items[..items.len() - 2] {
            assert!(i.at.y >= y && i.at.h > 0);
            y = i.at.y + i.at.h;
        }
        let [file, restore] = &items[items.len() - 2..] else { panic!() };
        assert!(file.at.y >= y && file.at.x + file.at.w < restore.at.x && restore.at.x + restore.at.w == WIDE - PAD && restore.at.y + restore.at.h < high);
        assert_eq!(items.iter().filter(|i| matches!(i.what, What::Set(_))).count(), 11); // every setting of the file
        for i in items.iter().filter(|i| i.is_control()) {
            let (c, a) = (i.control(), i.at);
            assert!(c.x >= a.x && c.y >= a.y && c.x + c.w <= a.x + a.w && c.y + c.h <= a.y + a.h);
        }
    }
}
