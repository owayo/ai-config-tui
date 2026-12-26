use std::path::PathBuf;

use anyhow::{Result, bail};
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
};
use ratatui::{
    DefaultTerminal,
    widgets::{ListState, TableState},
};

use crate::{
    catalog::{self, ChoiceHelp},
    document::{self, Config},
    editor::Editor,
    fields::{self, Field, Kind},
    profile::{Profiles, Provider, expand_path},
    ui,
};

pub enum Loaded {
    Pending,
    Ready(Box<Config>),
    Failed(String),
}
#[derive(Clone, Copy, PartialEq)]
pub enum Focus {
    Profiles,
    Settings,
}

pub enum Modal {
    Select {
        field: Box<Field>,
        options: Vec<PickOption>,
        state: ListState,
        scroll: u16,
        error: Option<String>,
    },
    Edit {
        editor: Editor,
        path: Option<Vec<String>>,
        plain: bool,
        title: String,
        error: Option<String>,
    },
    Add {
        provider: Option<Provider>,
        name: Editor,
        directory: Editor,
        active: usize,
        error: Option<String>,
    },
    Search(Editor),
    Confirm {
        action: Action,
        scroll: u16,
    },
    Help {
        scroll: u16,
    },
    Detail {
        scroll: u16,
    },
}

pub struct PickOption {
    pub label: String,
    pub value: PickValue,
    pub help: ChoiceHelp,
}

pub enum PickValue {
    Unset,
    Value(serde_json::Value),
    Keep,
    Custom,
}

pub enum Action {
    Save,
    Reset(Vec<String>),
    Reload,
    RemoveProfile,
    Quit,
}

pub struct App {
    pub profiles: Profiles,
    pub documents: Vec<Loaded>,
    pub home: PathBuf,
    pub selected: usize,
    pub focus: Focus,
    pub profile_state: ListState,
    pub table_state: TableState,
    pub query: String,
    pub modal: Option<Modal>,
    pub status: String,
    pub is_error: bool,
    pub reveal: bool,
    pub quit: bool,
}

impl App {
    pub fn new(profiles: Profiles, home: PathBuf, initial: Option<&str>) -> Result<Self> {
        let selected = if let Some(name) = initial {
            profiles
                .items
                .iter()
                .position(|item| item.name == name)
                .ok_or_else(|| anyhow::anyhow!("指定されたプロファイルが見つかりません"))?
        } else {
            0
        };
        let documents = profiles.items.iter().map(|_| Loaded::Pending).collect();
        let display_selected = profiles
            .display_order()
            .iter()
            .position(|&index| index == selected);
        let mut app = Self {
            profiles,
            documents,
            home,
            selected,
            focus: Focus::Settings,
            profile_state: ListState::default().with_selected(display_selected),
            table_state: TableState::default().with_selected(Some(0)),
            query: String::new(),
            modal: None,
            status: "Enter: 編集  /  Ctrl+S: 保存  /  a: プロファイル追加  /  ?: ヘルプ".into(),
            is_error: false,
            reveal: false,
            quit: false,
        };
        app.ensure_loaded();
        Ok(app)
    }

