use super::*;
use eframe::egui::{
    self as e, pos2, vec2, Align2, Color32 as C, FontId, Rect, RichText as R, Ui,
    ViewportCommand as Cmd,
};
use std::{
    sync::mpsc::{channel, Receiver},
    time::{Duration, Instant},
};
const BG: C = C::from_rgb(19, 20, 25);
const PANEL: C = C::from_rgb(29, 30, 37);
const EDGE: C = C::from_rgb(49, 50, 59);
const ACC: C = C::from_rgb(255, 131, 75);
const TEXT: C = C::from_rgb(243, 242, 241);
const SUB: C = C::from_rgb(162, 164, 179);
const NAMES: [&str; 3] = ["TeamSpeak Female", "TeamSpeak Male", "Classic Clicks"];
const CATS: [&str; 8] = [
    "All", "Classic", "Gaming", "Memes", "Anime", "Minimal", "Music", "Other",
];
type Reply = (String, Result<Value>, Value);
pub struct App {
    s: Value,
    lang: usize,
    page: usize,
    modal: String,
    rx: Option<Receiver<Reply>>,
    status: String,
    log: String,
    skip: bool,
    sound: Option<(rodio::OutputStream, rodio::Sink)>,
    items: Vec<Value>,
    cursor: String,
    query: String,
    sort: bool,
    cat: usize,
    email: String,
    password: String,
    confirm: String,
    flow: Value,
    poll: Instant,
    selected: Value,
    desc: String,
    title: String,
    server: String,
}
fn button(u: &mut Ui, label: &str, primary: bool) -> bool {
    u.add(
        e::Button::new(
            R::new(label)
                .size(14.)
                .color(if primary { BG } else { TEXT }),
        )
        .min_size(vec2(0., 35.))
        .fill(if primary { ACC } else { EDGE })
        .stroke(e::Stroke::NONE)
        .corner_radius(9),
    )
    .on_hover_cursor(e::CursorIcon::PointingHand)
    .clicked()
}
fn text(u: &Ui, at: e::Pos2, label: &str, size: f32, col: C) {
    u.painter().text(
        at,
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(size),
        col,
    );
}
fn field(u: &mut Ui, s: &mut String, h: &str, secret: bool) {
    u.add(
        e::TextEdit::singleline(s)
            .password(secret)
            .hint_text(h)
            .desired_width(f32::INFINITY)
            .margin(vec2(10., 9.)),
    );
}
fn group() -> e::Frame {
    e::Frame::NONE
        .fill(PANEL)
        .inner_margin(16)
        .corner_radius(14)
}
fn wave(u: &Ui, r: Rect, i: usize) {
    let color = [ACC, C::from_rgb(182, 156, 244), C::from_rgb(98, 196, 179)][i];
    let p = u.painter();
    p.rect_filled(r, 10, color.gamma_multiply(0.13));
    for n in 0..15 {
        let x = n as f32;
        let h =
            2. + (x * 0.2244).sin().abs() * (4. + 12. * (x * 1.73 + i as f32 * 3.7).sin().abs());
        p.rect_filled(
            Rect::from_center_size(r.center() + vec2((x - 7.) * 3.6, 0.), vec2(2.2, h * 2.)),
            2,
            color,
        );
    }
}
impl App {
    pub fn new(ctx: &e::Context, s: Value) -> Self {
        let mut fonts = e::FontDefinitions::default();
        if let Ok(b) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts
                .font_data
                .insert("Segoe".into(), e::FontData::from_owned(b).into());
            fonts
                .families
                .get_mut(&e::FontFamily::Proportional)
                .unwrap()
                .insert(0, "Segoe".into());
        }
        ctx.set_fonts(fonts);
        ctx.style_mut(|v| {
            v.visuals = e::Visuals::dark();
            v.visuals.panel_fill = BG;
            v.visuals.window_fill = PANEL;
            v.visuals.override_text_color = Some(TEXT);
            v.visuals.selection.bg_fill = ACC;
            v.visuals.selection.stroke = e::Stroke::new(1.5_f32, BG);
            v.spacing.item_spacing = vec2(9., 10.);
            v.spacing.button_padding = vec2(15., 7.);
            v.spacing.interact_size.y = 30.;
            v.text_styles
                .insert(e::TextStyle::Body, FontId::proportional(15.));
        });
        let lang = match txt(&s, "language") {
            "EN" => 1,
            "UK" => 2,
            _ => 0,
        };
        let server = txt(&s, "server").into();
        Self {
            s,
            lang,
            page: 0,
            modal: if system::needs() {
                "recover".into()
            } else {
                String::new()
            },
            rx: None,
            status: String::new(),
            log: String::new(),
            skip: false,
            sound: None,
            items: vec![],
            cursor: String::new(),
            query: String::new(),
            sort: false,
            cat: 0,
            email: String::new(),
            password: String::new(),
            confirm: String::new(),
            flow: Value::Null,
            poll: Instant::now(),
            selected: Value::Null,
            desc: String::new(),
            title: String::new(),
            server,
        }
    }
    fn l(&self, a: &'static str, b: &'static str, c: &'static str) -> &'static str {
        [a, b, c][self.lang]
    }
    fn persist(&mut self) {
        if let Err(err) = save(&self.s) {
            self.status = err.to_string()
        }
    }
    fn run(&mut self, u: &Ui, op: &str, q: Value) {
        if self.rx.is_some() {
            return;
        }
        self.status.clear();
        let mut s = self.s.clone();
        let op = op.to_string();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = u.ctx().clone();
        std::thread::spawn(move || {
            let r = job(&op, q, &mut s);
            let _ = tx.send((op, r, s));
            ctx.request_repaint();
        });
    }
    fn finish(&mut self, u: &Ui) -> Result<()> {
        if self.sound.as_ref().is_some_and(|(_, p)| p.empty()) {
            self.sound = None
        }
        if self.modal == "device" && self.rx.is_none() {
            if Instant::now() >= self.poll {
                self.run(u, "poll", json!({"flow":self.flow["flow"]}));
                self.poll = Instant::now() + Duration::from_secs(60)
            }
            u.ctx().request_repaint_after(Duration::from_secs(1));
        }
        let Some(rx) = &self.rx else { return Ok(()) };
        let (op, result, s) = match rx.try_recv() {
            Ok(reply) => reply,
            Err(std::sync::mpsc::TryRecvError::Empty) => return Ok(()),
            Err(_) => {
                self.rx = None;
                bail!("Worker stopped")
            }
        };
        self.rx = None;
        let v = result?;
        self.s = s;
        match op.as_str() {
            "play" | "sample" | "listen" => {
                let audio = std::io::BufReader::new(fs::File::open(v.as_str().context("Audio")?)?);
                self.sound = None;
                let (stream, h) = rodio::OutputStream::try_default()?;
                let sink = rodio::Sink::try_new(&h)?;
                sink.append(rodio::Decoder::new(audio)?);
                self.sound = Some((stream, sink));
                u.ctx().request_repaint_after(Duration::from_secs(4));
            }
            "list" | "mine" => {
                self.items
                    .extend(v["packs"].as_array().context("Catalog")?.clone());
                self.cursor = txt(&v, "nextCursor").into()
            }
            "download" | "import" | "recover" => self.page = 1,
            "Apply" | "Status" | "Restore" => {
                self.log = txt(&v, "log").into();
                self.status = match op.as_str() {
                    "Apply" => self.l("Звуки применены", "Sounds applied", "Звуки застосовано"),
                    "Restore" => self.l(
                        "Оригинал восстановлен",
                        "Original restored",
                        "Оригінал відновлено",
                    ),
                    _ => "OK",
                }
                .into();
                if v["offer"] == true {
                    self.modal = "checks".into();
                    self.skip = false
                }
            }
            "github" => {
                self.modal = "device".into();
                self.flow = v;
                self.delay();
            }
            "poll" if v["pending"] == true => {
                self.flow["interval"] = v["interval"].clone();
                self.delay()
            }
            "poll" | "legacy" | "login" => {
                self.modal.clear();
                self.password.clear();
                self.confirm.clear();
                self.flow = Value::Null
            }
            "signup" | "reset" | "resend" => {
                self.modal = "login".into();
                self.status = self
                    .l("Проверь почту", "Check your email", "Перевір пошту")
                    .into()
            }
            "publish" | "delete" => {
                self.modal.clear();
                self.refresh(u, false)
            }
            "checks" => {
                self.status = if v == "startup" {
                    self.l(
                        "Только при входе в Windows",
                        "Sign-in only",
                        "Лише під час входу в Windows",
                    )
                } else {
                    "OK"
                }
                .into()
            }
            _ => {}
        }
        Ok(())
    }
    fn delay(&mut self) {
        self.poll = Instant::now()
            + Duration::from_secs(self.flow["interval"].as_u64().unwrap_or(5).clamp(5, 60))
    }
    fn refresh(&mut self, u: &Ui, more: bool) {
        if !more {
            self.items.clear();
            self.cursor.clear()
        }
        self.run(u,if self.page==3{"mine"}else{"list"},json!({"q":self.query,"category":CATS[self.cat],"sort":if self.sort{"popular"}else{"new"},"cursor":self.cursor}));
    }
    fn nav(&mut self, u: &mut Ui) {
        let (r, sense) = u.allocate_exact_size(vec2(u.available_width(), 58.), e::Sense::drag());
        if sense.drag_started() {
            u.ctx().send_viewport_cmd(Cmd::StartDrag)
        }
        let start = r.left_center() + vec2(25., 0.);
        for (i, h) in [8., 17., 25., 14., 8.].iter().enumerate() {
            u.painter().rect_filled(
                Rect::from_center_size(start + vec2(i as f32 * 4.5, 0.), vec2(3., *h)),
                2,
                ACC,
            );
        }
        text(u, start + vec2(30., -1.), "SoundSpace", 19., TEXT);
        let mut x = r.left() + 210.;
        for (i, label) in [
            self.l("Паки", "Packs", "Паки"),
            self.l("Мои звуки", "My sounds", "Мої звуки"),
            self.l("Мастерская", "Workshop", "Майстерня"),
        ]
        .iter()
        .enumerate()
        {
            let w = [64., 110., 115.][i];
            let a = Rect::from_center_size(pos2(x + w / 2., r.center().y), vec2(w, 36.));
            let res = u
                .interact(a, u.id().with(i), e::Sense::click())
                .on_hover_cursor(e::CursorIcon::PointingHand);
            if res.clicked() {
                self.page = i;
                self.status.clear();
                if i == 2 {
                    self.refresh(u, false)
                }
            }
            let active = self.page == i || i == 2 && self.page == 3;
            u.painter().text(
                a.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(15.),
                if active || res.hovered() { TEXT } else { SUB },
            );
            if active {
                u.painter().rect_filled(
                    Rect::from_center_size(a.center() + vec2(0., 21.), vec2(22., 3.)),
                    2,
                    ACC,
                );
            }
            x += w;
        }
        for (i, label) in [
            "×",
            "−",
            "⚙",
            if txt(&self.s, "username").is_empty() {
                self.l("Войти", "Sign in", "Увійти")
            } else {
                "●"
            },
        ]
        .iter()
        .enumerate()
        {
            let a = Rect::from_center_size(
                r.right_center() - vec2([23., 64., 120., 182.][i], 0.),
                vec2(if i == 3 { 72. } else { 38. }, 34.),
            );
            let res = u
                .interact(a, u.id().with(i + 10), e::Sense::click())
                .on_hover_cursor(e::CursorIcon::PointingHand);
            if res.hovered() {
                u.painter().rect_filled(a, 8, EDGE);
            }
            u.painter().text(
                a.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(if i == 3 { 14. } else { 21. }),
                if i == 3 || i == 2 && self.page == 4 {
                    ACC
                } else {
                    TEXT
                },
            );
            if res.clicked() {
                match i {
                    0 => u.ctx().send_viewport_cmd(Cmd::Close),
                    1 => u.ctx().send_viewport_cmd(Cmd::Minimized(true)),
                    2 => {
                        self.page = 4;
                        self.status.clear()
                    }
                    _ => {
                        self.modal = if txt(&self.s, "username").is_empty() {
                            "login"
                        } else {
                            "account"
                        }
                        .into();
                        self.status.clear()
                    }
                }
            }
        }
    }
    fn presets(&mut self, u: &mut Ui) {
        for (i, name) in NAMES.iter().enumerate() {
            let (r, _) = u.allocate_exact_size(vec2(u.available_width(), 86.), e::Sense::hover());
            let play = Rect::from_center_size(r.right_center() - vec2(44., 0.), vec2(42., 42.));
            let row = u
                .interact(
                    Rect::from_min_max(r.min, pos2(play.left() - 6., r.bottom())),
                    u.id().with(i),
                    e::Sense::click(),
                )
                .on_hover_cursor(e::CursorIcon::PointingHand);
            let listen = u
                .interact(play, u.id().with(i + 4), e::Sense::click())
                .on_hover_cursor(e::CursorIcon::PointingHand);
            let selected = txt(&self.s, "name") == *name
                && packs::KEYS.iter().all(|k| self.s["enabled"][k] == true);
            let p = u.painter();
            p.rect_filled(
                r,
                15,
                if selected {
                    C::from_rgb(44, 34, 32)
                } else if row.hovered() {
                    EDGE
                } else {
                    PANEL
                },
            );
            if selected {
                p.rect_stroke(
                    r,
                    15,
                    e::Stroke::new(1_f32, C::from_rgb(147, 79, 49)),
                    e::StrokeKind::Inside,
                );
            }
            let left = r.left_center();
            wave(
                u,
                Rect::from_center_size(left + vec2(60., 0.), vec2(82., 54.)),
                i,
            );
            text(u, left + vec2(123., -11.), name, 19., TEXT);
            let sub = match i {
                0 => self.l("Женский голос", "Female voice", "Жіночий голос"),
                1 => self.l("Мужской голос", "Male voice", "Чоловічий голос"),
                _ => self.l("Короткие сигналы", "Short tones", "Короткі сигнали"),
            };
            text(u, left + vec2(123., 13.), sub, 14., SUB);
            if selected {
                u.painter().text(
                    r.right_center() - vec2(91., 0.),
                    Align2::RIGHT_CENTER,
                    self.l("Выбран", "Selected", "Вибрано"),
                    FontId::proportional(14.),
                    ACC,
                );
            }
            let c = play.center();
            p.circle_filled(
                c,
                19.,
                if listen.hovered() {
                    ACC
                } else {
                    C::from_rgb(55, 55, 64)
                },
            );
            p.add(e::Shape::convex_polygon(
                vec![c + vec2(-4., -6.), c + vec2(6., 0.), c + vec2(-4., 6.)],
                if listen.hovered() { BG } else { TEXT },
                e::Stroke::NONE,
            ));
            if listen.clicked() {
                self.run(u, "sample", json!(i))
            }
            if row.clicked() {
                self.run(u, "preset", json!(i))
            }
        }
    }
    fn editor(&mut self, u: &mut Ui) {
        let names = [
            [
                "Микрофон выключен",
                "Микрофон включён",
                "Наушники выключены",
                "Наушники включены",
                "Вход в канал",
                "Выход участника",
                "Отключение",
            ],
            [
                "Mic muted",
                "Mic unmuted",
                "Deafened",
                "Undeafened",
                "Join",
                "Leave",
                "Disconnect",
            ],
            [
                "Мікрофон вимкнено",
                "Мікрофон увімкнено",
                "Навушники вимкнено",
                "Навушники увімкнено",
                "Вхід до каналу",
                "Вихід учасника",
                "Відключення",
            ],
        ];
        for (i, k) in packs::KEYS.iter().enumerate() {
            u.horizontal(|u| {
                let mut active = self.s["enabled"][k] == true;
                let toggle = u
                    .allocate_ui_with_layout(
                        vec2(210., 34.),
                        e::Layout::left_to_right(e::Align::Center),
                        |u| {
                            u.set_width(210.);
                            u.checkbox(&mut active, names[self.lang][i])
                        },
                    )
                    .inner;
                if toggle.changed() {
                    if active && !self.s["files"][k].is_string() {
                        self.run(u, "choose", json!(k))
                    } else {
                        self.s["enabled"][k] = json!(active);
                        self.persist()
                    }
                }
                let name = Path::new(txt(&self.s["files"], k))
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                u.allocate_ui_with_layout(
                    vec2(u.available_width() - 164., 34.),
                    e::Layout::left_to_right(e::Align::Center),
                    |u| {
                        u.set_width(u.available_width());
                        u.add(
                            e::Label::new(
                                R::new(if active { &name } else { "Discord" }).color(SUB),
                            )
                            .truncate(),
                        );
                    },
                );
                if button(u, self.l("Заменить", "Replace", "Замінити"), false) {
                    self.run(u, "choose", json!(k))
                }
                if !name.is_empty() && button(u, "▶", false) {
                    self.run(u, "play", json!(k))
                }
            });
        }
        u.separator();
        u.horizontal(|u| {
            let mut name = txt(&self.s, "name").to_owned();
            if u.add(
                e::TextEdit::singleline(&mut name)
                    .desired_width(200.)
                    .char_limit(80),
            )
            .changed()
            {
                self.s["name"] = json!(name);
                self.persist()
            }
            if button(u, self.l("Импорт", "Import", "Імпорт"), false) {
                self.run(u, "import", Value::Null)
            }
            if button(u, self.l("Экспорт", "Export", "Експорт"), false) {
                self.run(u, "export", Value::Null)
            }
            if button(u, self.l("Поделиться", "Share", "Поділитися"), false) {
                self.title = txt(&self.s, "name").into();
                self.cat = self.cat.max(1);
                self.modal = if txt(&self.s, "username").is_empty() {
                    "login"
                } else {
                    "publish"
                }
                .into()
            }
        });
    }
    fn catalog(&mut self, u: &mut Ui) {
        u.horizontal(|u| {
            if self.page == 2 {
                let hint = self.l("Название или автор", "Title or author", "Назва або автор");
                let enter = u
                    .add(
                        e::TextEdit::singleline(&mut self.query)
                            .desired_width(180.)
                            .hint_text(hint),
                    )
                    .lost_focus()
                    && u.input(|i| i.key_pressed(e::Key::Enter));
                if button(u, self.l("Найти", "Search", "Знайти"), false) || enter {
                    self.refresh(u, false)
                }
                let old = self.cat;
                self.categories(u, 0);
                if old != self.cat {
                    self.refresh(u, false)
                }
                if button(
                    u,
                    if self.sort {
                        self.l("Популярные", "Popular", "Популярні")
                    } else {
                        self.l("Новые", "New", "Нові")
                    },
                    false,
                ) {
                    self.sort = !self.sort;
                    self.refresh(u, false)
                }
                if button(u, self.l("Мои паки", "My uploads", "Мої паки"), false) {
                    if txt(&self.s, "username").is_empty() {
                        self.modal = "login".into()
                    } else {
                        self.page = 3;
                        self.refresh(u, false)
                    }
                }
            } else if button(u, self.l("К каталогу", "Browse", "До каталогу"), false)
            {
                self.page = 2;
                self.refresh(u, false)
            }
        });
        if self.items.is_empty() && self.rx.is_none() && self.status.is_empty() {
            u.colored_label(
                SUB,
                self.l(
                    "Здесь пока нет паков",
                    "No packs yet",
                    "Тут поки немає паків",
                ),
            );
        }
        for x in self.items.clone() {
            group().show(u, |u| {
                u.horizontal(|u| {
                    u.vertical(|u| {
                        u.set_width(u.available_width() - 340.);
                        u.add(e::Label::new(R::new(txt(&x, "name")).size(17.)).truncate());
                        u.colored_label(
                            SUB,
                            format!(
                                "@{}   ·   {}   ·   {} ↓",
                                txt(&x, "author"),
                                txt(&x, "category"),
                                x["downloads"]
                            ),
                        );
                    });
                    if button(u, "▶", false) {
                        self.run(u, "listen", x.clone())
                    }
                    if button(u, self.l("Выбрать", "Select", "Вибрати"), false) {
                        self.run(u, "download", x.clone())
                    }
                    if self.page == 3 && button(u, self.l("Удалить", "Delete", "Видалити"), false)
                    {
                        self.selected = x;
                        self.modal = "delete".into()
                    }
                });
            });
        }
        if !self.cursor.is_empty() && button(u, self.l("Ещё", "More", "Ще"), false) {
            self.refresh(u, true)
        }
    }
    fn categories(&mut self, u: &mut Ui, start: usize) {
        let labels = [
            [
                "Все",
                "Классика",
                "Игры",
                "Мемы",
                "Аниме",
                "Минимализм",
                "Музыка",
                "Другое",
            ],
            CATS,
            [
                "Усі",
                "Класика",
                "Ігри",
                "Меми",
                "Аніме",
                "Мінімалізм",
                "Музика",
                "Інше",
            ],
        ][self.lang];
        e::ComboBox::from_id_salt("category")
            .selected_text(labels[self.cat])
            .show_ui(u, |u| {
                for (i, l) in labels.iter().enumerate().skip(start) {
                    u.selectable_value(&mut self.cat, i, *l);
                }
            });
    }
    fn settings(&mut self, u: &mut Ui) {
        u.horizontal(|u| {
            for (i, l) in ["Русский", "English", "Українська"].iter().enumerate() {
                if button(u, l, self.lang == i) {
                    self.lang = i;
                    self.s["language"] = json!(["RU", "EN", "UK"][i]);
                    self.persist()
                }
            }
        });
        u.add_space(8.);
        let on = system::enabled();
        group().show(u, |u| {
            u.set_width(u.available_width());
            u.horizontal(|u| {
                u.label(
                    R::new(self.l("Проверки Phoenix", "Phoenix checks", "Перевірки Phoenix"))
                        .size(18.),
                );
                if button(
                    u,
                    if on {
                        self.l("Отключить", "Disable", "Вимкнути")
                    } else {
                        self.l("Включить", "Enable", "Увімкнути")
                    },
                    false,
                ) {
                    if on {
                        self.run(u, "checks", json!(false))
                    } else {
                        self.modal = "enable".into()
                    }
                }
            });
            u.colored_label(
                SUB,
                if on && self.s["task"] == "task" {
                    self.l(
                        "Вход в Windows и запуск Discord при включённом аудите",
                        "Sign-in and Discord launch if auditing is enabled",
                        "Вхід у Windows і запуск Discord за наявності аудиту",
                    )
                } else if on {
                    self.l("Вход в Windows", "Windows sign-in", "Вхід у Windows")
                } else {
                    self.l(
                        "Предложить вернуть набор после обновления",
                        "Offer to restore sounds after updates",
                        "Запропонувати відновлення після оновлень",
                    )
                },
            );
        });
        if button(
            u,
            self.l(
                "Вернуть звуки Discord",
                "Restore Discord sounds",
                "Повернути звуки Discord",
            ),
            false,
        ) {
            self.modal = "restore".into()
        }
        u.collapsing(
            self.l("Диагностика", "Diagnostics", "Діагностика"),
            |u| {
                if button(u, self.l("Проверить", "Check", "Перевірити"), false) {
                    self.run(u, "Status", Value::Null)
                }
                u.label(&self.log);
            },
        );
        u.collapsing(
            self.l("Сервер мастерской", "Workshop server", "Сервер майстерні"),
            |u| {
                field(u, &mut self.server, "https://", false);
                if button(
                    u,
                    self.l(
                        "Сохранить и выйти из аккаунта",
                        "Save and sign out",
                        "Зберегти й вийти",
                    ),
                    false,
                ) && self.server.starts_with("https://")
                {
                    self.s["server"] = json!(self.server);
                    self.logout()
                }
            },
        );
    }
    fn logout(&mut self) {
        self.s["token"] = json!("");
        self.s["username"] = json!("");
        self.items.clear();
        self.persist();
        self.modal.clear();
        if self.page == 3 {
            self.page = 0
        }
    }
    fn dialog(&mut self, ctx: &e::Context) {
        let mode = self.modal.clone();
        if mode.is_empty() {
            return;
        }
        let back = self.l("Назад", "Back", "Назад");
        let go = self.l("Включить", "Enable", "Увімкнути");
        let apply = self.l("Применить", "Apply", "Застосувати");
        let login = self.l("Войти", "Sign in", "Увійти");
        let signup = self.l("Регистрация", "Sign up", "Реєстрація");
        let dialog=e::Modal::new("prompt".into()).area(e::Modal::default_area("prompt".into()).fade_in(false)).frame(group().inner_margin(25)).show(ctx,|u|{
 u.set_width(410.);if self.rx.is_some(){u.disable()}
 let title=match mode.as_str(){
 "apply"=>self.l("Применить звуки?","Apply sounds?","Застосувати звуки?"),
 "restore"=>self.l("Вернуть оригинал?","Restore original?","Повернути оригінал?"),
 "recover"=>self.l("Обновление Phoenix","Phoenix update","Оновлення Phoenix"),
 "checks"=>self.l("Звуки применены","Sounds applied","Звуки застосовано"),
 "enable"=>self.l("Проверки Phoenix","Phoenix checks","Перевірки Phoenix"),
 "account"=>txt(&self.s,"username"),"signup"=>signup,"device"=>"GitHub","login"|"legacy"=>login,
 "publish"=>self.l("Поделиться паком","Share pack","Поділитися паком"),
 _=>self.l("Удалить из мастерской?","Delete from workshop?","Видалити з майстерні?")};
 u.label(R::new(title).size(24.));u.add_space(3.);
 match mode.as_str(){
 "apply"|"restore"|"recover"|"delete"=>{
 if mode=="apply"&&system::phoenix().is_some(){u.label(self.l("Подпись Discord.exe станет недействительной. Клиент может не запуститься. Оригинал можно вернуть в настройках. При первом запуске загрузится FFmpeg с PyPI.","Changing Discord.exe invalidates its signature and may prevent startup. Restore in Settings. First use downloads FFmpeg from PyPI.","Підпис Discord.exe стане недійсним. Клієнт може не запуститися. Відновлення в налаштуваннях. Спочатку завантажиться FFmpeg з PyPI."));}
 if mode=="delete"{u.label(txt(&self.selected,"name"));}else if mode=="recover"{u.label(self.l("Загрузить последнюю подборку для повторного применения?","Load the last selection to reapply it?","Завантажити останню добірку для повторного застосування?"));}else{u.colored_label(ACC,self.l("Полностью закрой Discord через трей.","Quit Discord from the system tray.","Повністю закрий Discord через трей."));}
 u.horizontal(|u|{if button(u,back,false){self.modal.clear()}
 if button(u,if mode=="apply"{apply}else{self.l("Подтвердить","Confirm","Підтвердити")},true){
 self.modal.clear();self.sound=None;
 self.run(u,match mode.as_str(){"delete"=>"delete","recover"=>"recover","restore"=>"Restore",_=>"Apply"},self.selected.clone())
 }});
 },
 "checks"|"enable"=>{
 u.label(self.l("Проверять звуки после обновлений?","Check sounds after updates?","Перевіряти звуки після оновлень?"));
 u.colored_label(SUB,self.l("Добавим ярлык в автозагрузку Windows и попробуем создать задачу при запуске Discord. Для неё нужен аудит процессов. Вернуть звуки можно только с твоего подтверждения.","Adds a Windows Startup shortcut and requests a Discord launch task. This requires process auditing. Changes require confirmation.","Додамо ярлик в автозавантаження й спробуємо створити завдання для запуску Discord. Потрібен аудит процесів. Зміни лише за підтвердженням."));
 let label=self.l("Больше не спрашивать","Don't ask again","Більше не запитувати");
 if mode=="checks"{u.checkbox(&mut self.skip,label);}
 u.horizontal(|u|{
 if button(u,self.l("Не сейчас","Not now","Не зараз"),false){if mode=="checks"&&self.skip{let _=fs::write(home().join("skip-phoenix-offer"),"1");}self.modal.clear()}
 if button(u,go,true){self.modal.clear();self.run(u,"checks",json!(true))}
 });
 },
 "account"=>{if button(u,self.l("Выйти","Sign out","Вийти"),false){self.logout()}},
 "device"=>{u.label("github.com/login/device");u.label(R::new(txt(&self.flow,"userCode")).size(28.).color(ACC));if button(u,"GitHub ↗",true){let _=std::process::Command::new("explorer.exe").arg("https://github.com/login/device").spawn();}},
 "publish"=>{
 field(u,&mut self.title,"Name",false);field(u,&mut self.desc,"Description",false);self.categories(u,1);
 if button(u,self.l("Опубликовать для всех","Publish to everyone","Опублікувати для всіх"),true){self.run(u,"publish",json!({"name":self.title,"description":self.desc,"category":CATS[self.cat]}))}
 },
 _=>{
 let pwd=self.l("Пароль","Password","Пароль");let repeat=self.l("Повтори пароль","Confirm password","Повтори пароль");
 field(u,&mut self.email,if mode=="legacy"{"Username"}else{"Email"},false);field(u,&mut self.password,pwd,true);
 if mode=="signup"{field(u,&mut self.confirm,repeat,true)}
 let auth=json!({"email":self.email.trim(),"password":self.password});
 u.horizontal(|u|{
 if button(u,if mode=="signup"{signup}else{login},true){
 if mode=="signup"&&(self.password!=self.confirm||self.password.chars().count()<10){self.status=self.l("Пароли должны совпадать, минимум 10 символов","Match both passwords, at least 10 characters","Паролі мають збігатися, мінімум 10 символів").into()}else{self.run(u,&mode,auth.clone())}}
 if button(u,"GitHub ↗",false){self.run(u,"github",Value::Null)}
 if u.link(if mode=="login"{signup}else{login}).clicked(){self.modal=if mode=="login"{"signup"}else{"login"}.into()}
 });
 if mode=="login"{
 u.horizontal_wrapped(|u|{
 if u.link(self.l("Сбросить пароль","Reset password","Скинути пароль")).clicked(){self.run(u,"reset",auth.clone())}
 if u.link(self.l("Подтвердить почту","Verify email","Підтвердити пошту")).clicked(){self.run(u,"resend",auth)}
 if u.link(self.l("Старый аккаунт","Legacy login","Старий акаунт")).clicked(){self.modal="legacy".into()}
 });}
 }
 }
 if !self.status.is_empty()&&mode!="checks"{u.colored_label(ACC,self.status.chars().take(200).collect::<String>());}
 if self.rx.is_some(){u.spinner();}else if matches!(mode.as_str(),"device"|"login"|"signup"|"legacy"|"publish"|"account")&&u.link(back).clicked(){self.modal.clear()}
 });
        if dialog.should_close() && self.rx.is_none() {
            self.modal.clear()
        }
        if self.modal.is_empty() {
            self.password.clear();
            self.confirm.clear();
            self.flow = Value::Null
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &e::Context, _: &mut eframe::Frame) {
        e::CentralPanel::default()
            .frame(e::Frame::NONE.fill(BG))
            .show(ctx, |u| {
                if let Err(err) = self.finish(u) {
                    self.log = err.to_string();
                    self.status = self
                        .log
                        .lines()
                        .find(|line| line.contains("ERROR:"))
                        .unwrap_or(self.log.trim())
                        .to_string();
                    if self.modal == "device" {
                        self.modal = "login".into()
                    }
                }
                if self.rx.is_some() {
                    u.disable();
                    ctx.request_repaint_after(Duration::from_millis(150))
                }
                self.nav(u);
                let width = (u.available_width() - 100.).min(820.);
                let left = (u.available_width() - width) / 2.;
                let bottom = u.max_rect().bottom() - 22.;
                let y = u.cursor().top() + 10.;
                let rect = Rect::from_min_max(pos2(left, y), pos2(left + width, bottom - 66.));
                let mut body = u.new_child(e::UiBuilder::new().max_rect(rect));
                let title = [
                    self.l("Звуковые паки", "Sound packs", "Звукові паки"),
                    self.l("Мои звуки", "My sounds", "Мої звуки"),
                    self.l("Мастерская", "Workshop", "Майстерня"),
                    self.l("Мои публикации", "My uploads", "Мої публікації"),
                    self.l("Настройки", "Settings", "Налаштування"),
                ][self.page];
                body.label(R::new(title).size(28.));
                body.add_space(6.);
                e::ScrollArea::vertical()
                    .id_salt(self.page)
                    .auto_shrink([false, false])
                    .show(&mut body, |u| match self.page {
                        0 => self.presets(u),
                        1 => self.editor(u),
                        2 | 3 => self.catalog(u),
                        _ => self.settings(u),
                    });
                let mut foot = u.new_child(
                    e::UiBuilder::new()
                        .max_rect(Rect::from_min_max(
                            pos2(left, bottom - 48.),
                            pos2(left + width, bottom),
                        ))
                        .layout(e::Layout::right_to_left(e::Align::Center)),
                );
                if self.page < 2
                    && button(
                        &mut foot,
                        self.l(
                            "Применить в Discord",
                            "Apply to Discord",
                            "Застосувати в Discord",
                        ),
                        true,
                    )
                {
                    self.status.clear();
                    self.modal = "apply".into()
                }
                if self.rx.is_some() {
                    foot.spinner();
                }
                let count = packs::KEYS
                    .iter()
                    .filter(|k| self.s["enabled"][**k] == true)
                    .count();
                let msg = if self.status.is_empty() && self.page < 2 {
                    format!("{}  ·  {count} / 7", txt(&self.s, "name"))
                } else {
                    self.status.clone()
                };
                foot.add(e::Label::new(R::new(msg.trim()).color(SUB)).truncate())
                    .on_hover_text(msg);
            });
        if self.rx.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(Cmd::CancelClose);
        }
        self.dialog(ctx);
    }
}
