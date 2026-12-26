//! Long capture borrows the snip window, leaving its interior entirely open
//! for the target app. No global input hook, cursor movement, or background worker.
use super::*;
use crate::WM_MOUSELEAVE;
use super::stitch::{Change, Stitch };

mod controls;
use controls::{layout, Panel };
pub(super) use controls::dispatch;

const TICK: usize = 0x5343;
const AUTO_MS: u32 = 320;
const MANUAL_MS: u32 = 140;

pub(crate) fn label() -> &'static str {
    t!("Прокр.", "Scroll", ar: "تمرير", zh: "长截屏", tw: "長截圖", ja: "スクロール", pt: "Rolagem", cs: "Posuv", es: "Desplazar", de: "Scrollen", fr: "Défiler", tr: "Kaydır", ko: "스크롤", it: "Scorri")
}

// One reusable top-down surface. GDI never has to allocate a full-screen
// buffer again after selection, even for a long manual session.
struct View {
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u32,
    rect: Rect,
}

impl View {
    unsafe fn new(rect: Rect) -> Option<Self> {
        let dc = CreateCompatibleDC(null_mut());
        let (bmp, bits) = crate::mac::dib(dc, rect.w(), rect.h());
        let view = Self { dc, bmp, bits, rect };
        if bits.is_null() || SelectObject(dc, bmp).is_null() { return None; }
        Some(view)
    }

    unsafe fn sample(&self, image: &mut Stitch) -> Option<Change> {
        let r = self.rect;
        let screen = GetDC(null_mut());
        let ok = BitBlt(self.dc, 0, 0, r.w(), r.h(), screen, r.left, r.top, SRCCOPY | CAPTUREBLT);
        ReleaseDC(null_mut(), screen);
        if ok == 0 || GdiFlush() == 0 { return None; }
        Some(image.push(std::slice::from_raw_parts(self.bits, (r.w() * r.h()) as usize)))
    }
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe { DeleteDC(self.dc); DeleteObject(self.bmp); }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase { Auto, Manual, Paused, Export }

struct Session {
    view: View,
    screen: Rect,
    root: HWND,
    panel: Panel,
    phase: Phase,
    image: Stitch,
    still: u8,
    status: &'static str,
    hover: Option<usize>,
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

pub(super) fn active() -> bool {
    SESSION.with(|cell|cell.try_borrow().map_or(true, |s|s.is_some()))
}


pub(super) fn clear() {
    SESSION.take();
}

pub(super) fn monitor(s: &St, sel: Rect) -> Rect {
    unsafe {
        let pt = POINT { x:(sel.left + sel.right) / 2 + s.vx, y:(sel.top + sel.bottom) / 2 + s.vy };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
        if GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return Rect { left: 0, top: 0, right: s.w, bottom: s.h };
        }
        let r = info.rcMonitor;
        Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }.offset(-s.vx, -s.vy)
    }
}

fn center(area: Rect) -> POINT {
    POINT { x:(area.left + area.right) / 2, y:(area.top + area.bottom) / 2 }
}

unsafe fn shape(hw: HWND, area: Rect, bar: Rect, scale: f32) -> bool {
    // For a maximized/full-screen selection no margin exists outside the
    // capture. Keep the controls visible but exclude them from the copied DC.
    if bar.intersects(area) && SetWindowDisplayAffinity(hw, 0x11) == 0 { return false; }
    let px = |d: f32| (d * scale).round() as i32;
    let b = px(2.);
    let region = CreateRectRgn(area.left - b, area.top - b, area.right + b, area.bottom + b);
    let inside = CreateRectRgn(area.left, area.top, area.right, area.bottom);
    let panel = CreateRoundRectRgn(bar.left, bar.top, bar.right + 1, bar.bottom + 1, px(20.), px(20.));
    let ok = CombineRgn(region, region, inside, RGN_DIFF) != 0
        && CombineRgn(region, region, panel, RGN_OR) != 0 && SetWindowRgn(hw, region, 1) != 0;
    DeleteObject(inside);
    DeleteObject(panel);
    if !ok { DeleteObject(region); }
    ok
}

unsafe fn hint(hw: HWND, message: &'static str) {
    ST.with_borrow_mut(|slot|if let Some(s) = slot { s.scroll_hint = Some(message); });
    InvalidateRect(hw, null(), 0);
}