    pub fn config(&self) -> Option<&Config> {
        match &self.documents[self.selected] {
            Loaded::Ready(config) => Some(config),
            _ => None,
        }
    }
    pub fn config_mut(&mut self) -> Option<&mut Config> {
        match &mut self.documents[self.selected] {
            Loaded::Ready(config) => Some(config),
            _ => None,
        }
    }
    pub fn rows(&self) -> Vec<Field> {
        let Some(config) = self.config() else {
            return Vec::new();
        };
        fields::hierarchy(fields::fields(config), config.provider, &self.query)
    }
    pub fn current_field(&self) -> Option<Field> {
        self.rows()
            .get(self.table_state.selected().unwrap_or(0))
            .cloned()
    }
    pub fn dirty_count(&self) -> usize {
        self.documents
            .iter()
            .filter(|state| matches!(state, Loaded::Ready(config) if config.dirty()))
            .count()
    }

    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        execute!(std::io::stdout(), event::EnableBracketedPaste)?;
        let result = self.event_loop(terminal);
        let cleanup = execute!(std::io::stdout(), event::DisableBracketedPaste);
        result.and(cleanup.map_err(Into::into))
    }

    fn event_loop(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while !self.quit {
            terminal.draw(|frame| ui::draw(frame, self))?;
            // タイマーで変わる表示はない。入力や端末サイズの変更まで再描画を待つ。
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => self.handle_key(key),
                Event::Paste(text) => self.paste(&text),
                _ => {}
            }
        }
        Ok(())
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if self.modal.is_some() {
            self.handle_modal(key);
            return;
        }
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('q') | KeyCode::Char('c')
                if key.code == KeyCode::Char('q') || control =>
            {
                if self.dirty_count() > 0 {
                    self.confirm(Action::Quit);
                } else {
                    self.quit = true;
                }
            }
            KeyCode::Char('s') => self.request_save(),
            KeyCode::Tab | KeyCode::BackTab => {
                self.focus = if self.focus == Focus::Profiles {
                    Focus::Settings
                } else {
                    Focus::Profiles
                }
            }
            KeyCode::Left => self.focus = Focus::Profiles,
            KeyCode::Right => self.focus = Focus::Settings,
            KeyCode::Up | KeyCode::Char('k') => self.navigate(-1),
            KeyCode::Down | KeyCode::Char('j') => self.navigate(1),
            KeyCode::PageUp => self.navigate(-10),
            KeyCode::PageDown => self.navigate(10),
            KeyCode::Char('[') => self.move_profile(-1),
            KeyCode::Char(']') => self.move_profile(1),
            KeyCode::Enter | KeyCode::Char('e') if self.focus == Focus::Settings => {
                self.edit_field()
            }
            KeyCode::Enter if self.focus == Focus::Profiles => self.focus = Focus::Settings,
            KeyCode::Char('i')
                if self.focus == Focus::Settings && self.current_field().is_some() =>
            {
                self.modal = Some(Modal::Detail { scroll: 0 });
            }
            KeyCode::Char(' ') if self.focus == Focus::Settings => self.toggle_bool(),
            KeyCode::Char('E') | KeyCode::F(4) => self.edit_document(),
            KeyCode::Char('a') => {
                self.modal = Some(Modal::Add {
                    provider: None,
                    name: Editor::new(""),
                    directory: Editor::new("~/"),
                    active: 0,
                    error: None,
                })
            }
            KeyCode::Char('x') if self.focus == Focus::Profiles => {
                if self.selected < 2 {
                    self.message("既定のプロファイルは解除できません", true);
                } else {
                    self.confirm(Action::RemoveProfile);
                }
            }
            KeyCode::Char('d') if self.focus == Focus::Settings => {
                if let Some(field) = self.current_field().filter(|field| field.value.is_some()) {
                    // 廃止・非推奨の実値は取り除ける。通常の参照項目は削除も受け付けない。
                    if let Some(reason) = field.disabled_reason()
                        && field.warning_label().is_none()
                    {
                        self.message(reason, true);
                    } else {
                        self.confirm(Action::Reset(field.path.clone()));
                    }
                }
            }
            KeyCode::Char('r') => {
                if self.config().is_some_and(Config::dirty) {
                    self.confirm(Action::Reload);
                } else {
                    self.reload();
                }
            }
            KeyCode::Char('/') => self.modal = Some(Modal::Search(Editor::new(&self.query))),
            KeyCode::Esc => {
                self.query.clear();
                self.table_state.select(Some(0));
            }
            KeyCode::Char('h') => self.reveal = !self.reveal,
            KeyCode::Char('u') => {
                let selected = self.current_field().map(|field| field.path.clone());
                let undone = self.config_mut().is_some_and(Config::undo);
                self.restore_selection(selected);
                self.message(
                    if undone {
                        "変更を1つ取り消しました"
                    } else {
                        "取り消す変更はありません"
                    },
                    false,
                );
            }
            KeyCode::Char('?') | KeyCode::F(1) => self.modal = Some(Modal::Help { scroll: 0 }),
            _ => {}
        }
    }

    fn handle_modal(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.modal = None;
            return;
        }
        let Some(mut modal) = self.modal.take() else {
            return;
        };
        let apply = key.code == KeyCode::Char('s') && key.modifiers.contains(KeyModifiers::CONTROL);
        match &mut modal {
            Modal::Select {
                field,
                options,
                state,
                scroll,
                error,
            } => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Char('q')) {
                    return;
                }
                let index = state.selected().unwrap_or(0);
                match key.code {
                    KeyCode::Up if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        *scroll = scroll.saturating_sub(1);
                    }
                    KeyCode::Down if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        *scroll = scroll.saturating_add(1);
                    }
                    KeyCode::Up | KeyCode::Char('k') => state.select(Some(index.saturating_sub(1))),
                    KeyCode::Down | KeyCode::Char('j') => {
                        state.select(Some((index + 1).min(options.len() - 1)))
                    }
                    KeyCode::PageUp => state.select(Some(index.saturating_sub(10))),
                    KeyCode::PageDown => state.select(Some((index + 10).min(options.len() - 1))),
                    KeyCode::Home => state.select(Some(0)),
                    KeyCode::End => state.select(Some(options.len() - 1)),
                    KeyCode::Enter | KeyCode::Char(' ') => match &options[index].value {
                        PickValue::Keep => {
                            self.message("現在の値を保持しました", false);
                            return;
                        }
                        PickValue::Custom => {
                            self.open_editor(field);
                            return;
                        }
                        value => {
                            let result = if let Some(config) = self.config_mut() {
                                match value {
                                    PickValue::Unset if field.value.is_none() => Ok(()),
                                    PickValue::Unset => config.remove(&field.path),
                                    PickValue::Value(value)
                                        if config.matches_choice(&field.path, value) =>
                                    {
                                        Ok(())
                                    }
                                    PickValue::Value(value) => {
                                        let input = value
                                            .as_str()
                                            .map(String::from)
                                            .unwrap_or_else(|| value.to_string());
                                        config.set(&field.path, &input, value.is_string())
                                    }
                                    PickValue::Custom | PickValue::Keep => unreachable!(),
                                }
                            } else {
                                bail_result("設定ファイルを読み込めません")
                            };
                            match result {
                                Ok(()) => {
                                    self.message(
                                        "変更を反映しました。Ctrl+Sでファイルへ保存します",
                                        false,
                                    );
                                    self.clamp_selection();
                                    return;
                                }
                                Err(problem) => *error = Some(format!("{problem:#}")),
                            }
                        }
                    },
                    _ => {}
                }
                if state.selected() != Some(index) {
                    *scroll = 0;
                }
            }
            Modal::Edit {
                editor,
                path,
                plain,
                error,
                ..
            } => {
                if key.code == KeyCode::Esc {
                    return;
                }
                if apply || (key.code == KeyCode::Enter && *plain) {
                    let selected = self.current_field().map(|field| field.path.clone());
                    let result = if let Some(config) = self.config_mut() {
                        if let Some(path) = path {
                            config.set(path, &editor.text(), *plain)
                        } else {
                            config.replace(editor.text())
                        }
                    } else {
                        bail_result("設定ファイルを読み込めません")
                    };
                    match result {
                        Ok(()) => {
                            self.message("変更を反映しました。Ctrl+Sでファイルへ保存します", false);
                            self.restore_selection(selected);
                            return;
                        }
                        Err(problem) => *error = Some(format!("{problem:#}")),
                    }
                } else {
                    editor.handle(key, !*plain);
                }
            }
            Modal::Add {
                provider,
                name,
                directory,
                active,
                error,
            } => {
                if key.code == KeyCode::Esc {
                    return;
                }
                if apply {
                    let result =
                        expand_path(std::path::Path::new(directory.text().trim()), &self.home)
                            .and_then(|directory| {
                                let detected = Provider::resolve(*provider, &directory)?;
                                self.profiles.add(name.text(), detected, directory)
                            });
                    match result {
                        Ok(()) => {
                            self.documents.push(Loaded::Pending);
                            self.select_profile(self.profiles.items.len() - 1);
                            self.message("プロファイルを登録しました", false);
                            return;
                        }
                        Err(problem) => *error = Some(format!("{problem:#}")),
                    }
                } else {
                    match key.code {
                        KeyCode::Tab | KeyCode::Down | KeyCode::Enter => {
                            *active = (*active + 1) % 3
                        }
                        KeyCode::BackTab | KeyCode::Up => *active = (*active + 2) % 3,
                        KeyCode::Right | KeyCode::Char(' ') if *active == 0 => {
                            *provider = match provider {
                                None => Some(Provider::Claude),
                                Some(Provider::Claude) => Some(Provider::Codex),
                                Some(Provider::Codex) => None,
                            }
                        }
                        KeyCode::Left if *active == 0 => {
                            *provider = match provider {
                                None => Some(Provider::Codex),
                                Some(Provider::Codex) => Some(Provider::Claude),
                                Some(Provider::Claude) => None,
                            }
                        }
                        _ if *active == 1 => name.handle(key, false),
                        _ if *active == 2 => directory.handle(key, false),
                        _ => {}
                    }
                }
            }
            Modal::Search(editor) => {
                if key.code == KeyCode::Esc {
                    return;
                }
                if key.code == KeyCode::Enter {
                    self.query = editor.text();
                    let rows = self.rows();
                    let mut index = rows
                        .iter()
                        .position(|field| !field.group && field.matches_query(&self.query))
                        .unwrap_or(0);
                    // テンプレートの名前や説明で見つけたときは、同じ定義に対応する
                    // 設定済みの行があれば、そこから編集を始められるようにする。
                    if let Some(template) = rows.get(index).filter(|field| field.template)
                        && let Some(concrete) =
                            rows.iter().position(|field| {
                                !field.template
                                    && field.value.is_some()
                                    && field.path.len() == template.path.len()
                                    && template.path.iter().zip(&field.path).all(
                                        |(part, actual)| catalog::segment_matches(part, actual),
                                    )
                                    && field.matches_query(&self.query)
                            })
                    {
                        index = concrete;
                    }
                    self.table_state.select(Some(index));
                    return;
                }
                editor.handle(key, false);
            }
            Modal::Help { scroll } | Modal::Detail { scroll } => match key.code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('?') | KeyCode::Char('q') => return,
                KeyCode::Down | KeyCode::PageDown | KeyCode::Char('j') => {
                    *scroll = scroll.saturating_add(5);
                }
                KeyCode::Up | KeyCode::PageUp | KeyCode::Char('k') => {
                    *scroll = scroll.saturating_sub(5);
                }
                _ => {}
            },
            Modal::Confirm { action, scroll } => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Char('n')) {
                    return;
                }
                if matches!(
                    key.code,
                    KeyCode::Down | KeyCode::PageDown | KeyCode::Char('j')
                ) {
                    *scroll = scroll.saturating_add(5);
                }
                if matches!(key.code, KeyCode::Up | KeyCode::PageUp | KeyCode::Char('k')) {
                    *scroll = scroll.saturating_sub(5);
                }
                if matches!(key.code, KeyCode::Enter | KeyCode::Char('y')) {
                    let result = self.perform(action);
                    if let Err(problem) = result {
                        self.message(format!("{problem:#}"), true);
                    }
                    return;
                }
            }
        }
        self.modal = Some(modal);
    }

    fn perform(&mut self, action: &Action) -> Result<()> {
        match action {
            Action::Save => {
                if let Some(config) = self.config_mut() {
                    let backup = config.save()?;
                    self.message(
                        backup.map_or_else(
                            || "保存しました".into(),
                            |path| format!("保存しました · バックアップ: {}", path.display()),
                        ),
                        false,
                    );
                }
            }
            Action::Reset(path) => {
                if let Some(config) = self.config_mut() {
                    config.remove(path)?;
                }
                self.message("設定を未設定に戻しました。Ctrl+Sで保存します", false);
                self.clamp_selection();
            }
            Action::Reload => self.reload(),
            Action::RemoveProfile => {
                let position = self.profile_state.selected().unwrap_or(0);
                self.profiles.remove(self.selected)?;
                self.documents.remove(self.selected);
                let order = self.profiles.display_order();
                self.select_profile(order[position.min(order.len() - 1)]);
                self.message("登録を解除しました（設定ファイルは保持されます）", false);
            }
            Action::Quit => self.quit = true,
        }
        Ok(())
    }

    fn request_save(&mut self) {
        if self.config().is_some_and(Config::dirty) {
            self.confirm(Action::Save);
        } else {
            self.message("保存する変更はありません", false);
        }
    }
    fn confirm(&mut self, action: Action) {
        self.modal = Some(Modal::Confirm { action, scroll: 0 });
    }
    fn edit_field(&mut self) {
        let Some(field) = self.current_field() else {
            return;
        };
        if let Some(reason) = field.disabled_reason() {
            self.message(reason, true);
            return;
        }
        if !field.choices.is_empty() {
            let mut options = vec![PickOption {
                label: "未設定（このキーを削除）".into(),
                value: PickValue::Unset,
                help: ChoiceHelp::local(
                    "このファイルからキーを削除します。他の設定ファイルや実行時の既定値が使われる場合があります。既定値そのものは書き込みません。",
                ),
            }];
            let mut selected = 0;
            for value in &field.choices {
                let label = value
                    .as_str()
                    .map(String::from)
                    .unwrap_or_else(|| value.to_string());
                if self
                    .config()
                    .is_some_and(|config| config.matches_choice(&field.path, value))
                {
                    selected = options.len();
                }
                options.push(PickOption {
                    label,
                    value: PickValue::Value(value.clone()),
                    help: catalog::choice_help(
                        self.profiles.items[self.selected].provider,
                        &field.path,
                        value,
                    )
                    .unwrap_or_else(|| {
                        ChoiceHelp::local("この候補の説明はまだ登録されていません。")
                    }),
                });
            }
            if field.value.is_some() && selected == 0 {
                // 秘密情報は一覧と同じく、表示を許可するまで伏せる。保持する値は変えない。
                let current = if field.sensitive && !self.reveal {
                    "[hidden]".into()
                } else {
                    field.value.clone().unwrap_or_default()
                };
                selected = options.len();
                options.push(PickOption {
                    label: format!("現在の値: {current}（候補外）"),
                    value: PickValue::Keep,
                    help: ChoiceHelp::local(
                        "候補一覧にない現在の値をそのまま保持します。値の型・引用符・コメントを変更しません。",
                    ),
                });
            }
            if field.custom {
                options.push(PickOption {
                    label: "任意の値を入力…".into(),
                    value: PickValue::Custom,
                    help: ChoiceHelp::local(
                        "モデルIDや独自の値を編集画面で入力します。利用できる値は契約・CLI・プロバイダーによって異なります。",
                    ),
                });
            }
            self.modal = Some(Modal::Select {
                field: Box::new(field),
                options,
                state: ListState::default().with_selected(Some(selected)),
                scroll: 0,
                error: None,
            });
            return;
        }
        self.open_editor(&field);
    }

    fn open_editor(&mut self, field: &Field) {
        if field.kind == Kind::Document {
            self.edit_document();
            return;
        }
        let text = field.value.clone().unwrap_or_else(|| {
            if !field.initial.is_empty() {
                field.initial.clone()
            } else {
                match field.kind {
                    Kind::Bool => "false".into(),
                    _ => String::new(),
                }
            }
        });
        // 構造化された値の入力欄は、現在の値の表記から始める。文字列の中身だけを出すと、
        // 変えずに反映しても数値などに変わるか、構文の誤りになる。
        let literal = self
            .config()
            .and_then(|config| config.parsed.as_ref())
            .filter(|_| field.kind != Kind::String)
            .and_then(|parsed| fields::string_literal(parsed, &field.path));
        let text = if let Some(literal) = literal {
            literal
        } else if field.kind == Kind::Raw
            && field
                .choices
                .iter()
                .any(|value| value.as_str() == Some(&text))
        {
            serde_json::to_string(&text).unwrap_or(text)
        } else if self
            .config()
            .is_some_and(|config| config.string_uses_crlf(&field.path))
        {
            text.replace("\r\n", "\n")
        } else {
            text
        };
        self.modal = Some(Modal::Edit {
            editor: Editor::new(&text),
            path: Some(field.path.clone()),
            plain: field.kind == Kind::String,
            title: format!("{} · {}", field.label, field.suggestions),
            error: None,
        });
    }
    fn edit_document(&mut self) {
        if let Some(config) = self.config() {
            // 改行がすべて CRLF のファイルは LF で編集し、反映時に Config::replace が CRLF に
            // 戻す。CR が「�」と表示され、行末の入力が CR の後ろに入るのを防ぐ。改行が
            // 混在するファイルは、変えずに反映しても差分が出ないよう、そのまま開く。
            let text = if document::uses_crlf(&config.text) {
                config.text.replace("\r\n", "\n")
            } else {
                config.text.clone()
            };
            self.modal = Some(Modal::Edit {
                editor: Editor::new(&text),
                path: None,
                plain: false,
                title: format!("{} 全体編集", config.provider.filename()),
                error: None,
            });
        }
    }
    fn toggle_bool(&mut self) {
        let Some(field) = self
            .current_field()
            .filter(|field| field.kind == Kind::Bool)
        else {
            return;
        };
        if let Some(reason) = field.disabled_reason() {
            self.message(reason, true);
            return;
        }
        if let Some(config) = self.config_mut() {
            let result = config.set(
                &field.path,
                if field.value.as_deref() == Some("true") {
                    "false"
                } else {
                    "true"
                },
                false,
            );
            match result {
                Ok(()) => self.message("値を切り替えました。Ctrl+Sで保存します", false),
                Err(error) => self.message(format!("{error:#}"), true),
            }
        }
    }
    fn paste(&mut self, text: &str) {
        match &mut self.modal {
            Some(Modal::Edit { editor, plain, .. }) => editor.insert(text, !*plain),
            Some(Modal::Add { name, active, .. }) if *active == 1 => name.insert(text, false),
            Some(Modal::Add {
                directory, active, ..
            }) if *active == 2 => directory.insert(text, false),
            Some(Modal::Search(editor)) => editor.insert(text, false),
            _ => {}
        }
    }
    fn navigate(&mut self, offset: isize) {
        if self.focus == Focus::Profiles {
            self.move_profile(offset);
        } else {
            self.table_state.select(Some(
                self.table_state
                    .selected()
                    .unwrap_or(0)
                    .saturating_add_signed(offset)
                    .min(self.rows().len().saturating_sub(1)),
            ));
        }
    }
    fn move_profile(&mut self, offset: isize) {
        let order = self.profiles.display_order();
        let position = order
            .iter()
            .position(|&index| index == self.selected)
            .unwrap_or(0);
        let next = position.saturating_add_signed(offset).min(order.len() - 1);
        self.select_profile(order[next]);
    }
    fn select_profile(&mut self, index: usize) {
        self.selected = index;
        self.profile_state.select(
            self.profiles
                .display_order()
                .iter()
                .position(|&item| item == index),
        );
        self.table_state.select(Some(0));
        self.query.clear();
        self.reveal = false;
        self.ensure_loaded();
    }
    fn ensure_loaded(&mut self) {
        if matches!(self.documents[self.selected], Loaded::Pending) {
            let profile = &self.profiles.items[self.selected];
            self.documents[self.selected] =
                match self.profiles.validate(self.selected).and_then(|()| {
                    Config::load(
                        profile.path(),
                        profile.provider,
                        self.profiles.state_dir.clone(),
                    )
                }) {
                    Ok(config) => Loaded::Ready(Box::new(config)),
                    Err(error) => Loaded::Failed(format!("{error:#}")),
                };
        }
    }
    fn reload(&mut self) {
        let selected = self.current_field().map(|field| field.path.clone());
        self.documents[self.selected] = Loaded::Pending;
        self.ensure_loaded();
        self.restore_selection(selected);
        let error = match &self.documents[self.selected] {
            Loaded::Ready(config) => config.error.as_deref(),
            Loaded::Failed(error) => Some(error.as_str()),
            Loaded::Pending => None,
        };
        match error {
            Some(error) => self.message(format!("再読み込みエラー: {error}"), true),
            None => self.message("ファイルを再読み込みしました", false),
        }
    }
    /// 行が増減しても、選んでいた設定を選んだままにする。
    fn restore_selection(&mut self, path: Option<Vec<String>>) {
        match path.and_then(|path| self.rows().iter().position(|field| field.path == path)) {
            Some(index) => self.table_state.select(Some(index)),
            None => self.clamp_selection(),
        }
    }
    fn clamp_selection(&mut self) {
        let index = self
            .table_state
            .selected()
            .unwrap_or(0)
            .min(self.rows().len().saturating_sub(1));
        self.table_state.select(Some(index));
    }
    fn message(&mut self, message: impl Into<String>, error: bool) {
        self.status = message.into();
        self.is_error = error;
    }
}

fn bail_result(message: &str) -> Result<()> {
    bail!("{message}")
}