pub(super) unsafe fn start(hw: HWND) {
    let Some((area, bounds, scale, vx, vy, marked)) = ST.with_borrow(|slot| {
        let s = slot.as_ref()?;
        let area = s.sel?;
        Some((area, monitor(s, area), s.scale, s.vx, s.vy, !s.strokes.is_empty()))
    }) else { return };
    // Fixed redaction coordinates cannot be safely mapped to a live document
    // after it scrolls. Do not silently drop existing annotations.
    if marked {
        hint(hw, t!("Сначала отмените пометки", "Undo annotations before scrolling", ar: "تراجع عن التعليقات التوضيحية قبل التمرير", zh: "长截屏前请先撤销标注", tw: "長截圖前請先復原標註", ja: "先に注釈を取り消してください", pt: "Desfaça as anotações antes de rolar", cs: "Nejprve vraťte poznámky", es: "Deshaz las anotaciones antes de desplazar", de: "Zuerst Markierungen rückgängig machen", fr: "Annulez les annotations avant de défiler", tr: "Önce açıklamaları geri alın", ko: "먼저 주석을 실행 취소하세요", it: "Annulla le annotazioni prima di scorrere"));
        return;
    }
    if area.w() < 32 || area.h() < 64 || !Stitch::fits(area.w() as usize, area.h() as usize) {
        hint(hw, t!("Измените размер области прокрутки", "Resize the scrolling capture area", ar: "تغيير حجم منطقة لقطة التمرير", zh: "请调整长截屏选区大小", tw: "請調整長截圖選取範圍", ja: "スクロール領域の大きさを変更してください", pt: "Redimensione a área da captura", cs: "Změňte velikost oblasti snímku", es: "Ajusta el área de captura", de: "Aufnahmebereich anpassen", fr: "Ajustez la zone de capture", tr: "Yakalama alanını boyutlandırın", ko: "스크롤 캡처 영역 크기를 조정하세요", it: "Ridimensiona l'area della cattura con scorrimento"));
        return;
    }
    let rect = area.offset(vx, vy);
    let Some(view) = View::new(rect) else {
        hint(hw, t!("Не удалось создать длинный снимок", "Could not create scrolling capture", ar: "تعذّر إنشاء لقطة تمرير", zh: "无法创建长截屏画布", tw: "無法建立長截圖畫布", ja: "スクロール画像を作成できません", pt: "Não foi possível criar a captura", cs: "Nelze vytvořit dlouhý snímek", es: "No se pudo crear la captura larga", de: "Scrollaufnahme konnte nicht erstellt werden", fr: "Création de la capture impossible", tr: "Uzun görüntü oluşturulamadı", ko: "스크롤 캡처를 만들 수 없습니다", it: "Impossibile creare la cattura con scorrimento"));
        return;
    };
    let panel = layout(area, bounds, scale);
    if !shape(hw, area, panel.bar, scale) {
        hint(hw, t!("Оставьте место для панели за пределами области", "Leave space for the controls outside the selection", ar: "اترك مساحة لعناصر التحكم خارج التحديد", zh: "请在选区外留出控制条空间", tw: "請在選取範圍外預留控制列空間", ja: "選択範囲の外に操作バーのスペースを空けてください", pt: "Deixe espaço para os controles fora da seleção", cs: "Mimo výběr ponechte místo pro lištu", es: "Deja espacio para la barra fuera de la selección", de: "Außerhalb der Auswahl Platz für die Leiste lassen", fr: "Laissez de la place pour la barre hors de la sélection", tr: "Seçimin dışında denetimlere yer bırakın", ko: "선택 영역 밖에 도구 모음 공간을 남겨 두세요", it: "Lascia spazio per i controlli fuori dalla selezione"));
        return;
    }
    KillTimer(hw, ANIM_TIMER);
    let root = GetAncestor(WindowFromPoint(center(rect)), GA_ROOT);
    SESSION.set(Some(Session {
        view, screen: bounds.offset(vx, vy), root, panel, phase: Phase::Auto,
        image: Stitch::new(rect.w() as usize), still: 0, status:"", hover: None,
    }));
    InvalidateRect(hw, null(), 0);
    UpdateWindow(hw);
    // Wait for the compositor to show the open region before sampling.
    DwmFlush();
    tick(hw, false);
}

impl Session {
    unsafe fn set_phase(&mut self, hw: HWND, phase: Phase, status: &'static str) {
        self.phase = phase;
        self.still = 0;
        self.status = status;
        match phase {
            Phase::Paused | Phase::Export => { KillTimer(hw, TICK); }
            _ => { SetTimer(hw, TICK, if phase == Phase::Auto { AUTO_MS } else { MANUAL_MS }, None); }
        }
        InvalidateRect(hw, &to_win_rect(self.panel.bar), 0);
    }

    // Deliver wheel input only to the child window under the selected point
    // and only as long as it still belongs to the original top-level window.
    unsafe fn target(&self, pt: POINT) -> Option<HWND> {
        let target = WindowFromPoint(pt);
        (!target.is_null() && GetAncestor(target, GA_ROOT) == self.root).then_some(target)
    }

    unsafe fn advance(&mut self, hw: HWND, finish: bool) {
        if self.phase == Phase::Export { return; }
        if self.phase == Phase::Paused {
            if finish { self.set_phase(hw, Phase::Export,""); }
            return;
        }
        let pt = center(self.view.rect);
        let Some(target) = self.target(pt).filter(|t|*t != hw) else {
            self.set_phase(hw, Phase::Export, t!("Окно сменилось", "New window", ar: "نافذة جديدة", zh: "目标已切换", tw: "目標已切換", ja: "別のウィンドウ", pt: "Outra janela", cs: "Jiné okno", es: "Otra ventana", de: "Fensterwechsel", fr: "Autre fenêtre", tr: "Pencere değişti", ko: "대상 변경", it: "Altra finestra"));
            return;
        };
        let first = self.image.frames == 0;
        let mut status = "";
        match self.view.sample(&mut self.image) {
            Some(Change::Added) => {
                self.still = 0;
                self.status = "";
                InvalidateRect(hw, &to_win_rect(self.panel.bar), 0);
            }
            Some(Change::Still) if !finish && self.phase == Phase::Auto => {
                self.still += 1;
                if self.still >= 2 {
                    self.set_phase(hw, Phase::Paused, t!("Остановка", "Stopped", ar: "متوقف", zh: "滚动已停", tw: "捲動已停", ja: "停止", pt: "Parado", cs: "Zastaveno", es: "Detenido", de: "Gestoppt", fr: "Arrêt", tr: "Durdu", ko: "중지됨", it: "Arrestato"));
                    return;
                }
            }
            Some(Change::Still) => {
                if !self.status.is_empty() {
                    self.status = "";
                    InvalidateRect(hw, &to_win_rect(self.panel.bar), 0);
                }
            }
            Some(Change::NoOverlap) => {
                status = t!("Нет стыка", "No overlap", ar: "لا يوجد تداخل", zh: "重叠不足", tw: "重疊不足", ja: "重なり不足", pt: "Sem encaixe", cs: "Bez překryvu", es: "Sin solape", de: "Keine Deckung", fr: "Sans raccord", tr: "Örtüşme yok", ko: "겹침 부족", it: "Nessuna sovrapposizione");
                if !finish {
                    if self.phase != Phase::Manual || self.status != status {
                        self.set_phase(hw, Phase::Manual, status);
                    }
                    return;
                }
            }
            Some(Change::Limit) => {
                self.set_phase(hw, Phase::Export, t!("Лимит", "Limit reached", ar: "تم بلوغ الحد", zh: "已达上限", tw: "已達上限", ja: "上限到達", pt: "Limite", cs: "Dosažen limit", es: "Límite", de: "Limit erreicht", fr: "Limite atteinte", tr: "Sınır doldu", ko: "한도 도달", it: "Limite raggiunto"));
                return;
            }
            None => {
                self.set_phase(hw, Phase::Export, t!("Сбой захвата", "Capture failed", ar: "فشل الالتقاط", zh: "抓取失败", tw: "擷取失敗", ja: "取得失敗", pt: "Falha", cs: "Chyba snímku", es: "Error", de: "Fehler", fr: "Échec", tr: "Hata", ko: "캡처 실패", it: "Cattura non riuscita"));
                return;
            }
        }
        if finish {
            self.set_phase(hw, Phase::Export, status);
        } else if self.phase == Phase::Auto {
            let coords = ((pt.y as u16 as u32) << 16 | pt.x as u16 as u32) as isize;
            if PostMessageW(target, WM_MOUSEWHEEL, ((-120i32) as u16 as usize) << 16, coords) == 0 {
                self.set_phase(hw, Phase::Manual, t!("Вручную", "Scroll manually", ar: "تمرير يدويًا", zh: "请手动滚动", tw: "請手動捲動", ja: "手動で操作", pt: "Role à mão", cs: "Posuňte ručně", es: "Modo manual", de: "Manuell", fr: "Manuel", tr: "Elle kaydırın", ko: "직접 스크롤", it: "Scorri manualmente"));
            } else if first {
                SetTimer(hw, TICK, AUTO_MS, None);
            }
        }
    }

    unsafe fn bitmap(&self) -> Option<HBITMAP> {
        if self.image.frames == 0 { return None; }
        let (bmp, bits) = crate::mac::dib(self.view.dc, self.view.rect.w(), self.image.height() as i32);
        if bits.is_null() { return None; }
        std::ptr::copy_nonoverlapping(self.image.pixels.as_ptr(), bits, self.image.pixels.len());
        Some(bmp)
    }
}

unsafe fn tick(hw: HWND, finish: bool) {
    SESSION.with_borrow_mut(|slot| {
        if let Some(s) = slot { s.advance(hw, finish); }
    });
}
