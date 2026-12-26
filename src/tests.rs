use std::{fs, path::PathBuf};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};
use tempfile::{TempDir, tempdir};

use crate::{
    app::{App, Focus, Loaded, Modal},
    document::{self, Config, Parsed, parse},
    editor::Editor,
    fields,
    profile::{Profile, ProfileOrigin, Profiles, Provider, expand_path},
    storage::Snapshot,
    ui,
};

struct Fixture {
    directory: TempDir,
}

impl Fixture {
    fn new() -> Self {
        Self {
            directory: tempdir().unwrap(),
        }
    }
    fn path(&self, path: &str) -> PathBuf {
        self.directory.path().join(path)
    }
    fn write(&self, path: &str, text: &str) -> PathBuf {
        let path = self.path(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }
    fn config(&self, provider: Provider, text: &str) -> Config {
        let path = self.write(provider.filename(), text);
        Config::load(path, provider, self.path("state")).unwrap()
    }
    fn profiles(&self) -> Profiles {
        Profiles {
            items: vec![
                Profile {
                    name: "Claude · Default".into(),
                    provider: Provider::Claude,
                    directory: self.path(".claude"),
                    origin: ProfileOrigin::Builtin,
                },
                Profile {
                    name: "Codex · Default".into(),
                    provider: Provider::Codex,
                    directory: self.path(".codex"),
                    origin: ProfileOrigin::Builtin,
                },
            ],
            snapshot: Snapshot::load(self.path("registry/profiles.toml"), self.path("state"))
                .unwrap(),
            state_dir: self.path("state"),
        }
    }
    fn app(&self) -> App {
        App::new(self.profiles(), self.directory.path().to_owned(), None).unwrap()
    }
}

fn path(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).into()).collect()
}
fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn screen_text(terminal: &Terminal<TestBackend>) -> String {
    let buffer = terminal.backend().buffer();
    let mut text = String::new();
    for row in buffer.content.chunks(buffer.area.width as usize) {
        let mut column = 0;
        while column < row.len() {
            let symbol = row[column].symbol();
            text.push_str(symbol);
            column += unicode_width::UnicodeWidthStr::width(symbol).max(1);
        }
        text.push('\n');
    }
    text
}

fn screen(app: &mut App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| ui::draw(frame, app)).unwrap();
    screen_text(&terminal)
}

#[test]
fn web_search_picker_explains_modes_scrolls_and_saves_only_the_chosen_value() {
    let fixture = Fixture::new();
    let original = "web_search = 'cached' # keep this comment\n";
    let file = fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    select_field(&mut app, "web_search");
    let mut terminal = Terminal::new(TestBackend::new(60, 16)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let cached = screen_text(&terminal);
    assert!(cached.contains("OpenAIが管理"), "{cached}");
    app.handle_key(key(KeyCode::End));
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let live = screen_text(&terminal);
    assert!(live.contains("live"), "{live}");
    assert!(live.contains("Webから最新"), "{live}");
    assert_eq!(app.config().unwrap().text, original);
    assert_eq!(app.dirty_count(), 0);
    for _ in 0..30 {
        app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::CONTROL));
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    }
    let source = screen_text(&terminal);
    assert!(
        source.contains("learn.chatgpt.com/docs/web-search"),
        "{source}"
    );
    let Some(Modal::Select { options, state, .. }) = &app.modal else {
        panic!()
    };
    assert_eq!(options[state.selected().unwrap()].label, "live");
    app.handle_key(key(KeyCode::Up));
    let Some(Modal::Select { scroll, .. }) = &app.modal else {
        panic!()
    };
    assert_eq!(*scroll, 0);
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    assert!(screen_text(&terminal).contains("検索索引を通じて"));
    choose(&mut app, "live");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    assert!(app.config().unwrap().dirty());
    app.handle_key(control('s'));
    app.handle_key(key(KeyCode::Enter));
    let saved = fs::read_to_string(file).unwrap();
    let Parsed::Toml(document) = parse(Provider::Codex, &saved).unwrap() else {
        panic!()
    };
    assert_eq!(document["web_search"].as_str(), Some("live"));
    assert!(saved.contains("# keep this comment"));
}

#[test]
fn choice_help_uses_provider_path_and_json_type_and_keeps_literal_dots() {
    use crate::catalog::choice_help;
    use serde_json::json;

    let history = choice_help(
        Provider::Codex,
        &path(&["history", "persistence"]),
        &json!("none"),
    )
    .unwrap();
    let opener = choice_help(Provider::Codex, &path(&["file_opener"]), &json!("none")).unwrap();
    assert!(history.description.contains("history.jsonl"));
    assert!(opener.description.contains("URI"));
    assert_ne!(history.description, opener.description);
    let browser = path(&["browser_use", "allow_history_access"]);
    assert!(choice_help(Provider::Codex, &browser, &json!(false)).is_some());
    assert!(choice_help(Provider::Codex, &browser, &json!("false")).is_none());
    assert!(choice_help(Provider::Claude, &browser, &json!(false)).is_none());
    assert!(
        choice_help(
            Provider::Codex,
            &path(&["web_search"]),
            &json!("future-mode")
        )
        .is_none()
    );
    let project = path(&["projects", "/tmp/work.space", "trust_level"]);
    assert!(choice_help(Provider::Codex, &project, &json!("trusted")).is_some());
    let wrong_path = path(&["projects", "/tmp/work", "space", "trust_level"]);
    assert!(choice_help(Provider::Codex, &wrong_path, &json!("trusted")).is_none());
}

#[test]
fn picker_operations_and_unexplained_values_do_not_claim_official_help() {
    let fixture = Fixture::new();
    let original = "[tui]\nnotifications = ['agent-turn-complete'] # keep\n";
    fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    select_field(&mut app, "tui.notifications");
    let Some(Modal::Select { options, state, .. }) = &app.modal else {
        panic!()
    };
    let current = &options[state.selected().unwrap()];
    assert!(current.help.description.contains("そのまま保持"));
    assert!(current.help.source.is_empty());
    let unset = &options[0];
    assert!(unset.help.description.contains("キーを削除"));
    let unexplained = options
        .iter()
        .find(|option| option.label == "false")
        .unwrap();
    assert!(unexplained.help.description.contains("まだ登録"));
    assert!(unexplained.help.source.is_empty());
    app.handle_key(key(KeyCode::Esc));
    assert_eq!(app.config().unwrap().text, original);
    assert_eq!(app.dirty_count(), 0);
    app.handle_key(key(KeyCode::Char('[')));
    select_field(&mut app, "model");
    let Some(Modal::Select { options, .. }) = &app.modal else {
        panic!()
    };
    let custom = options.last().unwrap();
    assert!(custom.help.description.contains("編集画面で入力"));
    assert!(custom.help.source.is_empty());
    assert!(
        options
            .iter()
            .find(|option| option.label == "opus")
            .unwrap()
            .help
            .source
            .starts_with("https://code.claude.com/")
    );
}

#[test]
fn curated_choice_explanations_match_catalog_values_and_have_official_sources() {
    use std::collections::HashSet;

    let help: serde_json::Value =
        serde_json::from_str(include_str!("../data/choice-help.ja.json")).unwrap();
    assert!(!help["verified_at"].as_str().unwrap().is_empty());
    // 公式の資料サイト、公式リポジトリの更新履歴・リリースノート、公式SDKの配布物だけを出典にする。
    for (name, provider, source_prefixes) in [
        (
            "claude",
            Provider::Claude,
            &[
                "https://code.claude.com/",
                "https://github.com/anthropics/claude-code/",
                "https://registry.npmjs.org/@anthropic-ai/claude-agent-sdk/-/",
            ][..],
        ),
        (
            "codex",
            Provider::Codex,
            &[
                "https://learn.chatgpt.com/",
                "https://github.com/openai/codex/",
            ][..],
        ),
    ] {
        let mut seen = HashSet::new();
        for group in help[name].as_array().unwrap() {
            let source = group["source"].as_str().unwrap();
            assert!(
                source_prefixes
                    .iter()
                    .any(|prefix| source.starts_with(prefix)),
                "{name}: {source}"
            );
            for key in group["keys"].as_array().unwrap() {
                let key = key.as_str().unwrap();
                let entry = crate::catalog::entries(provider)
                    .iter()
                    .find(|entry| entry.key == key)
                    .unwrap_or_else(|| panic!("{name}: {key}"));
                for choice in group["choices"].as_array().unwrap() {
                    assert!(
                        entry.choices.contains(&choice["value"]),
                        "{name}: {key}: {choice}"
                    );
                    assert!(!choice["description"].as_str().unwrap().trim().is_empty());
                    assert!(
                        seen.insert((key, choice["value"].to_string())),
                        "duplicate: {key}"
                    );
                }
            }
        }
    }
}

#[test]
fn incorrectly_typed_current_values_keep_their_own_option_and_are_not_explained_as_booleans() {
    let fixture = Fixture::new();
    let original = "[browser_use]\nallow_history_access = 'false' # preserve\n";
    fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    select_field(&mut app, "browser_use.allow_history_access");
    let Some(Modal::Select { options, state, .. }) = &app.modal else {
        panic!()
    };
    let current = &options[state.selected().unwrap()];
    assert!(current.label.contains("候補外"));
    assert!(current.help.source.is_empty());
    assert!(
        options
            .iter()
            .find(|option| option.label == "false")
            .unwrap()
            .help
            .description
            .contains("履歴へのアクセスを制限")
    );
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.config().unwrap().text, original);
    assert_eq!(app.dirty_count(), 0);
    select_field(&mut app, "browser_use.allow_history_access");
    choose(&mut app, "false");
    let Parsed::Toml(document) = app.config().unwrap().parsed.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(
        document["browser_use"]["allow_history_access"].as_bool(),
        Some(false)
    );
    assert!(app.config().unwrap().dirty());
}

#[test]
fn selecting_the_same_typed_value_keeps_json_and_toml_formatting_and_drafts() {
    let fixture = Fixture::new();
    let json = "{ \"model\": \"opus\", \"custom\": 7 }\n";
    let toml = "web_search = 'cached' # keep formatting\n";
    fixture.write(".claude/settings.json", json);
    fixture.write(".codex/config.toml", toml);
    let mut app = fixture.app();
    select_field(&mut app, "model");
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.config().unwrap().text, json);
    assert!(!app.config().unwrap().dirty());
    app.handle_key(key(KeyCode::Char(']')));
    select_field(&mut app, "web_search");
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.config().unwrap().text, toml);
    assert!(!app.config().unwrap().dirty());
    app.config_mut()
        .unwrap()
        .set(&path(&["custom"]), "true", false)
        .unwrap();
    let draft = app.config().unwrap().text.clone();
    select_field(&mut app, "web_search");
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::CONTROL));
    app.handle_key(key(KeyCode::Esc));
    assert_eq!(app.config().unwrap().text, draft);
    assert!(app.config().unwrap().dirty());
}
fn control(character: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(character), KeyModifiers::CONTROL)
}

#[test]
fn missing_config_is_read_only_until_explicit_save() {
    let fixture = Fixture::new();
    let mut config = Config::load(
        fixture.path("new/settings.json"),
        Provider::Claude,
        fixture.path("state"),
    )
    .unwrap();
    assert!(!config.snapshot.exists());
    assert!(!config.dirty());
    config.save().unwrap();
    assert!(!fixture.path("new").exists());
    assert!(!fixture.path("state").exists());
    config.set(&path(&["model"]), "custom-model", true).unwrap();
    assert!(!fixture.path("new").exists());
    assert!(config.save().unwrap().is_none());
    assert!(fixture.path("new/settings.json").is_file());
}

#[test]
fn json_edits_preserve_unknown_keys_and_insertion_order() {
    let fixture = Fixture::new();
    let mut config = fixture.config(
        Provider::Claude,
        "{\"future\":{\"enabled\":true},\"model\":\"before\",\"last\":42}",
    );
    config.set(&path(&["model"]), "after", true).unwrap();
    let Parsed::Json(json) = config.parsed.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(json["future"]["enabled"], true);
    assert_eq!(json["last"], 42);
    assert!(config.text.find("future").unwrap() < config.text.find("model").unwrap());
    config.remove(&path(&["model"])).unwrap();
    assert!(!config.text.contains("before"));
    assert!(config.text.contains("future"));
}

#[test]
fn removing_json_keys_preserves_the_order_of_remaining_keys() {
    let fixture = Fixture::new();
    let original = r#"{"first":1,"second":2,"third":3,"nested":{"first":1,"second":2,"third":3}}"#;
    for parts in [&["first"][..], &["nested", "first"][..]] {
        let mut config = fixture.config(Provider::Claude, original);
        config.remove(&path(parts)).unwrap();
        let Parsed::Json(json) = config.parsed.as_ref().unwrap() else {
            panic!()
        };
        let object = if parts.len() == 1 {
            json
        } else {
            &json["nested"]
        };
        let expected = if parts.len() == 1 {
            vec!["second", "third", "nested"]
        } else {
            vec!["second", "third"]
        };
        assert_eq!(
            object
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            expected
        );
        assert!(config.undo());
        assert_eq!(config.text, original);
    }
}

#[test]
fn unchanged_json_edits_preserve_formatting_and_undo_history() {
    let fixture = Fixture::new();
    let original = r#"{"language":"Japanese","nested":{"enabled":true}}"#;
    let mut config = fixture.config(Provider::Claude, original);
    config.remove(&path(&["model"])).unwrap();
    config.set(&path(&["language"]), "Japanese", true).unwrap();
    config
        .set(&path(&["nested"]), r#"{"enabled":true}"#, false)
        .unwrap();
    assert_eq!(config.text, original);
    assert!(!config.dirty());
    assert!(!config.undo());
    config.set(&path(&["language"]), "English", true).unwrap();
    let changed = config.text.clone();
    config.remove(&path(&["missing", "child"])).unwrap();
    assert_eq!(config.text, changed);
    assert!(config.undo());
    assert_eq!(config.text, original);
}

#[test]
fn unset_numeric_settings_open_empty_and_require_an_explicit_value() {
    for (provider, name, initial) in [
        (Provider::Claude, "cleanupPeriodDays", "Claude · Default"),
        (Provider::Codex, "model_context_window", "Codex · Default"),
    ] {
        let fixture = Fixture::new();
        let mut app = App::new(
            fixture.profiles(),
            fixture.directory.path().to_owned(),
            Some(initial),
        )
        .unwrap();
        select_field(&mut app, name);
        let Some(Modal::Edit { editor, .. }) = &app.modal else {
            panic!()
        };
        assert_eq!(editor.text(), "");
        app.handle_key(control('s'));
        assert!(matches!(
            &app.modal,
            Some(Modal::Edit { error: Some(_), .. })
        ));
        assert_eq!(app.dirty_count(), 0);
        let Some(Modal::Edit { editor, .. }) = &mut app.modal else {
            panic!()
        };
        editor.insert("30", false);
        app.handle_key(control('s'));
        assert!(app.modal.is_none());
        assert_eq!(app.current_field().unwrap().value.as_deref(), Some("30"));
        assert_eq!(app.config().unwrap().provider, provider);
    }
}

#[test]
fn invalid_profiles_do_not_block_other_profiles_and_can_be_reloaded_after_repair() {
    let fixture = Fixture::new();
    let mut profiles = fixture.profiles();
    profiles
        .add("Work".into(), Provider::Claude, fixture.path("work"))
        .unwrap();
    fixture.write("work", "keep");
    let mut app = App::new(profiles, fixture.directory.path().to_owned(), Some("Work")).unwrap();
    assert!(matches!(&app.documents[app.selected], Loaded::Failed(_)));
    app.handle_key(key(KeyCode::Char('[')));
    assert!(app.config().is_some());
    app.handle_key(key(KeyCode::Char(']')));
    fs::remove_file(fixture.path("work")).unwrap();
    fixture.write("work/settings.json", "{}");
    app.handle_key(key(KeyCode::Char('r')));
    assert!(app.config().is_some());
}

#[test]
fn toml_edits_preserve_comments_and_nested_inline_tables() {
    let fixture = Fixture::new();
    let mut config = fixture.config(Provider::Codex, "# model comment\nmodel = 'before' # keep inline\nfuture = { nested = { enabled = false } }\n\n[model_providers.custom]\nbase_url = 'https://example.com/api' # keep provider\n");
    config.set(&path(&["model"]), "after", true).unwrap();
    config
        .set(&path(&["future", "nested", "enabled"]), "true", false)
        .unwrap();
    config
        .set(
            &path(&["sandbox_workspace_write", "network_access"]),
            "false",
            false,
        )
        .unwrap();
    assert!(config.text.contains("# model comment"));
    assert!(config.text.contains("# keep inline"));
    assert!(config.text.contains("# keep provider"));
    assert!(config.text.contains("enabled = true"));
    assert!(parse(Provider::Codex, &config.text).is_ok());
    config
        .remove(&path(&["future", "nested", "enabled"]))
        .unwrap();
    assert!(!config.text.contains("enabled = true"));
}

#[test]
fn removing_toml_keys_keeps_standalone_and_inline_comments() {
    for (original, parts, comment) in [
        (
            "# 共通設定\nmodel = 'before'\napproval_policy = 'never'\n",
            vec!["model"],
            "# 共通設定",
        ),
        (
            "model = 'before'\n\n# 権限の注記\napproval_policy = 'never'\nsandbox_mode = 'read-only'\n",
            vec!["approval_policy"],
            "# 権限の注記",
        ),
        (
            "# 最後の注記\nmodel = 'before' # 行末の注記\n",
            vec!["model"],
            "# 最後の注記",
        ),
        (
            "# テーブル直前の注記\nmodel = 'before'\n[tui]\nnotifications = true\n",
            vec!["model"],
            "# テーブル直前の注記",
        ),
        (
            "[tui]\n# 子項目の注記\nnotifications = true\n# 末尾の注記\n",
            vec!["tui", "notifications"],
            "# 子項目の注記",
        ),
        (
            "# ドット付きキーの注記\ntui.notifications = true\nmodel = 'before'\n",
            vec!["tui", "notifications"],
            "# ドット付きキーの注記",
        ),
        (
            "mcp_servers.work = {\n  # 次がドット付きキーの注記\n  command = 'x',\n  env.FOO = 'y',\n}\n",
            vec!["mcp_servers", "work", "command"],
            "# 次がドット付きキーの注記",
        ),
    ] {
        let fixture = Fixture::new();
        let mut config = fixture.config(Provider::Codex, original);
        config.remove(&path(&parts)).unwrap();
        assert!(config.text.contains(comment), "{}", config.text);
        if original.contains("# 行末の注記") {
            assert!(config.text.contains("# 行末の注記"));
        }
        if original.contains("# 末尾の注記") {
            assert!(config.text.contains("# 末尾の注記"));
        }
        assert!(parse(Provider::Codex, &config.text).is_ok());
        assert!(config.undo());
        assert_eq!(config.text, original);
    }
}

#[test]
fn literal_dots_in_keys_are_not_split_into_paths() {
    let fixture = Fixture::new();
    let mut config = fixture.config(
        Provider::Codex,
        "[projects.\"/tmp/work.space\"]\ntrust_level = \"trusted\"\n",
    );
    let field = fields::fields(&config)
        .into_iter()
        .find(|field| field.path.last().unwrap() == "trust_level" && !field.template)
        .unwrap();
    assert_eq!(
        field.path,
        path(&["projects", "/tmp/work.space", "trust_level"])
    );
    config.set(&field.path, "untrusted", true).unwrap();
    let Parsed::Toml(document) = config.parsed.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(
        document["projects"]["/tmp/work.space"]["trust_level"].as_str(),
        Some("untrusted")
    );
}

#[test]
fn invalid_edits_never_replace_the_working_document_or_leak_source() {
    let fixture = Fixture::new();
    let mut config = fixture.config(Provider::Codex, "model = \"before\"\n");
    let previous = config.text.clone();
    let error = config
        .replace("password = \"private-test-value\n".into())
        .unwrap_err()
        .to_string();
    assert!(!error.contains("private-test-value"));
    assert_eq!(config.text, previous);
    assert!(config.set(&path(&["model"]), "[", false).is_err());
    assert_eq!(config.text, previous);
    assert!(parse(Provider::Claude, "[]").is_err());
}

#[test]
fn reloading_reports_io_and_parse_failures_and_can_recover() {
    let fixture = Fixture::new();
    let file = fixture.write(".claude/settings.json", "{}");
    let mut app = fixture.app();

    fs::write(&file, [0xff]).unwrap();
    app.handle_key(key(KeyCode::Char('r')));
    assert!(app.is_error);
    assert!(app.status.contains("UTF-8"));
    assert!(app.config().is_none());

    fs::write(&file, "{ broken").unwrap();
    app.handle_key(key(KeyCode::Char('r')));
    assert!(app.is_error);
    assert!(app.status.contains("構文"));
    assert_eq!(app.config().unwrap().text, "{ broken");

    fs::write(&file, "{}").unwrap();
    app.handle_key(key(KeyCode::Char('r')));
    assert!(!app.is_error);
    assert!(app.config().unwrap().error.is_none());
}

#[test]
fn toml_syntax_error_counts_characters_after_a_newline() {
    let error = parse(Provider::Codex, "\n\"設定\" = ]").err().unwrap();
    assert!(error.to_string().contains("2行 8列"), "{error}");
}

#[test]
fn broken_existing_file_can_be_repaired_and_backed_up() {
    let fixture = Fixture::new();
    let mut config = fixture.config(Provider::Claude, "{ broken");
    assert!(config.error.is_some());
    assert!(!config.dirty());
    config.replace("{\"model\":\"sonnet\"}\n".into()).unwrap();
    let backup = config.save().unwrap().unwrap();
    assert_eq!(fs::read_to_string(backup).unwrap(), "{ broken");
    assert!(config.error.is_none());
    assert!(!config.dirty());
}

#[test]
fn undo_restores_the_previous_draft_including_an_invalid_original() {
    let fixture = Fixture::new();
    let mut config = fixture.config(Provider::Claude, "{ broken");
    config.replace("{}\n".into()).unwrap();
    assert!(config.undo());
    assert_eq!(config.text, "{ broken");
    assert!(config.error.is_some());
    assert!(!config.dirty());
    assert!(!config.undo());
    config.replace("{}\n".into()).unwrap();
    config.set(&path(&["model"]), "sonnet", true).unwrap();
    assert!(config.undo());
    assert_eq!(config.text, "{}\n");
}

#[test]
fn external_changes_and_concurrent_creation_are_not_overwritten() {
    let fixture = Fixture::new();
    let file = fixture.write("settings.json", "original");
    let mut first = Snapshot::load(file.clone(), fixture.path("state")).unwrap();
    let mut second = Snapshot::load(file.clone(), fixture.path("state")).unwrap();
    first.save("first").unwrap();
    assert!(second.save("second").is_err());
    assert_eq!(fs::read_to_string(file).unwrap(), "first");
    let mut missing =
        Snapshot::load(fixture.path("new/config.toml"), fixture.path("state")).unwrap();
    fixture.write("new/config.toml", "external");
    assert!(missing.save("mine").is_err());
    assert_eq!(
        fs::read_to_string(fixture.path("new/config.toml")).unwrap(),
        "external"
    );
}

#[test]
fn snapshot_rejects_invalid_utf8_and_oversized_files_without_writing() {
    let fixture = Fixture::new();
    let invalid = fixture.path("invalid.json");
    fs::write(&invalid, [0xff]).unwrap();
    let snapshot = Snapshot::load(invalid.clone(), fixture.path("state")).unwrap();
    assert!(snapshot.text().is_err());
    assert!(Config::load(invalid, Provider::Claude, fixture.path("state")).is_err());

    let limit = 5 * 1024 * 1024;
    let file = fixture.path("boundary.txt");
    let boundary = "x".repeat(limit);
    fs::write(&file, &boundary).unwrap();
    let mut snapshot = Snapshot::load(file.clone(), fixture.path("state")).unwrap();
    assert_eq!(snapshot.text().unwrap(), Some(boundary.as_str()));
    assert!(snapshot.save(&(boundary.clone() + "x")).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), boundary);
    assert!(!fixture.path("state").exists());
    snapshot.save(&boundary).unwrap();
    fs::write(&file, boundary + "x").unwrap();
    assert!(Snapshot::load(file, fixture.path("state")).is_err());
}

#[test]
fn contended_save_lock_preserves_the_file_and_releases_after_failure() {
    let fixture = Fixture::new();
    let file = fixture.write("settings.json", "original");
    let mut snapshot = Snapshot::load(file.clone(), fixture.path("state")).unwrap();
    snapshot.save("first").unwrap();
    let lock_path = fs::read_dir(fixture.path("state/locks"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(lock_path)
        .unwrap();
    lock.try_lock().unwrap();
    assert!(snapshot.save("second").is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "first");
    drop(lock);
    snapshot.save("second").unwrap();
    assert_eq!(fs::read_to_string(file).unwrap(), "second");
}

#[cfg(unix)]
#[test]
fn read_only_settings_are_not_replaced() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new();
    let file = fixture.write("settings.json", "original");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o400)).unwrap();
    let mut snapshot = Snapshot::load(file.clone(), fixture.path("state")).unwrap();
    assert!(snapshot.save("changed").is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "original");
    assert_eq!(
        fs::metadata(file).unwrap().permissions().mode() & 0o777,
        0o400
    );
    assert!(!fixture.path("state/backups").exists());
}

#[test]
fn setting_labels_replace_terminal_control_characters() {
    let fixture = Fixture::new();
    fixture.write(".claude/settings.json", r#"{"custom\u001b[31m":"value"}"#);
    let mut app = fixture.app();
    // 正規表記のキーでは、制御文字をJSONのエスケープで表す。
    select_field(&mut app, r#""custom\u001b[31m""#);
    let mut terminal = Terminal::new(TestBackend::new(180, 45)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    assert!(
        !screen_text(&terminal)
            .chars()
            .any(|character| character.is_control() && character != '\n')
    );
}

#[test]
fn nested_environment_values_are_masked_until_revealed() {
    let fixture = Fixture::new();
    fixture.write(
        ".codex/config.toml",
        "[mcp_servers.work]\ncommand = 'example-command'\n[mcp_servers.work.env]\nCUSTOM_VALUE = 'private-environment-value'\n",
    );
    let mut app = App::new(
        fixture.profiles(),
        fixture.directory.path().to_owned(),
        Some("Codex · Default"),
    )
    .unwrap();
    select_field(&mut app, "mcp_servers.work.env.CUSTOM_VALUE");
    app.handle_key(key(KeyCode::Esc));
    let mut terminal = Terminal::new(TestBackend::new(180, 45)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    assert!(!screen_text(&terminal).contains("private-environment-value"));
    app.query = "mcp_servers.work.command".into();
    let index = app
        .rows()
        .iter()
        .position(|field| field.key() == "mcp_servers.work.command")
        .unwrap();
    app.table_state.select(Some(index));
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    assert!(screen_text(&terminal).contains("example-command"));
    assert!(!screen_text(&terminal).contains("private-environment-value"));
    app.query.clear();
    select_field(&mut app, "mcp_servers.work.env.CUSTOM_VALUE");
    app.handle_key(key(KeyCode::Esc));
    app.handle_key(key(KeyCode::Char('h')));
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    assert!(screen_text(&terminal).contains("private-environment-value"));
}

#[test]
fn ancestor_values_stay_masked_when_sensitive_children_are_filtered() {
    let fixture = Fixture::new();
    fixture.write(
        ".codex/config.toml",
        "[tui]\nnotifications = true\napi_key = 'hidden123'\n",
    );
    let mut app = App::new(
        fixture.profiles(),
        fixture.directory.path().to_owned(),
        Some("Codex · Default"),
    )
    .unwrap();
    app.query = "tui.notifications".into();
    let rows = app.rows();
    assert!(rows.iter().all(|field| field.key() != "tui.api_key"));
    let index = rows.iter().position(|field| field.key() == "tui").unwrap();
    assert!(rows[index].value.as_deref().unwrap().contains("hidden123"));
    app.table_state.select(Some(index));
    let mut terminal = Terminal::new(TestBackend::new(180, 45)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    assert!(!screen_text(&terminal).contains("hidden123"));
    app.handle_key(key(KeyCode::Char('h')));
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    assert!(screen_text(&terminal).contains("hidden123"));
}

#[test]
fn shell_environment_overrides_and_api_key_headers_are_masked() {
    for (text, name) in [
        (
            "[shell_environment_policy.set]\nCUSTOM_VALUE = 'hidden123'\n",
            "shell_environment_policy.set.CUSTOM_VALUE",
        ),
        (
            "[mcp_servers.work.http_headers]\nX-Api-Key = 'hidden123'\n",
            "mcp_servers.work.http_headers.X-Api-Key",
        ),
        (
            "[model_providers.work.http_headers]\nCookie = 'hidden123'\n",
            "model_providers.work.http_headers.Cookie",
        ),
        (
            "[otel.exporter.otlp-http.headers]\nx-vendor-credential = 'hidden123'\n",
            "otel.exporter.otlp-http.headers.x-vendor-credential",
        ),
    ] {
        let fixture = Fixture::new();
        fixture.write(".codex/config.toml", text);
        let mut app = App::new(
            fixture.profiles(),
            fixture.directory.path().to_owned(),
            Some("Codex · Default"),
        )
        .unwrap();
        select_field(&mut app, name);
        app.handle_key(key(KeyCode::Esc));
        let mut terminal = Terminal::new(TestBackend::new(180, 45)).unwrap();
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
        assert!(!screen_text(&terminal).contains("hidden123"));
        app.handle_key(key(KeyCode::Char('h')));
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
        assert!(screen_text(&terminal).contains("hidden123"));
    }
}

#[test]
fn json_item_edits_keep_unknown_numbers_without_rounding() {
    let fixture = Fixture::new();
    let original = r#"{"model":"before","large":12345678901234567890123,"precise":0.12345678901234567890123,"nested":{"tiny":1.234567890123456789e-100}}"#;
    let mut config = fixture.config(Provider::Claude, original);
    config.set(&path(&["model"]), "after", true).unwrap();
    for literal in [
        "12345678901234567890123",
        "0.12345678901234567890123",
        "1.234567890123456789e-100",
    ] {
        assert!(config.text.contains(literal), "number changed: {literal}");
    }
    config.save().unwrap();
    assert_eq!(
        fs::read_to_string(fixture.path("settings.json")).unwrap(),
        config.text
    );
    assert!(config.undo());
    assert_eq!(config.text, original);
}

#[test]
fn numeric_toml_values_exclude_outer_comments_and_keep_them_when_saved() {
    let fixture = Fixture::new();
    let mut config = fixture.config(
        Provider::Codex,
        "tool_output_token_limit = 1000 # existing limit\nextra = 0x10 # extra limit\n",
    );
    let rows = fields::fields(&config);
    for (key, expected) in [("tool_output_token_limit", "1000"), ("extra", "0x10")] {
        let field = rows.iter().find(|field| field.key() == key).unwrap();
        assert_eq!(field.value.as_deref(), Some(expected));
    }
    config
        .set(&path(&["tool_output_token_limit"]), "2000", false)
        .unwrap();
    assert!(config.text.contains("2000 # existing limit"));
    assert!(config.text.contains("0x10 # extra limit"));
}

#[test]
fn numeric_limits_are_visible_while_unknown_numeric_secrets_stay_masked() {
    let fixture = Fixture::new();
    let config = fixture.config(Provider::Codex,
        "tool_output_token_limit = 1000\nunknown_token = 123456\n[mcp_servers.work.env]\nTOKEN = '654321'\n");
    let rows = fields::fields(&config);
    for (key, sensitive) in [
        ("tool_output_token_limit", false),
        ("unknown_token", true),
        ("mcp_servers.work.env.TOKEN", true),
    ] {
        assert_eq!(
            rows.iter()
                .find(|field| field.key() == key)
                .unwrap()
                .sensitive,
            sensitive,
            "{key}"
        );
    }
}

#[test]
fn array_templates_do_not_describe_named_toml_tables() {
    let fixture = Fixture::new();
    let config = fixture.config(
        Provider::Codex,
        "[skills.config.work]\npath = '/tmp/example-skill'\n",
    );
    let field = fields::fields(&config)
        .into_iter()
        .find(|field| field.key() == "skills.config.work.path")
        .unwrap();
    assert!(!field.common);
    assert!(field.source.is_empty());
}

#[test]
fn mcp_readiness_picker_keeps_quoted_names_comments_and_unrelated_settings() {
    let fixture = Fixture::new();
    let original = "[mcp_servers.\"work.example\"]\nstartup_readiness = 'connection' # 接続の完了を待つ\nunknown_value = 42\n";
    let file = fixture.write(".codex/config.toml", original);
    let mut app = App::new(
        fixture.profiles(),
        fixture.directory.path().to_owned(),
        Some("Codex · Default"),
    )
    .unwrap();
    select_field(&mut app, "mcp_servers.\"work.example\".startup_readiness");
    let Some(Modal::Select { options, .. }) = &app.modal else {
        panic!("候補の選択画面が開いていません");
    };
    let choice = options
        .iter()
        .find(|option| option.label == "catalog")
        .unwrap();
    assert!(choice.help.description.contains("キャッシュ"));
    choose(&mut app, "catalog");
    app.config_mut().unwrap().save().unwrap();
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        original.replace("'connection'", "\"catalog\"")
    );
}

#[test]
fn choosing_custom_for_a_status_line_table_preserves_its_structure() {
    let fixture = Fixture::new();
    let original = concat!(
        "[tui]\n",
        "theme = 'plain' # 別の設定\n",
        "# ステータス行の提供元\n",
        "[tui.status_line_provider] # MCPのツール\n",
        "server = 'work'\n",
        "tool = 'status'\n",
    );
    let file = fixture.write(".codex/config.toml", original);
    let mut app = App::new(
        fixture.profiles(),
        fixture.directory.path().to_owned(),
        Some("Codex · Default"),
    )
    .unwrap();

    select_field(&mut app, "tui.status_line_provider");
    choose(&mut app, "任意の値を入力…");
    let Some(Modal::Edit { editor, path, .. }) = &app.modal else {
        panic!("編集画面が開いていません");
    };
    assert!(path.is_none());
    assert_eq!(editor.text(), original);
    app.handle_key(control('s'));
    assert_eq!(app.config().unwrap().text, original);
    assert!(!app.config().unwrap().dirty());

    select_field(&mut app, "tui.status_line_provider");
    choose(&mut app, "default");
    app.handle_key(control('s'));
    app.handle_key(key(KeyCode::Enter));
    let saved = fs::read_to_string(file).unwrap();
    let document = saved.parse::<toml_edit::DocumentMut>().unwrap();
    assert_eq!(
        document["tui"]["status_line_provider"].as_str(),
        Some("default")
    );
    assert!(saved.contains("theme = 'plain' # 別の設定"));
    assert!(saved.contains("# ステータス行の提供元"));
    assert!(saved.contains("# MCPのツール"));
}

#[test]
fn plugin_tool_reviewer_keeps_a_legacy_value_until_a_new_choice_is_saved() {
    let fixture = Fixture::new();
    let original = concat!(
        "[plugins.\"work.example\".apps.mail.tools.send]\n",
        "approvals_reviewer = 'guardian_subagent' # 現在値\n",
        "unknown_value = 42\n",
    );
    let file = fixture.write(".codex/config.toml", original);
    let mut app = App::new(
        fixture.profiles(),
        fixture.directory.path().to_owned(),
        Some("Codex · Default"),
    )
    .unwrap();
    let field = "plugins.\"work.example\".apps.mail.tools.send.approvals_reviewer";

    select_field(&mut app, field);
    let Some(Modal::Select { options, .. }) = &app.modal else {
        panic!("候補の選択画面が開いていません");
    };
    assert!(
        options
            .iter()
            .all(|option| option.label != "guardian_subagent")
    );
    choose(&mut app, "現在の値: guardian_subagent（候補外）");
    assert_eq!(app.config().unwrap().text, original);
    assert!(!app.config().unwrap().dirty());

    select_field(&mut app, field);
    choose(&mut app, "auto_review");
    app.handle_key(control('s'));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        original.replace("'guardian_subagent'", "\"auto_review\"")
    );
}

#[test]
fn canonical_keys_keep_dotted_quoted_and_template_parts_whole() {
    use crate::catalog::{key_path, key_text, parse_key};
    for (key, parts) in [
        (
            "notice.\"hide_gpt-5.1-codex-max_migration_prompt\"",
            path(&["notice", "hide_gpt-5.1-codex-max_migration_prompt"]),
        ),
        (
            "permissions.<name>.filesystem.\":workspace_roots\".<subpath-or-glob>",
            path(&[
                "permissions",
                "<name>",
                "filesystem",
                ":workspace_roots",
                "<subpath-or-glob>",
            ]),
        ),
        (
            "hooks.<Event>[].hooks[].async",
            path(&["hooks", "<Event>[]", "hooks[]", "async"]),
        ),
        (
            "mcp_servers.\"work.example\".command",
            path(&["mcp_servers", "work.example", "command"]),
        ),
    ] {
        assert_eq!(key_path(key), parts, "{key}");
        assert_eq!(key_text(&parts), key);
    }
    // 引用符・バックスラッシュ・制御文字・日本語・空の名前も1つの部品のまま往復する。
    let unusual = path(&["env", "a\"b\\c", "改行\nを含む", "", "*", "x y"]);
    let text = key_text(&unusual);
    assert_eq!(parse_key(&text), Some(unusual));
    // 正規表記でない入力は分割を諦めて、ドットで区切るだけにする。
    for broken in ["a..b", "a.", "\"unterminated", "a.\"b\"c", "a b.c"] {
        assert!(parse_key(broken).is_none(), "{broken}");
        assert_eq!(key_path(broken), broken.split('.').collect::<Vec<_>>());
    }
}

#[test]
fn bundled_keys_are_canonical_so_names_with_dots_stay_one_part() {
    use crate::catalog::{entries, key_text, parse_key};
    let canonical = |key: &str| parse_key(key).is_some_and(|parts| key_text(&parts) == key);
    for provider in [Provider::Claude, Provider::Codex] {
        for entry in entries(provider) {
            assert!(canonical(&entry.key), "catalog key: {}", entry.key);
        }
    }
    let help: serde_json::Value =
        serde_json::from_str(include_str!("../data/settings-help.ja.json")).unwrap();
    let choices: serde_json::Value =
        serde_json::from_str(include_str!("../data/choice-help.ja.json")).unwrap();
    for name in ["claude", "codex"] {
        for key in help[name].as_object().unwrap().keys() {
            assert!(canonical(key), "help key: {name}.{key}");
        }
        for group in choices[name].as_array().unwrap() {
            for key in group["keys"].as_array().unwrap() {
                let key = key.as_str().unwrap();
                assert!(canonical(key), "choice help key: {name}.{key}");
            }
        }
    }
    let notice = entries(Provider::Codex)
        .iter()
        .find(|entry| entry.key.starts_with("notice.\"hide_gpt-5.1"))
        .expect("the migration notice keeps its dotted name");
    assert_eq!(
        crate::catalog::key_path(&notice.key),
        path(&["notice", "hide_gpt-5.1-codex-max_migration_prompt"])
    );
}

#[test]
fn dotted_codex_notice_is_matched_toggled_and_saved_as_one_quoted_key() {
    let fixture = Fixture::new();
    let original =
        "# 移行の案内\n[notice]\n\"hide_gpt-5.1-codex-max_migration_prompt\" = true # 既読\n";
    let file = fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    app.focus = crate::app::Focus::Settings;
    let key_name = "notice.\"hide_gpt-5.1-codex-max_migration_prompt\"";
    let rows = app.rows();
    let matching = rows
        .iter()
        .filter(|field| field.path == path(&["notice", "hide_gpt-5.1-codex-max_migration_prompt"]))
        .collect::<Vec<_>>();
    assert_eq!(matching.len(), 1, "公式の項目と追加設定に分かれています");
    assert!(matching[0].common);
    assert_eq!(matching[0].key(), key_name);
    assert_eq!(matching[0].value.as_deref(), Some("true"));
    assert!(
        !rows
            .iter()
            .any(|field| field.path.iter().any(|part| part == "hide_gpt-5"))
    );
    // 引用符なしでドットをつないだ表記でも検索できる。
    app.query = "notice.hide_gpt-5.1-codex-max".into();
    assert!(app.rows().iter().any(|field| field.key() == key_name));
    app.query.clear();
    let index = app
        .rows()
        .iter()
        .position(|field| field.key() == key_name)
        .unwrap();
    app.table_state.select(Some(index));
    app.handle_key(key(KeyCode::Char(' ')));
    app.config_mut().unwrap().save().unwrap();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        original.replace("= true", "= false")
    );

    // 未設定から切り替えると、1つの引用されたキーとして書き込む。
    let empty = Fixture::new();
    let file = empty.write(".codex/config.toml", "");
    let mut app = empty.app();
    app.handle_key(key(KeyCode::Char(']')));
    app.focus = crate::app::Focus::Settings;
    let index = app
        .rows()
        .iter()
        .position(|field| field.key() == key_name)
        .unwrap();
    app.table_state.select(Some(index));
    app.handle_key(key(KeyCode::Char(' ')));
    app.config_mut().unwrap().save().unwrap();
    let saved = fs::read_to_string(&file).unwrap();
    let document = saved.parse::<toml_edit::DocumentMut>().unwrap();
    assert_eq!(
        document["notice"]["hide_gpt-5.1-codex-max_migration_prompt"].as_bool(),
        Some(true),
        "{saved}"
    );
    assert!(document["notice"].get("hide_gpt-5").is_none(), "{saved}");
}

#[test]
fn claude_sandbox_ask_preserves_mixed_entries_and_other_paths() {
    let fixture = Fixture::new();
    let file = fixture.write(
        ".claude/settings.json",
        r#"{"sandbox":{"filesystem":{"allowWrite":["./build"]}},"unknown":42}"#,
    );
    let mut app = fixture.app();
    let name = "sandbox.filesystem.ask";
    app.query = "アクセスの確認".into();
    let rows = app.rows();
    let field = rows.iter().find(|row| row.key() == name).unwrap();
    assert!(field.value.is_none());
    assert!(field.disabled_reason().is_none());
    assert_eq!(field.initial, "[]");
    let entries = serde_json::json!([
        "~/資料",
        {"path": "./reports", "access": "write", "yesLasts": "session", "reason": "確認"}
    ]);
    select_field(&mut app, name);
    let Some(Modal::Edit { editor, plain, .. }) = &mut app.modal else {
        panic!("パスの配列を編集できません");
    };
    assert!(!*plain);
    *editor = Editor::new("[");
    app.handle_key(control('s'));
    assert!(!app.config().unwrap().dirty());
    let Some(Modal::Edit {
        editor,
        error: Some(_),
        ..
    }) = &mut app.modal
    else {
        panic!("構文エラーを直すための入力画面が閉じました");
    };
    *editor = Editor::new(&entries.to_string());
    app.handle_key(control('s'));
    assert!(app.modal.is_none());
    app.config_mut().unwrap().save().unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(saved["sandbox"]["filesystem"]["ask"], entries);
    assert_eq!(saved["sandbox"]["filesystem"]["allowWrite"][0], "./build");
    assert_eq!(saved["unknown"], 42);

    select_field(&mut app, name);
    app.handle_key(control('s'));
    assert!(!app.config().unwrap().dirty());
    app.handle_key(key(KeyCode::Char('d')));
    app.handle_key(key(KeyCode::Enter));
    assert!(app.current_field().unwrap().value.is_none());
    app.handle_key(key(KeyCode::Char('u')));
    assert!(!app.config().unwrap().dirty());
    assert!(app.current_field().unwrap().value.is_some());
}

#[test]
fn nested_setting_in_existing_inline_table_keeps_siblings_and_comment() {
    let fixture = Fixture::new();
    let text = "skills = { extra = 'keep' } # keep\n";
    let mut config = fixture.config(Provider::Codex, text);
    let setting = path(&["skills", "bundled", "enabled"]);
    config.set(&setting, "false", false).unwrap();
    assert!(config.matches_choice(&setting, &serde_json::json!(false)));
    assert!(config.text.contains("extra = 'keep'"));
    assert!(config.text.contains("# keep"));
    assert!(config.undo());
    assert_eq!(config.text, text);
}

#[test]
fn claude_string_or_array_setting_uses_json_input_and_preserves_unknown_keys() {
    let fixture = Fixture::new();
    let file = fixture.write(
        ".claude/settings.json",
        r#"{"forceLoginOrgUUID":"before","unknown":"keep"}"#,
    );
    let mut app = fixture.app();
    select_field(&mut app, "forceLoginOrgUUID");
    let Some(Modal::Edit { editor, plain, .. }) = &mut app.modal else {
        panic!("JSONの入力画面が開いていません");
    };
    assert!(!*plain);
    *editor = Editor::new(
        r#"["00000000-0000-0000-0000-000000000001","00000000-0000-0000-0000-000000000002"]"#,
    );
    app.handle_key(control('s'));
    assert!(app.modal.is_none());
    app.config_mut().unwrap().save().unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(saved["forceLoginOrgUUID"].as_array().unwrap().len(), 2);
    assert_eq!(saved["unknown"], "keep");
}

#[test]
#[ignore = "設定一覧の性能を手動で計測する"]
fn benchmark_settings_rows() {
    use std::{hint::black_box, time::Instant};

    for provider in [Provider::Claude, Provider::Codex] {
        for extra_count in [0, 1000] {
            let fixture = Fixture::new();
            let text = match provider {
                Provider::Claude => serde_json::to_string(
                    &(0..extra_count)
                        .map(|index| (format!("extra_{index}"), serde_json::json!(index)))
                        .collect::<serde_json::Map<_, _>>(),
                )
                .unwrap(),
                Provider::Codex => (0..extra_count)
                    .map(|index| format!("extra_{index} = {index}\n"))
                    .collect::<String>(),
            };
            let profile = match provider {
                Provider::Claude => (".claude/settings.json", "Claude · Default"),
                Provider::Codex => (".codex/config.toml", "Codex · Default"),
            };
            fixture.write(profile.0, &text);
            let app = App::new(
                fixture.profiles(),
                fixture.directory.path().to_owned(),
                Some(profile.1),
            )
            .unwrap();
            for _ in 0..5 {
                black_box(app.rows());
            }
            let mut samples = Vec::new();
            for _ in 0..25 {
                let start = Instant::now();
                black_box(app.rows());
                samples.push(start.elapsed().as_micros());
            }
            eprintln!("{provider:?} 追加{extra_count}項目: {samples:?} µs");
            samples.sort_unstable();
            eprintln!(
                "中央値 {} µs、最小 {} µs、最大 {} µs",
                samples[12], samples[0], samples[24]
            );
        }
    }
}

#[test]
fn backups_are_rotated_per_file_and_kept_outside_the_profile() {
    let fixture = Fixture::new();
    let file = fixture.write("profile/settings.json", "0");
    let mut snapshot = Snapshot::load(file, fixture.path("state")).unwrap();
    for number in 1..=12 {
        snapshot.save(&number.to_string()).unwrap();
    }
    assert_eq!(
        fs::read_dir(fixture.path("state/backups")).unwrap().count(),
        10
    );
    assert_eq!(fs::read_dir(fixture.path("profile")).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn symlinks_and_file_modes_survive_save_and_retargeting_is_detected() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let fixture = Fixture::new();
    let target = fixture.write("dotfiles/settings.json", "original");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
    let link = fixture.path("settings.json");
    symlink(&target, &link).unwrap();
    let mut snapshot = Snapshot::load(link.clone(), fixture.path("state")).unwrap();
    let backup = snapshot.save("updated").unwrap().unwrap();
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), "updated");
    assert_eq!(
        fs::metadata(target).unwrap().permissions().mode() & 0o777,
        0o640
    );
    assert_eq!(
        fs::metadata(backup).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let other = fixture.write("other.json", "updated");
    fs::remove_file(&link).unwrap();
    symlink(other, &link).unwrap();
    assert!(snapshot.save("overwritten").is_err());
}

#[cfg(unix)]
#[test]
fn dangling_and_credential_symlinks_are_rejected() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    symlink(fixture.path("missing"), fixture.path("dangling")).unwrap();
    assert!(Snapshot::load(fixture.path("dangling"), fixture.path("state")).is_err());
    let credentials = fixture.write("auth.json", "{}");
    symlink(credentials, fixture.path("config.toml")).unwrap();
    assert!(Snapshot::load(fixture.path("config.toml"), fixture.path("state")).is_err());
}

#[test]
fn registration_conflict_preserves_the_existing_profiles_in_memory_and_on_disk() {
    let fixture = Fixture::new();
    let mut first = fixture.profiles();
    let mut stale = fixture.profiles();
    let registry = fixture.path("registry/profiles.toml");
    let names_before: Vec<_> = stale
        .items
        .iter()
        .map(|profile| profile.name.clone())
        .collect();

    first
        .add("Work".into(), Provider::Codex, fixture.path("work"))
        .unwrap();
    let saved = fs::read(&registry).unwrap();
    assert!(
        stale
            .add("Extra".into(), Provider::Codex, fixture.path("extra"))
            .is_err()
    );
    let names_after: Vec<_> = stale
        .items
        .iter()
        .map(|profile| profile.name.clone())
        .collect();
    assert_eq!(names_after, names_before);
    assert_eq!(fs::read(&registry).unwrap(), saved);
}

#[test]
fn profile_registration_is_persisted_and_removal_keeps_settings() {
    let fixture = Fixture::new();
    let mut profiles = fixture.profiles();
    let settings = fixture.write("work/settings.json", "{}");
    profiles
        .add("Work".into(), Provider::Claude, fixture.path("work"))
        .unwrap();
    assert!(
        profiles
            .add("Work".into(), Provider::Codex, fixture.path("other"))
            .is_err()
    );
    assert!(
        profiles
            .add("Duplicate".into(), Provider::Claude, fixture.path("work"))
            .is_err()
    );
    let loaded = Profiles::load(
        fixture.path("registry/profiles.toml"),
        fixture.directory.path(),
    )
    .unwrap();
    assert_eq!(loaded.items[2].name, "Work");
    assert!(profiles.remove(0).is_err());
    profiles.remove(2).unwrap();
    assert!(settings.exists());
    assert_eq!(profiles.items.len(), 2);
    assert_eq!(
        expand_path(
            std::path::Path::new("~/.claude-work/../.codex-home"),
            fixture.directory.path()
        )
        .unwrap(),
        fixture.path(".codex-home")
    );
}

#[test]
fn editor_handles_multiline_japanese_and_backspace_without_byte_splitting() {
    let mut editor = Editor::new("");
    editor.insert("日本語\nabc", true);
    assert_eq!(editor.text(), "日本語\nabc");
    editor.handle(key(KeyCode::Home), true);
    editor.handle(key(KeyCode::Backspace), true);
    assert_eq!(editor.text(), "日本語abc");
    assert_eq!(editor.visual_col(), 6);
    editor.handle(key(KeyCode::Backspace), true);
    assert_eq!(editor.text(), "日本abc");
    editor.insert("\u{1b}[31m", true);
    assert!(!editor.text().contains('\u{1b}'));
}

#[test]
fn editor_cursor_counts_the_visible_replacement_for_control_characters() {
    let original = "model = 'custom'\r\n";
    let mut editor = Editor::new(original);
    editor.handle(key(KeyCode::End), true);
    assert_eq!(
        editor.visual_col(),
        unicode_width::UnicodeWidthStr::width("model = 'custom'�")
    );
    assert_eq!(editor.text(), original);

    let mut editor = Editor::new("日\t\u{1b}本");
    assert_eq!(
        editor.visual_col(),
        unicode_width::UnicodeWidthStr::width("日    �本")
    );
    editor.handle(key(KeyCode::Backspace), true);
    assert_eq!(
        editor.visual_col(),
        unicode_width::UnicodeWidthStr::width("日    �")
    );
}

#[test]
fn editor_moves_across_lines_and_joins_or_splits_them_at_the_edges() {
    // 全体編集の複数行の操作。行の端の左右は前後の行へ移り、上下とページ移動は
    // 行の範囲と行の長さに収まる。
    let mut editor = Editor::new("[tui]\nalternate_screen = true\n# 末尾");
    assert_eq!((editor.row, editor.col), (0, 0));
    editor.handle(key(KeyCode::End), true);
    editor.handle(key(KeyCode::Right), true);
    assert_eq!((editor.row, editor.col), (1, 0));
    editor.handle(key(KeyCode::Left), true);
    assert_eq!((editor.row, editor.col), (0, 5));
    editor.handle(key(KeyCode::Down), true);
    editor.handle(key(KeyCode::End), true);
    assert_eq!((editor.row, editor.col), (1, 23));
    editor.handle(key(KeyCode::Down), true);
    assert_eq!((editor.row, editor.col), (2, 4));
    editor.handle(key(KeyCode::Down), true);
    editor.handle(key(KeyCode::PageDown), true);
    assert_eq!((editor.row, editor.col), (2, 4));
    editor.handle(key(KeyCode::PageUp), true);
    assert_eq!((editor.row, editor.col), (0, 4));
    editor.handle(KeyEvent::new(KeyCode::End, KeyModifiers::CONTROL), true);
    assert_eq!((editor.row, editor.col), (2, 4));
    editor.handle(KeyEvent::new(KeyCode::Home, KeyModifiers::CONTROL), true);
    assert_eq!((editor.row, editor.col), (0, 0));

    // 行末のEnterで行を分け、行頭のBackspaceと行末のDeleteで行をつなぐ。
    editor.handle(key(KeyCode::End), true);
    editor.handle(key(KeyCode::Enter), true);
    assert_eq!(
        editor.lines,
        ["[tui]", "", "alternate_screen = true", "# 末尾"]
    );
    assert_eq!((editor.row, editor.col), (1, 0));
    editor.handle(key(KeyCode::Backspace), true);
    assert_eq!((editor.row, editor.col), (0, 5));
    editor.handle(key(KeyCode::Delete), true);
    assert_eq!(editor.lines, ["[tui]alternate_screen = true", "# 末尾"]);
    editor.handle(key(KeyCode::Enter), true);
    assert_eq!(editor.text(), "[tui]\nalternate_screen = true\n# 末尾");
    // 最終行の末尾のDeleteと先頭行の行頭のBackspaceは、何も消さない。
    editor.handle(KeyEvent::new(KeyCode::End, KeyModifiers::CONTROL), true);
    editor.handle(key(KeyCode::Delete), true);
    editor.handle(KeyEvent::new(KeyCode::Home, KeyModifiers::CONTROL), true);
    editor.handle(key(KeyCode::Backspace), true);
    editor.handle(key(KeyCode::Left), true);
    assert_eq!(editor.text(), "[tui]\nalternate_screen = true\n# 末尾");
    assert_eq!((editor.row, editor.col), (0, 0));

    // 1行の入力欄では、Enterで改行を入れない。Tabは空白2つを入れる。
    let mut single = Editor::new("model");
    single.handle(key(KeyCode::Enter), false);
    single.handle(key(KeyCode::Tab), false);
    assert_eq!(single.lines, ["model  "]);
}

#[test]
fn multiline_paste_splits_the_current_line_once_and_keeps_the_tail() {
    // 行の途中に複数行を貼ると、カーソルの後ろの文字は最後の行の末尾に付く。
    let mut editor = Editor::new("[tui]\nab日cd\n# end");
    editor.handle(key(KeyCode::Down), true);
    editor.handle(key(KeyCode::Right), true);
    editor.handle(key(KeyCode::Right), true);
    editor.handle(key(KeyCode::Right), true);
    editor.insert("1\n二\r\n3", true);
    assert_eq!(editor.lines, ["[tui]", "ab日1", "二", "3cd", "# end"]);
    assert_eq!((editor.row, editor.col), (3, 1));
    // 末尾が改行なら、カーソルは新しい行の先頭に来る。
    editor.insert("x\n", true);
    assert_eq!(editor.lines, ["[tui]", "ab日1", "二", "3x", "cd", "# end"]);
    assert_eq!((editor.row, editor.col), (4, 0));
    // 1行の入力欄では改行を取り除いてつなぐ。
    let mut single = Editor::new("ab");
    single.handle(key(KeyCode::Left), false);
    single.insert("1\n2", false);
    assert_eq!((single.text().as_str(), single.col), ("a12b", 3));
}

#[test]
fn editor_scrolling_keeps_the_cursor_right_after_wide_characters_and_long_lines() {
    // 横にスクロールしても、カーソルの左には直前の文字が表示される。全角文字の途中から
    // 描けないことや、u16を超える列でずれないことを確かめる。
    for (text, last) in [
        ("あ".repeat(60), "あ"),
        (format!("a{}", "あ".repeat(60)), "あ"),
        (format!("{}Z", "a".repeat(70_000)), "Z"),
    ] {
        let fixture = Fixture::new();
        let mut app = fixture.app();
        app.handle_key(key(KeyCode::Char('E')));
        let Some(Modal::Edit { editor, .. }) = &mut app.modal else {
            panic!("expected editor")
        };
        *editor = Editor::new(&text);
        let mut terminal = Terminal::new(TestBackend::new(61, 16)).unwrap();
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
        let cursor = terminal.get_cursor_position().unwrap();
        let buffer = terminal.backend().buffer();
        let width = unicode_width::UnicodeWidthStr::width(last) as u16;
        assert_eq!(buffer[(cursor.x - width, cursor.y)].symbol(), last);
        assert_eq!(buffer[(cursor.x, cursor.y)].symbol(), " ");
    }
}

#[test]
fn editor_shows_the_text_and_cursor_after_characters_drawn_as_one_symbol() {
    // 合成した絵文字や半角カナの濁点は、文字ごとの幅の合計や文字列全体の幅が、描画の幅と
    // 一致しない。横にスクロールしてもしなくても、カーソルの左に直前の文字が見える。
    for symbol in [
        "👨\u{200d}👩\u{200d}👧",
        "👍🏽",
        "⚠\u{fe0f}",
        "1\u{fe0f}\u{20e3}",
        "ｶﾞ",
    ] {
        for count in [20, 40] {
            let fixture = Fixture::new();
            let mut app = fixture.app();
            app.handle_key(key(KeyCode::Char('E')));
            let Some(Modal::Edit { editor, .. }) = &mut app.modal else {
                panic!("expected editor")
            };
            *editor = Editor::new(&format!("{}END", symbol.repeat(count)));
            let mut terminal = Terminal::new(TestBackend::new(61, 16)).unwrap();
            terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
            let cursor = terminal.get_cursor_position().unwrap();
            let buffer = terminal.backend().buffer();
            let left = (cursor.x - 3..cursor.x)
                .map(|x| buffer[(x, cursor.y)].symbol())
                .collect::<String>();
            assert_eq!(left, "END", "{symbol} × {count}");
        }
    }
}

#[test]
fn secrets_inside_values_that_are_not_split_into_rows_are_masked() {
    // 一覧が子の行に分けない値 (子の定義がないオブジェクト、配列、テーブルの配列) の中の
    // 秘密情報も、hを押すまで伏せる。
    for (profile, file, text, name) in [
        (
            "Claude · Default",
            ".claude/settings.json",
            r#"{"myService":{"httpHeaders":{"Cookie":"hidden123"}}}"#,
            "myService",
        ),
        (
            "Claude · Default",
            ".claude/settings.json",
            r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"http","url":"https://hooks.example.com/pre","headers":{"Authorization":"Bearer hidden123"}}]}]}}"#,
            "hooks",
        ),
        (
            "Claude · Default",
            ".claude/settings.json",
            r#"{"myService":{"apiKey":"hidden123"}}"#,
            "myService",
        ),
        (
            "Codex · Default",
            ".codex/config.toml",
            "[[custom.servers]]\nname = 'a'\ntoken = 'hidden123'\n",
            "custom.servers",
        ),
        (
            "Codex · Default",
            ".codex/config.toml",
            "servers = [{ name = 'a', api_key = 'hidden123' }]\n",
            "servers",
        ),
    ] {
        let fixture = Fixture::new();
        fixture.write(file, text);
        let mut app = App::new(
            fixture.profiles(),
            fixture.directory.path().to_owned(),
            Some(profile),
        )
        .unwrap();
        app.focus = Focus::Settings;
        let rows = app.rows();
        let index = rows
            .iter()
            .position(|field| field.key() == name)
            .unwrap_or_else(|| panic!("{name}"));
        assert!(rows[index].sensitive, "{name}");
        app.table_state.select(Some(index));
        let mut terminal = Terminal::new(TestBackend::new(180, 45)).unwrap();
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
        assert!(!screen_text(&terminal).contains("hidden123"), "{name}");
    }
}

#[test]
fn crlf_files_keep_their_line_endings_in_item_and_whole_document_edits() {
    // 改行がすべてCRLFのファイルは、1項目の変更でも全体編集でもCRLFのまま保つ。
    let fixture = Fixture::new();
    let original = "model = 'a' # keep\r\nweb_search = 'cached'\r\n";
    let mut config = fixture.config(Provider::Codex, original);
    config
        .set(&path(&["approval_policy"]), "never", true)
        .unwrap();
    assert!(config.text.starts_with(original), "{:?}", config.text);
    assert!(document::uses_crlf(&config.text), "{:?}", config.text);
    let mut json = fixture.config(Provider::Claude, "{\r\n  \"model\": \"a\"\r\n}\r\n");
    json.set(&path(&["language"]), "Japanese", true).unwrap();
    assert!(document::uses_crlf(&json.text), "{:?}", json.text);

    // 全体編集で行末に追記しても、CRの後ろに入らず構文が壊れない。
    fixture.write(".codex/config.toml", original);
    let mut app = App::new(
        fixture.profiles(),
        fixture.directory.path().to_owned(),
        Some("Codex · Default"),
    )
    .unwrap();
    app.handle_key(key(KeyCode::Char('E')));
    app.handle_key(key(KeyCode::End));
    for character in " # note".chars() {
        app.handle_key(key(KeyCode::Char(character)));
    }
    app.handle_key(control('s'));
    assert!(app.modal.is_none());
    assert_eq!(
        app.config().unwrap().text,
        "model = 'a' # keep # note\r\nweb_search = 'cached'\r\n"
    );

    // 改行が混在するファイルは、変えずに反映しても変更にならない。
    fixture.write(".codex/config.toml", "a = 1\r\nb = 2\n");
    let mut app = App::new(
        fixture.profiles(),
        fixture.directory.path().to_owned(),
        Some("Codex · Default"),
    )
    .unwrap();
    app.handle_key(key(KeyCode::Char('E')));
    app.handle_key(control('s'));
    assert!(app.modal.is_none());
    assert!(!app.config().unwrap().dirty());
}

#[test]
fn editing_a_string_keeps_the_line_breaks_inside_it() {
    // 入力欄は LF で開き、反映する値は元の改行に合わせる。CRLF のファイルでは書き出しで LF が
    // CRLF に変わるので、複数行でもエスケープでも値が変わらないことを確かめる。
    let codex = ".codex/config.toml";
    for (file, original, name, expected) in [
        (
            codex,
            "model = 'a'\r\ndeveloper_instructions = \"\"\"\r\none\r\ntwo\"\"\"\r\n",
            "developer_instructions",
            "oneX\r\ntwoY",
        ),
        (
            codex,
            "model = 'a'\r\ndeveloper_instructions = '''\r\none\r\ntwo''' # 注記\r\n",
            "developer_instructions",
            "oneX\r\ntwoY",
        ),
        (
            codex,
            "model = 'a'\r\ndeveloper_instructions = \"one\\ntwo\"\r\n",
            "developer_instructions",
            "oneX\ntwoY",
        ),
        (
            codex,
            "developer_instructions = \"one\\r\\ntwo\"\n",
            "developer_instructions",
            "oneX\r\ntwoY",
        ),
        (
            ".claude/settings.json",
            "{\n  \"note\": \"one\\r\\ntwo\"\n}\n",
            "note",
            "oneX\r\ntwoY",
        ),
    ] {
        let fixture = Fixture::new();
        fixture.write(file, original);
        let mut app = fixture.app();
        if file == codex {
            app.handle_key(key(KeyCode::Char(']')));
        }
        // 変えずに反映すれば、引用符とエスケープの表記も残る。
        select_field(&mut app, name);
        app.handle_key(control('s'));
        assert_eq!(app.config().unwrap().text, original);

        select_field(&mut app, name);
        app.handle_key(key(KeyCode::End));
        app.handle_key(key(KeyCode::Char('X')));
        app.handle_key(KeyEvent::new(KeyCode::End, KeyModifiers::CONTROL));
        app.handle_key(key(KeyCode::Char('Y')));
        app.handle_key(control('s'));
        let config = app.config().unwrap();
        let value = match config.parsed.as_ref().unwrap() {
            Parsed::Json(root) => root[name].as_str(),
            Parsed::Toml(root) => root[name].as_str(),
        };
        assert_eq!(value, Some(expected), "{:?}", config.text);
        assert_eq!(
            document::uses_crlf(&config.text),
            document::uses_crlf(original)
        );
        assert_eq!(config.text.contains("注記"), original.contains("注記"));
    }
    // CR が単独で混ざる値は LF にそろえると戻せないので、そのまま開いて変えずに反映する。
    let fixture = Fixture::new();
    let original = "model = 'a'\r\ndeveloper_instructions = \"one\\r\\r\\ntwo\"\r\n";
    fixture.write(codex, original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    select_field(&mut app, "developer_instructions");
    app.handle_key(control('s'));
    assert_eq!(app.config().unwrap().text, original);
}

#[test]
fn json_syntax_errors_count_columns_in_characters_like_toml() {
    let ascii = parse(Provider::Claude, "{\n\"ab\": ]}")
        .err()
        .unwrap()
        .to_string();
    let wide = parse(Provider::Claude, "{\n\"設定\": ]}")
        .err()
        .unwrap()
        .to_string();
    assert_eq!(ascii, wide);
    assert!(ascii.contains("2行"), "{ascii}");
}

#[test]
fn undo_history_keeps_only_the_latest_thirty_edits() {
    // 取り消せるのは直近の30回まで。それより古い状態には戻らず、取り消し切った後も
    // 未保存の変更として残る。
    let fixture = Fixture::new();
    let mut config = fixture.config(Provider::Codex, "model = 'base'\n");
    for index in 1..=31 {
        config
            .set(&path(&["model"]), &format!("edit-{index}"), true)
            .unwrap();
    }
    assert!(config.text.contains("\"edit-31\""), "{}", config.text);
    for _ in 0..30 {
        assert!(config.undo());
    }
    assert!(!config.undo());
    assert!(config.text.contains("\"edit-1\""), "{}", config.text);
    assert!(config.dirty());
}

#[test]
fn the_selected_setting_stays_selected_when_rows_above_it_change() {
    // 廃止の項目は、値があるときだけ一覧の先頭に出る。取り消し・再読み込み・全体編集で行が
    // 増えても、選んでいた設定から動かない。
    let name = "hide_agent_reasoning";
    let without = "hide_agent_reasoning = true\n";
    let with = "profile = 'work'\nhide_agent_reasoning = true\n";
    let open = |fixture: &Fixture, text: &str| {
        fixture.write(".codex/config.toml", text);
        let mut app = fixture.app();
        app.handle_key(key(KeyCode::Char(']')));
        app
    };
    let select = |app: &mut App| {
        let index = app.rows().iter().position(|field| field.key() == name);
        app.table_state.select(index);
    };

    let fixture = Fixture::new();
    let mut app = open(&fixture, with);
    let config = app.config_mut().unwrap();
    config.remove(&path(&["profile"])).unwrap();
    assert_eq!(config.text, without);
    select(&mut app);
    app.handle_key(key(KeyCode::Char('u')));
    assert_eq!(app.config().unwrap().text, with);
    assert_eq!(app.current_field().unwrap().key(), name);

    let mut app = open(&fixture, without);
    select(&mut app);
    fixture.write(".codex/config.toml", with);
    app.handle_key(key(KeyCode::Char('r')));
    assert_eq!(app.config().unwrap().text, with);
    assert_eq!(app.current_field().unwrap().key(), name);

    let mut app = open(&fixture, without);
    select(&mut app);
    app.handle_key(key(KeyCode::Char('E')));
    let Some(Modal::Edit { editor, .. }) = &mut app.modal else {
        panic!("expected editor")
    };
    *editor = Editor::new(with);
    app.handle_key(control('s'));
    assert_eq!(app.config().unwrap().text, with);
    assert_eq!(app.current_field().unwrap().key(), name);
}

#[test]
fn editor_line_shortcuts_cut_at_character_boundaries() {
    // Ctrl+K はカーソルから行末まで、Ctrl+U は行頭からカーソルまでを消す。
    // 日本語の途中でもバイト位置ではなく文字の境界で切る。
    let mut editor = Editor::new("日本語の設定");
    assert_eq!(editor.col, 6);
    editor.handle(control('a'), false);
    editor.handle(key(KeyCode::Right), false);
    editor.handle(key(KeyCode::Right), false);
    editor.handle(control('k'), false);
    assert_eq!(editor.text(), "日本");
    editor.insert("の設定", false);
    assert_eq!(editor.col, 5);
    editor.handle(key(KeyCode::Left), false);
    editor.handle(key(KeyCode::Left), false);
    editor.handle(key(KeyCode::Left), false);
    editor.handle(control('u'), false);
    assert_eq!(editor.text(), "の設定");
    assert_eq!(editor.col, 0);
    editor.handle(control('e'), false);
    assert_eq!(editor.col, 3);
    editor.handle(key(KeyCode::Delete), false);
    editor.handle(key(KeyCode::Right), false);
    assert_eq!((editor.text().as_str(), editor.col), ("の設定", 3));
}

#[test]
fn app_preserves_drafts_across_profiles_and_requires_confirmation_to_save_or_quit() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Enter));
    app.handle_key(key(KeyCode::End));
    app.handle_key(key(KeyCode::Enter));
    let Some(Modal::Edit { editor, .. }) = &mut app.modal else {
        panic!()
    };
    editor.insert("custom-model", false);
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.dirty_count(), 1);
    assert!(!fixture.path(".claude/settings.json").exists());
    app.handle_key(key(KeyCode::Char(']')));
    app.handle_key(key(KeyCode::Char('[')));
    assert!(app.config().unwrap().text.contains("custom-model"));
    app.handle_key(key(KeyCode::Char('q')));
    assert!(!app.quit);
    assert!(app.modal.is_some());
    app.handle_key(key(KeyCode::Esc));
    app.handle_key(control('s'));
    assert!(!fixture.path(".claude/settings.json").exists());
    app.handle_key(key(KeyCode::Enter));
    assert!(fixture.path(".claude/settings.json").is_file());
    assert_eq!(app.dirty_count(), 0);
    app.handle_key(key(KeyCode::Char('q')));
    assert!(app.quit);
}

#[test]
fn tui_add_dialog_registers_a_codex_profile() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char('a')));
    app.handle_key(key(KeyCode::Left));
    app.handle_key(key(KeyCode::Tab));
    for letter in "Work".chars() {
        app.handle_key(key(KeyCode::Char(letter)));
    }
    app.handle_key(key(KeyCode::Tab));
    app.handle_key(control('u'));
    // カーソルが先頭にあるため、Ctrl+Kで初期値の ~/ を消す。
    app.handle_key(control('k'));
    for letter in fixture.path("work").to_string_lossy().chars() {
        app.handle_key(key(KeyCode::Char(letter)));
    }
    app.handle_key(control('s'));
    assert!(app.modal.is_none());
    assert_eq!(app.profiles.items[app.selected].name, "Work");
    assert_eq!(app.profiles.items[app.selected].provider, Provider::Codex);
    assert!(!fixture.path("work").exists());
}

#[test]
fn tui_renders_all_dialogs_and_responsive_sizes() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    fixture.write(
        ".claude/settings.json",
        "{\"env\":{\"API_KEY\":\"private-value\"}}",
    );
    // アプリが未作成ファイルを読み込んだ後なので、作成した内容を再読込する。
    app.handle_key(key(KeyCode::Char('r')));
    for (width, height) in [(160, 45), (100, 30), (60, 16), (20, 5)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
        for code in ['?', 'a', '/', 'E'] {
            app.handle_key(key(KeyCode::Char(code)));
            terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
            app.handle_key(key(KeyCode::Esc));
        }
    }
    app.focus = Focus::Settings;
    assert!(matches!(app.documents[0], Loaded::Ready(_)));
}

#[test]
fn settings_and_help_can_be_read_at_the_minimum_terminal_size() {
    // README で最小としている 60 列×16 行でも、選択中の設定が見え、ヘルプを最後まで送れる。
    let fixture = Fixture::new();
    let mut app = fixture.app();
    let settings = screen(&mut app, 60, 16);
    assert!(settings.contains("› model"), "{settings}");
    app.handle_key(key(KeyCode::Char('?')));
    let top = screen(&mut app, 60, 16);
    let mut help = top.clone();
    for _ in 0..5 {
        app.handle_key(key(KeyCode::Down));
        help.push_str(&screen(&mut app, 60, 16));
    }
    for text in ["値のマスクを切替", "Enter / Esc: 閉じる"] {
        assert!(help.contains(text), "{help}");
    }
    // 末尾を越えて送った分は数えず、同じ回数以内で先頭へ戻る。
    for _ in 0..5 {
        app.handle_key(key(KeyCode::Up));
    }
    assert_eq!(screen(&mut app, 60, 16), top);
}

#[test]
fn the_whole_backup_path_is_visible_after_saving() {
    let path = "/home/example/.local/state/ai-config-tui/backups/0123456789abcdef-settings.json-AbCdEf.bak";
    for (width, height) in [(60, 16), (80, 24), (150, 40)] {
        let fixture = Fixture::new();
        let mut app = fixture.app();
        app.status = format!("保存しました · バックアップ: {path}");
        let screen = screen(&mut app, width, height);
        let joined = screen.lines().map(str::trim_end).collect::<String>();
        assert!(joined.contains(path), "{width}x{height}\n{screen}");
        assert!(screen.contains("› model"), "{screen}");
    }
}

#[test]
fn crlf_and_tabs_are_not_shown_as_replacement_characters() {
    // 値の中の改行とタブも、保存差分の行末と字下げも、「�」にせず読める形で見せる。
    let fixture = Fixture::new();
    fixture.write(
        ".codex/config.toml",
        "developer_instructions = \"\"\"\r\none\r\n\ttwo\"\"\"\r\n",
    );
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    app.query = "developer_instructions".into();
    let list = screen(&mut app, 160, 40);
    assert!(list.contains("one     two"), "{list}");
    assert!(!list.contains('�'), "{list}");

    for original in [
        "{\r\n  \"model\": \"a\"\r\n}\r\n",
        "{\n\t\"model\": \"a\"\n}\n",
    ] {
        let fixture = Fixture::new();
        fixture.write(".claude/settings.json", original);
        let mut app = fixture.app();
        let config = app.config_mut().unwrap();
        config.set(&path(&["language"]), "ja", true).unwrap();
        app.handle_key(control('s'));
        let diff = screen(&mut app, 80, 24);
        assert!(diff.contains("+   \"language\": \"ja\""), "{diff}");
        assert!(!diff.contains('�'), "{diff}");
    }
}

fn select_field(app: &mut App, name: &str) {
    app.query.clear();
    let index = app
        .rows()
        .iter()
        .position(|field| field.key() == name && !field.template)
        .unwrap();
    app.table_state.select(Some(index));
    app.handle_key(key(KeyCode::Enter));
}

fn choose(app: &mut App, label: &str) {
    let Some(Modal::Select { options, state, .. }) = &mut app.modal else {
        panic!("expected selection dialog")
    };
    let index = options
        .iter()
        .position(|option| option.label == label)
        .unwrap();
    state.select(Some(index));
    app.handle_key(key(KeyCode::Enter));
}

#[test]
fn setting_names_and_explanations_are_searchable_and_render_without_writing_configs() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    app.query = "会話の自動圧縮".into();
    let field = app
        .rows()
        .into_iter()
        .find(|field| field.key() == "autoCompactEnabled")
        .unwrap();
    assert_eq!(field.label, "会話の自動圧縮");
    assert!(field.description.contains("自動圧縮のしきい値"));
    assert!(field.value.is_none());
    assert!(!app.config().unwrap().dirty());

    app.query = "autoCompactEnabled".into();
    let mut terminal = Terminal::new(TestBackend::new(180, 42)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let mut screen = String::new();
    for row in terminal.backend().buffer().content.chunks(180) {
        let mut column = 0;
        while column < row.len() {
            let symbol = row[column].symbol();
            screen.push_str(symbol);
            column += unicode_width::UnicodeWidthStr::width(symbol).max(1);
        }
        screen.push('\n');
    }
    assert!(screen.contains("autoCompactEnabled"), "{screen}");
    assert!(screen.contains("会話の自動圧縮"), "{screen}");
    assert!(screen.contains("自動圧縮のしきい値"), "{screen}");
    assert!(!screen.contains("公式リファレンスに記載されている設定です。"));

    app.query.clear();
    app.handle_key(key(KeyCode::Char(']')));
    app.query = "コンテキストの上限".into();
    let field = app
        .rows()
        .into_iter()
        .find(|field| field.key() == "model_context_window")
        .unwrap();
    assert_eq!(field.label, "コンテキストの上限");
    assert!(field.description.contains("トークン数"));
    assert!(!app.config().unwrap().dirty());
    assert!(!fixture.path(".claude").exists());
    assert!(!fixture.path(".codex").exists());
}

#[test]
fn dynamic_settings_keep_their_display_names_and_original_paths_when_edited() {
    let fixture = Fixture::new();
    let mut config = fixture.config(
        Provider::Codex,
        "[mcp_servers.work]\ncommand = 'tool-before'\n",
    );
    let field = fields::fields(&config)
        .into_iter()
        .find(|field| field.key() == "mcp_servers.work.command")
        .unwrap();
    assert_eq!(field.label, "MCPの起動コマンド");
    assert!(field.description.contains("標準入出力"));
    config.set(&field.path, "tool-next", true).unwrap();
    assert!(config.text.contains("[mcp_servers.work]"));
    assert!(config.text.contains("tool-next"));
    assert!(!config.text.contains("起動コマンド"));
}

#[test]
fn localized_help_matches_official_keys_and_unknown_children_do_not_borrow_parent_explanations() {
    let text: serde_json::Value =
        serde_json::from_str(include_str!("../data/settings-help.ja.json")).unwrap();
    for (provider, name) in [(Provider::Claude, "claude"), (Provider::Codex, "codex")] {
        for (key, help) in text[name].as_object().unwrap() {
            assert!(
                crate::catalog::entries(provider)
                    .iter()
                    .any(|entry| entry.key == *key),
                "setting help has no official key: {name}.{key}"
            );
            assert!(!help["label"].as_str().unwrap().is_empty());
            assert!(!help["description"].as_str().unwrap().is_empty());
        }
    }
    let (name, description) = crate::catalog::help(Provider::Codex, "tui.futureURL");
    assert_eq!(name, "端末UIの設定 / Future URL");
    assert!(description.is_empty());
    let (name, _) = crate::catalog::help(Provider::Codex, "tui.keymap.agents.archive");
    assert_eq!(name, "キー割り当て / エージェント一覧 / アーカイブ");
}

#[test]
fn documented_aliases_appear_only_when_set_and_keep_their_own_path() {
    // 公式資料が認める別名は、未設定なら一覧に出さない (正規のキーの行で設定する)。
    // ファイルにあれば正規のキーと同じ型・候補で表示し、別名のパスのまま編集する。
    let fixture = Fixture::new();
    let app = fixture.app();
    let rows = app.rows();
    for alias in [
        "permissions.disableAutoMode",
        "additionalMarketplaces",
        "allowedMarketplaces",
    ] {
        assert!(!rows.iter().any(|field| field.key() == alias), "{alias}");
    }
    assert!(rows.iter().any(|field| field.key() == "disableAutoMode"));
    // 関連ページだけにある管理者用の設定は、未設定でも参照表示にする。
    let desktop = rows
        .iter()
        .find(|field| field.key() == "disableSshSavedPasswords")
        .unwrap();
    assert!(desktop.read_only.is_some());
    assert_eq!(desktop.label, "SSHのパスワード保存の禁止");

    fixture.write(
        ".claude/settings.json",
        r#"{"permissions":{"allow":["Read"],"disableAutoMode":"disable"},"additionalMarketplaces":{"team":{"source":{"source":"github","repo":"example/plugins"}}},"allowedMarketplaces":[]}"#,
    );
    let mut app = fixture.app();
    app.focus = Focus::Settings;
    let rows = app.rows();
    let alias = rows
        .iter()
        .find(|field| field.key() == "permissions.disableAutoMode")
        .unwrap();
    assert_eq!(alias.alias_of, Some("disableAutoMode"));
    assert_eq!(alias.choices, vec![serde_json::json!("disable")]);
    assert!(alias.read_only.is_none());
    assert!(alias.description.contains("permissions"));
    let marketplaces = rows
        .iter()
        .find(|field| field.key() == "additionalMarketplaces")
        .unwrap();
    assert!(marketplaces.label.contains("別名"));
    assert!(marketplaces.read_only.is_none());
    // 管理者専用の正規のキーの別名は、別名も参照表示にする。
    let allowed = rows
        .iter()
        .find(|field| field.key() == "allowedMarketplaces")
        .unwrap();
    assert!(allowed.read_only.is_some());

    // 別名を未設定に戻すと別名のキーだけを消し、正規のキーを書き足さない。
    let index = rows
        .iter()
        .position(|field| field.key() == "permissions.disableAutoMode")
        .unwrap();
    app.table_state.select(Some(index));
    app.handle_key(key(KeyCode::Char('d')));
    app.handle_key(key(KeyCode::Char('y')));
    let text = app.config().unwrap().text.clone();
    assert!(!text.contains("disableAutoMode"), "{text}");
    assert!(text.contains("additionalMarketplaces") && text.contains("\"Read\""));
    assert!(
        !app.rows()
            .iter()
            .any(|field| field.key() == "permissions.disableAutoMode")
    );
    assert!(app.config_mut().unwrap().undo());
    assert!(
        app.rows()
            .iter()
            .any(|field| field.key() == "permissions.disableAutoMode")
    );
}

#[test]
fn common_settings_show_the_curated_names_and_descriptions() {
    // よく使う設定 (プリセット) にも、同梱の日本語の説明の名前と説明を表示する。
    // プリセットの固定の文言が優先されると、点検で直した説明が画面に出ない。
    let text: serde_json::Value =
        serde_json::from_str(include_str!("../data/settings-help.ja.json")).unwrap();
    let fixture = Fixture::new();
    for (provider, name, empty) in [
        (Provider::Claude, "claude", "{}\n"),
        (Provider::Codex, "codex", ""),
    ] {
        let config = fixture.config(provider, empty);
        let mut checked = 0;
        for field in fields::fields(&config) {
            let help = &text[name][field.key()];
            if help.is_null() {
                continue;
            }
            assert_eq!(field.label, help["label"].as_str().unwrap(), "{name}");
            assert_eq!(
                field.description,
                help["description"].as_str().unwrap(),
                "{name}: {}",
                field.key()
            );
            checked += 1;
        }
        assert_eq!(
            checked,
            text[name].as_object().unwrap().len() - hidden(provider)
        );
    }
    let config = fixture.config(Provider::Claude, "{}\n");
    let effort = fields::fields(&config)
        .into_iter()
        .find(|field| field.key() == "effortLevel")
        .unwrap();
    assert_eq!(effort.label, "既定の推論レベル");
    assert!(effort.common);
    assert_eq!(effort.suggestions, "low / medium / high / xhigh");
    let config = fixture.config(Provider::Codex, "");
    let approval = fields::fields(&config)
        .into_iter()
        .find(|field| field.key() == "approval_policy")
        .unwrap();
    assert!(approval.description.contains("untrusted"));

    // 未設定の廃止・非推奨の項目と別名は一覧に出ないので、照合の数から除く。
    fn hidden(provider: Provider) -> usize {
        let text: serde_json::Value =
            serde_json::from_str(include_str!("../data/settings-help.ja.json")).unwrap();
        let name = match provider {
            Provider::Claude => "claude",
            Provider::Codex => "codex",
        };
        crate::catalog::entries(provider)
            .iter()
            .filter(|entry| {
                (entry.retired || entry.deprecated || entry.alias_of.is_some())
                    && !text[name][entry.key.as_str()].is_null()
            })
            .count()
    }
}

#[test]
fn official_catalog_includes_unset_settings_scopes_and_models_without_creating_files() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    assert_eq!(
        app.rows().iter().filter(|field| !field.group).count(),
        crate::catalog::entries(Provider::Claude)
            .iter()
            // 廃止・非推奨と別名は、ファイルに値があるときだけ表示する。
            .filter(|entry| !entry.retired && !entry.deprecated && entry.alias_of.is_none())
            .count(),
    );
    for name in [
        "theme",
        "outputStyle",
        "autoUpdatesChannel",
        "sandbox.enabled",
    ] {
        let field = app
            .rows()
            .into_iter()
            .find(|field| field.key() == name)
            .unwrap();
        assert!(field.value.is_none());
        assert!(field.source.starts_with("https://code.claude.com/"));
        assert!(!field.choices.is_empty(), "missing choices for {name}");
    }
    let model = app
        .rows()
        .into_iter()
        .find(|field| field.key() == "model")
        .unwrap();
    assert!(model.choices.contains(&serde_json::json!("opus")));
    assert!(model.choices.contains(&serde_json::json!("sonnet")));
    assert!(model.choices.contains(&serde_json::json!("haiku")));
    let model_settings = app
        .rows()
        .into_iter()
        .find(|field| field.key() == "modelSettings")
        .unwrap();
    assert_eq!(model_settings.kind, crate::fields::Kind::Raw);
    assert!(model_settings.choices.is_empty());
    assert_eq!(
        app.rows()
            .into_iter()
            .find(|field| field.key() == "spinnerVerbs")
            .unwrap()
            .initial,
        "{}"
    );
    app.handle_key(key(KeyCode::Char(']')));
    assert!(app.rows().len() >= 302);
    assert_eq!(
        app.rows()
            .into_iter()
            .find(|field| field.key() == "tui.keymap.<context>.<action>")
            .unwrap()
            .kind,
        crate::fields::Kind::Raw
    );
    for name in [
        "tui.alternate_screen",
        "oss_provider",
        "web_search",
        "sandbox_mode",
    ] {
        let field = app
            .rows()
            .into_iter()
            .find(|field| field.key() == name)
            .unwrap();
        assert!(field.value.is_none());
        assert!(!field.source.is_empty());
        assert!(!field.choices.is_empty());
    }
    assert!(!fixture.path(".claude").exists());
    assert!(!fixture.path(".codex").exists());
    assert_eq!(app.dirty_count(), 0);
}

#[test]
fn settings_are_grouped_parent_first_for_both_providers() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    let rows = app.rows();
    let permissions = rows
        .iter()
        .position(|field| field.key() == "permissions")
        .unwrap();
    assert_eq!(rows[permissions + 1].key(), "permissions.defaultMode");
    assert_eq!(rows[permissions + 2].key(), "permissions.allow");
    assert!(rows[permissions].tree_prefix.is_empty());
    assert!(rows[permissions + 1].tree_prefix.starts_with("├─ "));
    for (index, field) in rows
        .iter()
        .enumerate()
        .filter(|(_, field)| field.path.len() > 1)
    {
        let parent = &field.path[..field.path.len() - 1];
        assert!(rows[..index].iter().any(|row| row.path == parent));
        assert!(!field.tree_prefix.is_empty());
    }
    let sandbox = rows
        .iter()
        .position(|field| field.key() == "sandbox")
        .unwrap();
    let end = rows[sandbox + 1..]
        .iter()
        .position(|field| field.path.len() == 1)
        .map_or(rows.len(), |offset| sandbox + 1 + offset);
    assert!(
        rows[sandbox + 1..end]
            .iter()
            .all(|field| field.path[0] == "sandbox")
    );
    let network = rows
        .iter()
        .position(|field| field.key() == "sandbox.network")
        .unwrap();
    assert!(rows[network + 1].path.starts_with(&rows[network].path));
    assert!(
        rows[network + 1].tree_prefix.chars().count() > rows[network].tree_prefix.chars().count()
    );
    assert_eq!(
        rows.iter().filter(|field| !field.group).count(),
        crate::catalog::entries(Provider::Claude)
            .iter()
            // 廃止・非推奨と別名は、ファイルに値があるときだけ表示する。
            .filter(|entry| !entry.retired && !entry.deprecated && entry.alias_of.is_none())
            .count()
    );

    app.handle_key(key(KeyCode::Char(']')));
    let rows = app.rows();
    for (index, field) in rows
        .iter()
        .enumerate()
        .filter(|(_, field)| field.path.len() > 1)
    {
        let parent = &field.path[..field.path.len() - 1];
        assert!(rows[..index].iter().any(|row| row.path == parent));
        assert!(!field.tree_prefix.is_empty());
    }
    assert!(!fixture.path(".claude").exists());
    assert!(!fixture.path(".codex").exists());
}

#[test]
fn codex_browser_settings_render_as_a_tree_and_edit_the_original_path() {
    for original in [
        None,
        Some(
            "[browser_use]\nallow_history_access = false # keep\nunknown = 7\ncustom_toggle = true # extra\n",
        ),
    ] {
        let fixture = Fixture::new();
        if let Some(original) = original {
            fixture.write(".codex/config.toml", original);
        }
        let mut app = fixture.app();
        app.handle_key(key(KeyCode::Char(']')));
        app.focus = Focus::Settings;
        app.modal = Some(Modal::Search(Editor::new(
            "browser_use.allow_history_access",
        )));
        app.handle_key(key(KeyCode::Enter));
        let rows = app.rows();
        assert_eq!(
            rows.iter().map(|field| field.key()).collect::<Vec<_>>(),
            ["browser_use", "browser_use.allow_history_access"]
        );
        assert!(rows[0].tree_prefix.is_empty());
        assert_eq!(rows[1].tree_prefix, "└─ ");
        assert_eq!(app.table_state.selected(), Some(1));
        assert_eq!(
            app.current_field().unwrap().path,
            path(&["browser_use", "allow_history_access"])
        );
        assert_eq!(rows[1].value.as_deref(), original.map(|_| "false"));

        for (width, height) in [(60, 16), (180, 42)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
            if width == 180 {
                let mut screen = String::new();
                for row in terminal.backend().buffer().content.chunks(width as usize) {
                    let mut column = 0;
                    while column < row.len() {
                        let symbol = row[column].symbol();
                        screen.push_str(symbol);
                        column += unicode_width::UnicodeWidthStr::width(symbol).max(1);
                    }
                    screen.push('\n');
                }
                assert!(screen.contains("└─ allow_history_access"), "{screen}");
                assert!(
                    screen.contains("キー: browser_use.allow_history_access"),
                    "{screen}"
                );
            }
        }
        assert!(!app.config().unwrap().dirty());
        if let Some(original) = original {
            app.handle_key(key(KeyCode::Char(' ')));
            let Parsed::Toml(document) = app.config().unwrap().parsed.as_ref().unwrap() else {
                panic!()
            };
            assert_eq!(
                document["browser_use"]["allow_history_access"].as_bool(),
                Some(true)
            );
            assert_eq!(document["browser_use"]["unknown"].as_integer(), Some(7));
            assert!(app.config().unwrap().text.contains("# keep"));
            app.query.clear();
            let index = app
                .rows()
                .iter()
                .position(|field| field.path == path(&["browser_use", "custom_toggle"]))
                .unwrap();
            app.table_state.select(Some(index));
            assert_eq!(app.current_field().unwrap().value.as_deref(), Some("true"));
            app.handle_key(key(KeyCode::Char(' ')));
            assert_eq!(app.current_field().unwrap().value.as_deref(), Some("false"));
            assert!(app.config().unwrap().text.contains("# extra"));
            app.modal = Some(Modal::Search(Editor::new(
                "browser_use.allow_history_access",
            )));
            app.handle_key(key(KeyCode::Enter));
            assert_eq!(app.current_field().unwrap().value.as_deref(), Some("true"));
            app.handle_key(key(KeyCode::Char(' ')));
            let Parsed::Toml(document) = app.config().unwrap().parsed.as_ref().unwrap() else {
                panic!()
            };
            assert_eq!(
                document["browser_use"]["allow_history_access"].as_bool(),
                Some(false)
            );
            assert_eq!(document["browser_use"]["unknown"].as_integer(), Some(7));
            assert!(app.config().unwrap().text.contains("# keep"));
            assert_eq!(
                fs::read_to_string(fixture.path(".codex/config.toml")).unwrap(),
                original
            );
        } else {
            assert!(!fixture.path(".codex").exists());
        }
    }
}

#[test]
fn codex_hierarchy_keeps_quoted_names_whole_and_uses_codex_group_labels() {
    let fixture = Fixture::new();
    fixture.write(".codex/config.toml", "[model_providers.\"work.api\"]\nbase_url = 'https://example.com/old'\n[mcp_servers.\"work.server\".oauth]\nclient_id = 'sample-client'\n");
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    app.focus = Focus::Settings;
    let rows = app.rows();
    let group = rows
        .iter()
        .find(|field| field.path == path(&["mcp_servers", "work.server"]))
        .unwrap();
    assert!(group.group);
    assert!(group.label.starts_with("MCPサーバー"));
    assert!(group.disabled_reason().is_some());
    assert!(
        !rows
            .iter()
            .any(|field| field.path == path(&["model_providers", "work"]))
    );
    let index = rows
        .iter()
        .position(|field| field.path == path(&["model_providers", "work.api", "base_url"]))
        .unwrap();
    assert!(!rows[index].tree_prefix.is_empty());
    app.table_state.select(Some(index));
    app.handle_key(key(KeyCode::Enter));
    let Some(Modal::Edit {
        editor,
        path: Some(selected),
        ..
    }) = &mut app.modal
    else {
        panic!()
    };
    assert_eq!(
        selected,
        &path(&["model_providers", "work.api", "base_url"])
    );
    *editor = Editor::new("https://example.com/next");
    app.handle_key(control('s'));
    let Parsed::Toml(document) = app.config().unwrap().parsed.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(
        document["model_providers"]["work.api"]["base_url"].as_str(),
        Some("https://example.com/next")
    );
    assert_eq!(
        document["mcp_servers"]["work.server"]["oauth"]["client_id"].as_str(),
        Some("sample-client")
    );
    assert!(document["model_providers"].get("work").is_none());
}

#[test]
fn concrete_tables_show_and_find_the_name_and_description_of_their_template() {
    // 名前付きの表の途中の階層 (permissions.work.network.mitm など) はカタログに行がなく、
    // 表示用のグループになる。確かめて登録した名称と説明は、任意名のテンプレートから引く。
    let help: serde_json::Value =
        serde_json::from_str(include_str!("../data/settings-help.ja.json")).unwrap();
    let fixture = Fixture::new();
    fixture.write(
        ".codex/config.toml",
        "[permissions.work.network.mitm.hooks.\"api.example\"]\nhost = 'api.example.com'\n[model_providers.\"work.api\".aws]\nprofile = 'example'\n",
    );
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    app.focus = Focus::Settings;
    let mitm = path(&["permissions", "work", "network", "mitm"]);
    let text = &help["codex"]["permissions.<name>.network.mitm"];
    let rows = app.rows();
    for (actual, template) in [
        (mitm.clone(), "permissions.<name>.network.mitm"),
        (
            path(&["model_providers", "work.api"]),
            "model_providers.<id>",
        ),
    ] {
        let group = rows.iter().find(|field| field.path == actual).unwrap();
        assert!(group.group && !group.template, "{template}");
        assert!(group.value.is_none() && group.disabled_reason().is_some());
        assert_eq!(group.label, help["codex"][template]["label"]);
        assert_eq!(group.description, help["codex"][template]["description"]);
    }
    // 名称を登録していない階層は、ほかの項目の説明を借りずに具体名で見分ける。
    let unnamed = rows
        .iter()
        .find(|field| field.path == path(&["model_providers", "work.api", "aws"]))
        .unwrap();
    assert!(unnamed.group && unnamed.label.contains("Work.api"));
    assert!(!help["codex"]["model_providers.<id>.aws"].is_object());

    // 名称で検索すると、テンプレートだけでなく具体名の表も子と一緒に残る。
    app.query = text["label"].as_str().unwrap().into();
    let rows = app.rows();
    let index = rows.iter().position(|field| field.path == mitm).unwrap();
    assert!(rows.iter().any(|field| {
        field.path[..field.path.len() - 1]
            == path(&[
                "permissions",
                "work",
                "network",
                "mitm",
                "hooks",
                "api.example",
            ])
            && field.value.as_deref() == Some("api.example.com")
    }));
    assert!(rows.iter().all(|field| field.path[0] == "permissions"));

    // 説明欄には、設定の説明と一緒に、編集できない理由も示す。
    app.table_state.select(Some(index));
    let mut terminal = Terminal::new(TestBackend::new(220, 60)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let screen = screen_text(&terminal);
    assert!(
        screen.contains("階層: permissions.work.network.mitm"),
        "{screen}"
    );
    assert!(screen.contains("プロキシが要求の中身を調べ"), "{screen}");
    assert!(screen.contains("子項目を選択して編集"), "{screen}");
    for code in [KeyCode::Enter, KeyCode::Char(' '), KeyCode::Char('d')] {
        app.handle_key(key(code));
        assert!(app.modal.is_none(), "{code:?}");
    }
    assert!(!app.config().unwrap().dirty());
}

#[test]
fn hierarchy_search_keeps_ancestors_selects_the_match_and_renders_the_full_key() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    app.focus = Focus::Settings;
    app.modal = Some(Modal::Search(Editor::new("接続許可ドメイン")));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(
        app.current_field().unwrap().key(),
        "sandbox.network.allowedDomains"
    );
    let keys = app
        .rows()
        .iter()
        .map(|field| field.key())
        .collect::<Vec<_>>();
    assert_eq!(
        keys,
        [
            "sandbox",
            "sandbox.network",
            "sandbox.network.allowedDomains"
        ]
    );
    assert_eq!(app.table_state.selected(), Some(2));
    for (width, height) in [(60, 16), (180, 42)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
        if width == 180 {
            let mut screen = String::new();
            for row in terminal.backend().buffer().content.chunks(width as usize) {
                let mut column = 0;
                while column < row.len() {
                    let symbol = row[column].symbol();
                    screen.push_str(symbol);
                    column += unicode_width::UnicodeWidthStr::width(symbol).max(1);
                }
                screen.push('\n');
            }
            assert!(screen.contains("└─ allowedDomains"), "{screen}");
            assert!(
                screen.contains("キー: sandbox.network.allowedDomains"),
                "{screen}"
            );
        }
    }
    app.handle_key(key(KeyCode::Enter));
    let Some(Modal::Edit {
        path: Some(path), ..
    }) = &app.modal
    else {
        panic!()
    };
    assert_eq!(path, &["sandbox", "network", "allowedDomains"]);
    assert!(!app.config().unwrap().dirty());
}

#[test]
fn hierarchy_search_matches_parent_names_and_handles_no_results() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    app.focus = Focus::Settings;
    let rows = app.rows();
    let parent = rows
        .iter()
        .find(|field| field.key() == "sandbox.network")
        .unwrap();
    app.modal = Some(Modal::Search(Editor::new(&parent.label)));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.current_field().unwrap().key(), "sandbox.network");
    assert!(
        app.rows()
            .iter()
            .any(|field| field.key() == "sandbox.network.allowUnixSockets")
    );
    assert!(
        app.rows()
            .iter()
            .any(|field| field.key() == "sandbox.network.allowedDomains")
    );
    app.modal = Some(Modal::Search(Editor::new("no-such-setting-example-001")));
    app.handle_key(key(KeyCode::Enter));
    assert!(app.rows().is_empty());
    assert!(app.current_field().is_none());
    app.handle_key(key(KeyCode::Enter));
    assert!(app.modal.is_none());
    assert!(!app.config().unwrap().dirty());
}

#[test]
fn virtual_parent_groups_cannot_be_edited_toggled_or_reset() {
    let fixture = Fixture::new();
    fixture.write(
        ".claude/settings.json",
        r#"{"remote":{"defaultEnvironmentId":"example"}}"#,
    );
    let mut app = fixture.app();
    app.focus = Focus::Settings;
    let original = app.config().unwrap().text.clone();
    let index = app
        .rows()
        .iter()
        .position(|field| field.path == path(&["remote"]))
        .unwrap();
    app.table_state.select(Some(index));
    let field = app.current_field().unwrap();
    assert!(field.group);
    assert!(field.value.is_none());
    assert!(field.disabled_reason().is_some());
    for code in [KeyCode::Enter, KeyCode::Char(' '), KeyCode::Char('d')] {
        app.handle_key(key(code));
        assert!(app.modal.is_none());
        assert_eq!(app.config().unwrap().text, original);
        assert!(!app.config().unwrap().dirty());
    }
}

#[test]
fn hierarchy_preserves_literal_dots_and_edits_the_selected_path() {
    let fixture = Fixture::new();
    fixture.write(
        ".claude/settings.json",
        r#"{"permissions.allow":"literal","permissions":{"allow":["Read(*)"]}}"#,
    );
    let mut app = fixture.app();
    app.focus = Focus::Settings;
    let rows = app.rows();
    let literal = rows
        .iter()
        .position(|field| field.path == path(&["permissions.allow"]))
        .unwrap();
    let nested = rows
        .iter()
        .position(|field| field.path == path(&["permissions", "allow"]))
        .unwrap();
    assert!(rows[literal].tree_prefix.is_empty());
    assert!(!rows[nested].tree_prefix.is_empty());
    assert!(!rows[literal].group);
    app.table_state.select(Some(literal));
    app.handle_key(key(KeyCode::Enter));
    let Some(Modal::Edit {
        editor,
        path: Some(selected),
        ..
    }) = &mut app.modal
    else {
        panic!()
    };
    assert_eq!(selected, &path(&["permissions.allow"]));
    *editor = Editor::new("updated");
    app.handle_key(control('s'));
    let result: serde_json::Value = serde_json::from_str(&app.config().unwrap().text).unwrap();
    assert_eq!(result["permissions.allow"], "updated");
    assert_eq!(
        result["permissions"]["allow"],
        serde_json::json!(["Read(*)"])
    );
}

#[test]
fn retired_settings_are_hidden_unless_the_key_is_present() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    assert!(app.rows().iter().all(|field| !field.retired));
    assert!(
        !app.rows()
            .iter()
            .any(|field| field.key() == "keybindingFlavor")
    );
    assert!(
        !app.rows()
            .iter()
            .any(|field| field.key() == "includeCoAuthoredBy")
    );
    assert!(
        !app.rows()
            .iter()
            .any(|field| field.key() == "disableArtifact")
    );
    app.handle_key(key(KeyCode::Char(']')));
    assert!(app.rows().iter().all(|field| !field.retired));
    assert!(!app.rows().iter().any(|field| field.key() == "personality"));
    for value in [
        serde_json::json!(false),
        serde_json::json!(null),
        serde_json::json!(""),
        serde_json::json!([]),
        serde_json::json!({}),
        serde_json::json!(0),
    ] {
        let original = serde_json::json!({"keybindingFlavor": value}).to_string();
        let config = fixture.config(Provider::Claude, &original);
        let field = fields::fields(&config)
            .into_iter()
            .find(|field| field.key() == "keybindingFlavor")
            .unwrap();
        assert!(field.retired);
        assert!(field.value.is_some());
        assert_eq!(config.text, original);
        assert!(!config.dirty());
    }
}

#[test]
fn configured_retired_settings_precede_active_settings_and_keep_full_paths() {
    let fixture = Fixture::new();
    fixture.write(".claude/settings.json", r#"{"model":"opus","keybindingFlavor":"readline","permissionExplainerEnabled":false,"teammateDefaultModel":null,"taskOutputMaxChars":0}"#);
    // profile は公式の設定表の外 (関連ページと公開版のソース) で廃止を確かめた項目。
    fixture.write(".codex/config.toml", "model = 'sample-model'\nprofile = 'work'\n[features]\npersonality = false\n[features.guardianv2]\nasync_classifier_mode = 'conversations'\nthread_context = false\n[features.multi_agent_v2]\nusage_hint_enabled = false\n");
    let mut app = fixture.app();
    for expected in [4, 5] {
        let rows = app.rows();
        assert!(
            rows[..expected]
                .iter()
                .all(|field| field.retired && field.value.is_some())
        );
        assert!(rows[expected..].iter().all(|field| !field.retired));
        assert_eq!(rows[expected].key(), "model");
        assert!(app.current_field().unwrap().retired);
        assert!(!app.config().unwrap().dirty());
        if expected == 4 {
            app.handle_key(key(KeyCode::Char(']')));
        }
    }
    app.modal = Some(Modal::Search(Editor::new("async_classifier_mode")));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.rows().len(), 1);
    let field = app.current_field().unwrap();
    assert_eq!(
        field.path,
        path(&["features", "guardianv2", "async_classifier_mode"])
    );
    assert!(field.retired);
    assert!(field.tree_prefix.is_empty());
}

#[test]
fn workspace_root_permissions_use_quoted_template_choices_and_save_one_value() {
    let fixture = Fixture::new();
    let original =
        "[permissions.work.filesystem.\":workspace_roots\"]\n\"docs/**\" = \"read\" # 読むだけ\n";
    let file = fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    // 引用された部品 (:workspace_roots) を1つの名前のままテンプレートと照合する。
    select_field(
        &mut app,
        "permissions.work.filesystem.\":workspace_roots\".\"docs/**\"",
    );
    let Some(Modal::Select { options, .. }) = &app.modal else {
        panic!("候補の選択画面が開いていません");
    };
    let labels = options
        .iter()
        .map(|option| option.label.as_str())
        .collect::<Vec<_>>();
    assert!(
        ["read", "write", "deny"]
            .iter()
            .all(|value| labels.contains(value)),
        "{labels:?}"
    );
    let write = options
        .iter()
        .find(|option| option.label == "write")
        .unwrap();
    assert!(write.help.description.contains("ワークスペースルート"));
    assert!(
        write
            .help
            .source
            .starts_with("https://learn.chatgpt.com/docs/permissions")
    );
    choose(&mut app, "write");
    app.config_mut().unwrap().save().unwrap();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        original.replace("\"read\"", "\"write\"")
    );
}

#[test]
fn confirmed_statuses_show_reason_and_source_and_retired_values_can_be_removed() {
    let fixture = Fixture::new();
    fixture.write(
        ".claude/settings.json",
        r#"{"subagentStatusLine":{"type":"command","command":"status"}}"#,
    );
    let original =
        "profile = 'work'\n[features]\ncodex_hooks = true\nincremental_tools_legacy_gcp = true\n";
    let file = fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.focus = Focus::Settings;
    let mut terminal = Terminal::new(TestBackend::new(200, 50)).unwrap();
    // 設定リファレンスに無く、一度の廃止から戻った設定は、非推奨として理由と出典を示す。
    // 今の版で動くので、編集は止めない。
    let index = app
        .rows()
        .iter()
        .position(|field| field.key() == "subagentStatusLine")
        .unwrap();
    app.table_state.select(Some(index));
    let field = app.current_field().unwrap();
    assert!(field.deprecated && !field.retired);
    assert!(field.disabled_reason().is_none());
    assert!(field.status_reason.unwrap().contains("2.1.326"));
    assert!(field.source.contains("claude-agent-sdk"));
    assert_eq!(field.status_source, Some(field.source));
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let screen = screen_text(&terminal);
    assert!(screen.contains("状態の出典"), "{screen}");
    assert!(screen.contains("2.1.326"), "{screen}");
    assert_eq!(screen.matches("registry.npmjs.org").count(), 1);

    app.handle_key(key(KeyCode::Char(']')));
    app.focus = Focus::Settings;
    let rows = app.rows();
    // 資料から消えた設定も、公式の変更履歴で確かめた廃止として理由と出典を示す。
    let index = rows
        .iter()
        .position(|field| field.key() == "features.incremental_tools_legacy_gcp")
        .unwrap();
    assert!(rows[index].retired);
    assert!(rows[index].status_reason.unwrap().contains("0.180.0"));
    app.table_state.select(Some(index));
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let screen = screen_text(&terminal);
    assert!(screen.contains("状態の出典"), "{screen}");
    assert!(screen.contains("0.180.0"), "{screen}");
    let hooks = rows
        .iter()
        .find(|field| field.key() == "features.codex_hooks")
        .unwrap();
    assert!(hooks.deprecated);
    assert!(hooks.status_reason.unwrap().contains("features.hooks"));
    // 起動エラーになる廃止の設定は編集できないが、dで削除はできる。
    let index = rows
        .iter()
        .position(|field| field.key() == "profile")
        .unwrap();
    assert!(rows[index].retired);
    assert!(rows[index].disabled_reason().is_some());
    app.table_state.select(Some(index));
    app.handle_key(key(KeyCode::Char('d')));
    app.handle_key(key(KeyCode::Char('y')));
    app.config_mut().unwrap().save().unwrap();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        original.replace("profile = 'work'\n", "")
    );
    assert!(!app.rows().iter().any(|field| field.key() == "profile"));
}

#[test]
fn retired_tables_hide_children_and_keep_existing_values_removable() {
    let fixture = Fixture::new();
    let parent = "features.apps_mcp_path_override";
    let empty = fixture.config(Provider::Codex, "");
    assert!(
        fields::fields(&empty)
            .iter()
            .all(|field| !field.key().starts_with(parent))
    );

    let original = format!("[{parent}]\nenabled = false\npath = 'old'\n");
    fixture.write(".codex/config.toml", &original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    app.focus = Focus::Settings;
    app.query = parent.to_owned();
    let rows = app.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key(), parent);
    assert!(rows[0].retired && rows[0].disabled_reason().is_some());
    app.table_state.select(Some(0));
    app.handle_key(key(KeyCode::Char('d')));
    app.handle_key(key(KeyCode::Char('y')));
    assert!(app.rows().is_empty());
    app.handle_key(key(KeyCode::Char('u')));
    assert_eq!(app.config().unwrap().text, original);
}

#[test]
fn retired_rows_and_detail_keys_are_red_even_when_selected() {
    let fixture = Fixture::new();
    fixture.write(
        ".claude/settings.json",
        r#"{"keybindingFlavor":"readline"}"#,
    );
    let mut app = fixture.app();
    app.focus = Focus::Settings;
    let mut terminal = Terminal::new(TestBackend::new(180, 42)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let expected = ratatui::style::Color::Rgb(248, 134, 141);
    let text = "keybindingFlavor";
    let mut matches = 0;
    for row in terminal.backend().buffer().content.chunks(180) {
        for cells in row.windows(text.len()) {
            if cells.iter().map(|cell| cell.symbol()).collect::<String>() == text {
                assert!(cells.iter().all(|cell| cell.fg == expected));
                if matches == 0 {
                    let value = row
                        .windows("readline".len())
                        .find(|cells| {
                            cells.iter().map(|cell| cell.symbol()).collect::<String>() == "readline"
                        })
                        .unwrap();
                    assert!(value.iter().all(|cell| cell.fg == expected));
                }
                matches += 1;
            }
        }
    }
    assert!(
        matches >= 2,
        "the setting key must be red in both the table and detail"
    );
}

#[test]
fn deprecated_settings_are_hidden_unless_present_and_preserve_falsy_values() {
    let fixture = Fixture::new();
    let app = fixture.app();
    assert!(
        app.rows()
            .iter()
            .all(|field| field.warning_label().is_none())
    );
    for value in [
        serde_json::json!(false),
        serde_json::json!(null),
        serde_json::json!(""),
        serde_json::json!([]),
    ] {
        let original = serde_json::json!({"includeCoAuthoredBy":value}).to_string();
        let config = fixture.config(Provider::Claude, &original);
        let field = fields::fields(&config)
            .into_iter()
            .find(|field| field.key() == "includeCoAuthoredBy")
            .unwrap();
        assert!(field.deprecated && !field.retired);
        assert_eq!(field.warning_label(), Some("非推奨"));
        assert!(field.value.is_some());
        assert_eq!(config.text, original);
        assert!(!config.dirty());
    }
}

#[test]
fn deprecated_settings_follow_retired_settings_and_render_in_orange() {
    let fixture = Fixture::new();
    fixture.write(".claude/settings.json", r#"{"model":"opus","keybindingFlavor":"readline","voiceEnabled":false,"includeCoAuthoredBy":false,"disableArtifact":true}"#);
    fixture.write(
        ".codex/config.toml",
        "web_search = 'live'\n[features]\nweb_search = false\n",
    );
    let mut app = fixture.app();
    let rows = app.rows();
    assert!(rows[0].retired);
    assert!(
        rows[1..4]
            .iter()
            .all(|field| field.deprecated && !field.retired)
    );
    assert!(
        rows[4..]
            .iter()
            .all(|field| field.warning_label().is_none())
    );
    assert_eq!(rows[4].key(), "model");
    assert!(rows[..4].iter().all(|field| field.tree_prefix.is_empty()));
    assert!(!app.config().unwrap().dirty());

    // 項目の描画色を確かめる際、検索タイトルにキーが出ないようにする。
    app.query = rows
        .iter()
        .find(|field| field.key() == "includeCoAuthoredBy")
        .unwrap()
        .label
        .clone();
    app.table_state.select(Some(0));
    app.focus = Focus::Settings;
    let mut terminal = Terminal::new(TestBackend::new(180, 42)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let orange = ratatui::style::Color::Rgb(255, 165, 0);
    let text = "includeCoAuthoredBy";
    let mut matches = 0;
    for row in terminal.backend().buffer().content.chunks(180) {
        for cells in row.windows(text.len()) {
            if cells.iter().map(|cell| cell.symbol()).collect::<String>() == text {
                assert!(cells.iter().all(|cell| cell.fg == orange));
                if matches == 0 {
                    let value = row
                        .windows("false".len())
                        .find(|cells| {
                            cells.iter().map(|cell| cell.symbol()).collect::<String>() == "false"
                        })
                        .unwrap();
                    assert!(value.iter().all(|cell| cell.fg == orange));
                }
                matches += 1;
            }
        }
    }
    assert!(matches >= 2, "table and detail must both use orange");

    app.handle_key(key(KeyCode::Char(']')));
    assert_eq!(app.current_field().unwrap().key(), "features.web_search");
    assert!(app.current_field().unwrap().deprecated);
    assert_eq!(app.current_field().unwrap().value.as_deref(), Some("false"));
    assert!(
        app.rows()
            .iter()
            .any(|field| field.key() == "web_search" && !field.deprecated)
    );
    assert!(!app.config().unwrap().dirty());
}

#[test]
fn deprecated_settings_remain_editable_and_reset_and_undo_update_visibility() {
    let fixture = Fixture::new();
    let original = r#"{"includeCoAuthoredBy":false}"#;
    let file = fixture.write(".claude/settings.json", original);
    let mut app = fixture.app();
    select_field(&mut app, "includeCoAuthoredBy");
    choose(&mut app, "true");
    assert!(app.current_field().unwrap().deprecated);
    assert_eq!(app.current_field().unwrap().value.as_deref(), Some("true"));
    app.handle_key(key(KeyCode::Char('u')));
    assert_eq!(app.current_field().unwrap().value.as_deref(), Some("false"));
    app.focus = Focus::Settings;
    app.query = "includeCoAuthoredBy".into();
    app.handle_key(key(KeyCode::Char('d')));
    app.handle_key(key(KeyCode::Enter));
    assert!(app.rows().is_empty());
    app.handle_key(key(KeyCode::Char('u')));
    assert_eq!(app.rows().len(), 1);
    assert!(app.current_field().unwrap().deprecated);
    assert!(!app.config().unwrap().dirty());
    assert_eq!(fs::read_to_string(file).unwrap(), original);
}

#[test]
fn resetting_a_retired_setting_hides_it_and_undo_restores_it() {
    let fixture = Fixture::new();
    let original = r#"{"keybindingFlavor":"readline","model":"opus"}"#;
    let file = fixture.write(".claude/settings.json", original);
    let mut app = fixture.app();
    app.focus = Focus::Settings;
    app.query = "keybindingFlavor".into();
    app.handle_key(key(KeyCode::Char('d')));
    assert!(matches!(app.modal, Some(Modal::Confirm { .. })));
    app.handle_key(key(KeyCode::Enter));
    assert!(app.rows().is_empty());
    assert!(app.config().unwrap().dirty());
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    app.handle_key(key(KeyCode::Char('u')));
    assert_eq!(app.rows().len(), 1);
    assert!(app.current_field().unwrap().retired);
    assert!(!app.config().unwrap().dirty());
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
}

#[test]
fn model_picker_stages_an_alias_and_cancel_preserves_the_existing_value() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    select_field(&mut app, "model");
    choose(&mut app, "opus");
    assert!(app.config().unwrap().text.contains("\"model\": \"opus\""));
    assert!(!fixture.path(".claude/settings.json").exists());
    select_field(&mut app, "model");
    let Some(Modal::Select { options, state, .. }) = &app.modal else {
        panic!()
    };
    assert_eq!(options[state.selected().unwrap()].label, "opus");
    app.handle_key(key(KeyCode::Down));
    app.handle_key(key(KeyCode::Esc));
    assert!(app.config().unwrap().text.contains("\"model\": \"opus\""));
    select_field(&mut app, "model");
    choose(&mut app, "未設定（このキーを削除）");
    assert!(!app.config().unwrap().text.contains("model"));
}

#[test]
fn selecting_booleans_writes_boolean_values_and_unset_does_not_write_a_default() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    select_field(&mut app, "alwaysThinkingEnabled");
    choose(&mut app, "false");
    let Parsed::Json(document) = app.config().unwrap().parsed.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(document["alwaysThinkingEnabled"], false);
    select_field(&mut app, "alwaysThinkingEnabled");
    choose(&mut app, "未設定（このキーを削除）");
    assert_eq!(app.dirty_count(), 0);
    assert!(!fixture.path(".claude/settings.json").exists());
}

#[test]
fn unknown_current_toml_union_value_is_preserved_byte_for_byte() {
    let fixture = Fixture::new();
    let original = "[tui]\nnotifications = ['agent-turn-complete'] # preserve quote and comment\n";
    fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    select_field(&mut app, "tui.notifications");
    let Some(Modal::Select { options, state, .. }) = &app.modal else {
        panic!()
    };
    assert!(
        options[state.selected().unwrap()]
            .label
            .contains("現在の値")
    );
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.config().unwrap().text, original);
    assert_eq!(app.dirty_count(), 0);
    select_field(&mut app, "tui.notifications");
    choose(&mut app, "false");
    let Parsed::Toml(document) = app.config().unwrap().parsed.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(document["tui"]["notifications"].as_bool(), Some(false));
}

#[test]
fn existing_named_entries_inherit_their_template_choices_and_sources() {
    let fixture = Fixture::new();
    let config = fixture.config(Provider::Codex, "[projects.\"/tmp/work.space\"]\ntrust_level = 'trusted'\n[model_providers.custom]\nbase_url = 'https://example.com/api'\n");
    let rows = fields::fields(&config);
    let concrete = rows
        .iter()
        .find(|field| field.path == path(&["projects", "/tmp/work.space", "trust_level"]))
        .unwrap();
    assert!(!concrete.template);
    assert!(concrete.disabled_reason().is_none());
    assert!(!concrete.source.is_empty());
    assert!(concrete.choices.contains(&serde_json::json!("trusted")));
    assert!(concrete.choices.contains(&serde_json::json!("untrusted")));
    let provider = rows
        .iter()
        .find(|field| field.key() == "model_provider")
        .unwrap();
    assert!(provider.choices.contains(&serde_json::json!("custom")));
}

#[test]
fn settings_under_two_dynamic_names_are_typed_masked_and_saved_in_place() {
    // 権限プロファイル名と操作名の 2 つが任意名のキー。ドットを含む名前は 1 つの部品のまま
    // 扱い、テンプレートの型・名称を使う。秘密情報らしいキーは値が環境変数名でも隠す。
    let fixture = Fixture::new();
    let original = r#"[permissions.work.filesystem]
glob_scan_max_depth = 3
"/tmp/demo" = "read"

[permissions.work.network.mitm.actions."sign.aws".aws_sigv4]
port = 8443 # 宛先
region = "example-region"
secret_access_key = { env_var = "DEMO_VARIABLE" }

[[permissions.work.network.mitm.actions."add.header".inject_request_headers]]
name = "x-demo"
secret_env_var = "DEMO_VARIABLE"
"#;
    fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    app.focus = Focus::Settings;
    let actions = path(&["permissions", "work", "network", "mitm", "actions"]);
    let named = |rest: &[&str]| [actions.clone(), path(rest)].concat();
    let rows = app.rows();
    let field = |path: &[String]| rows.iter().find(|field| field.path == path).unwrap();

    let port = field(&named(&["sign.aws", "aws_sigv4", "port"]));
    assert_eq!(port.label, "署名し直す宛先のポート");
    assert_eq!(port.value.as_deref(), Some("8443"));
    assert!(!port.sensitive && !port.template && port.disabled_reason().is_none());
    assert!(!field(&named(&["sign.aws", "aws_sigv4", "region"])).sensitive);
    for rest in [
        &["sign.aws", "aws_sigv4", "secret_access_key", "env_var"][..],
        // テーブルの配列は 1 行にまとまるので、要素のキー名で隠す。
        &["add.header", "inject_request_headers"],
    ] {
        let secret = field(&named(rest));
        assert!(secret.sensitive, "{rest:?}");
        assert!(secret.value.as_deref().unwrap().contains("DEMO_VARIABLE"));
    }
    // 同じ深さの任意のパスより、名前の決まった設定の定義を優先する。
    let depth = field(&path(&[
        "permissions",
        "work",
        "filesystem",
        "glob_scan_max_depth",
    ]));
    assert!(depth.choices.is_empty());
    let access = field(&path(&["permissions", "work", "filesystem", "/tmp/demo"]));
    assert!(access.choices.contains(&serde_json::json!("read")));

    let mut terminal = Terminal::new(TestBackend::new(220, 60)).unwrap();
    for (index, row) in rows.iter().enumerate() {
        if row.path[0] != "permissions" || row.template {
            continue;
        }
        app.table_state.select(Some(index));
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
        assert!(!screen_text(&terminal).contains("DEMO_VARIABLE"));
    }

    let config = app.config_mut().unwrap();
    config
        .set(&named(&["sign.aws", "aws_sigv4", "port"]), "443", false)
        .unwrap();
    config.save().unwrap();
    assert_eq!(
        fs::read_to_string(fixture.path(".codex/config.toml")).unwrap(),
        original.replace("8443", "443")
    );
}

#[test]
fn managed_only_settings_cannot_be_written_by_the_picker_or_space_shortcut() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    select_field(&mut app, "allowManagedHooksOnly");
    assert!(app.modal.is_none());
    assert!(app.is_error);
    app.handle_key(key(KeyCode::Char(' ')));
    assert_eq!(app.dirty_count(), 0);
    assert!(app.status.contains("管理者"));
}

#[test]
fn model_picker_can_enter_a_provider_specific_id() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    select_field(&mut app, "model");
    choose(&mut app, "任意の値を入力…");
    let Some(Modal::Edit { editor, .. }) = &mut app.modal else {
        panic!()
    };
    editor.insert("custom-provider-model", false);
    app.handle_key(key(KeyCode::Enter));
    select_field(&mut app, "model");
    app.handle_key(key(KeyCode::Enter));
    assert!(app.config().unwrap().text.contains("custom-provider-model"));
}

#[test]
fn selection_dialog_renders_and_scrolls_at_the_minimum_terminal_size() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    select_field(&mut app, "model");
    let mut terminal = Terminal::new(TestBackend::new(60, 16)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    app.handle_key(key(KeyCode::End));
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut content = String::new();
    for row in buffer.content.chunks(60) {
        let mut column = 0;
        while column < row.len() {
            let symbol = row[column].symbol();
            content.push_str(symbol);
            column += unicode_width::UnicodeWidthStr::width(symbol).max(1);
        }
        content.push('\n');
    }
    assert!(content.contains("任意の値を入力"), "{content}");
    app.handle_key(key(KeyCode::Enter));
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
}

#[test]
fn provider_detection_uses_config_files_then_directory_names() {
    let fixture = Fixture::new();
    fixture.write("work/config.toml", "model = 'custom'\n");
    assert_eq!(
        Provider::detect(&fixture.path("work")).unwrap(),
        Some(Provider::Codex)
    );
    fixture.write("home/settings.json", "{}");
    assert_eq!(
        Provider::detect(&fixture.path("home")).unwrap(),
        Some(Provider::Claude)
    );
    assert_eq!(
        Provider::detect(&fixture.path(".codex-work")).unwrap(),
        Some(Provider::Codex)
    );
    assert_eq!(
        Provider::detect(&fixture.path(".claude-home")).unwrap(),
        Some(Provider::Claude)
    );
    assert_eq!(Provider::detect(&fixture.path("unknown")).unwrap(), None);
    assert_eq!(Provider::detect(&fixture.path(".codexish")).unwrap(), None);
    fixture.write(".claude-other/config.toml", "");
    assert_eq!(
        Provider::detect(&fixture.path(".claude-other")).unwrap(),
        Some(Provider::Codex)
    );
    fixture.write(".codex-mixed/settings.json", "{}");
    fixture.write(".codex-mixed/config.toml", "");
    assert_eq!(
        Provider::detect(&fixture.path(".codex-mixed")).unwrap(),
        None
    );
    assert!(Provider::resolve(None, &fixture.path(".codex-mixed")).is_err());
    assert_eq!(
        Provider::resolve(Some(Provider::Claude), &fixture.path("work")).unwrap(),
        Provider::Claude
    );
}

#[test]
fn add_dialog_auto_detects_codex_without_changing_the_type_control() {
    let fixture = Fixture::new();
    fixture.write("work/config.toml", "model = 'custom'\n");
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char('a')));
    let Some(Modal::Add {
        provider,
        name,
        directory,
        ..
    }) = &mut app.modal
    else {
        panic!()
    };
    assert!(provider.is_none());
    *name = Editor::new("Work");
    *directory = Editor::new(fixture.path("work").to_str().unwrap());
    app.handle_key(control('s'));
    assert!(app.modal.is_none());
    let profile = &app.profiles.items[app.selected];
    assert_eq!(profile.provider, Provider::Codex);
    assert_eq!(profile.path(), fixture.path("work/config.toml"));
    assert_eq!(app.config().unwrap().provider, Provider::Codex);
    assert!(app.rows().iter().any(|field| field.key() == "sandbox_mode"));
    assert!(!fixture.path("work/settings.json").exists());
    let loaded = Profiles::load(
        fixture.path("registry/profiles.toml"),
        fixture.directory.path(),
    )
    .unwrap();
    assert_eq!(loaded.items[2].provider, Provider::Codex);
}

#[test]
fn add_dialog_refuses_unknown_auto_types_and_respects_manual_selection() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char('a')));
    let Some(Modal::Add {
        name, directory, ..
    }) = &mut app.modal
    else {
        panic!()
    };
    *name = Editor::new("Work");
    *directory = Editor::new(fixture.path("work").to_str().unwrap());
    app.handle_key(control('s'));
    assert_eq!(app.profiles.items.len(), 2);
    assert!(!fixture.path("registry/profiles.toml").exists());
    let Some(Modal::Add { provider, .. }) = &mut app.modal else {
        panic!()
    };
    *provider = Some(Provider::Codex);
    app.handle_key(control('s'));
    assert!(app.modal.is_none());
    assert_eq!(app.profiles.items[app.selected].provider, Provider::Codex);
}

#[test]
fn changing_a_stored_provider_preserves_settings_and_creates_a_registry_backup() {
    let fixture = Fixture::new();
    fixture.write("work/config.toml", "model = 'custom'\n");
    let mut profiles = fixture.profiles();
    profiles
        .add("Work".into(), Provider::Claude, fixture.path("work"))
        .unwrap();
    let before = fs::read(fixture.path("registry/profiles.toml")).unwrap();
    profiles.set_provider(2, Provider::Codex).unwrap();
    assert_eq!(profiles.items[2].provider, Provider::Codex);
    assert_eq!(profiles.items[2].path(), fixture.path("work/config.toml"));
    assert_eq!(
        fs::read_to_string(fixture.path("work/config.toml")).unwrap(),
        "model = 'custom'\n"
    );
    assert!(!fixture.path("work/settings.json").exists());
    let backups = fs::read_dir(fixture.path("state/backups"))
        .unwrap()
        .map(|entry| fs::read(entry.unwrap().path()).unwrap())
        .collect::<Vec<_>>();
    assert!(backups.contains(&before));
    assert!(profiles.set_provider(0, Provider::Codex).is_err());
}

#[test]
fn profile_display_order_groups_providers_and_keeps_registration_order() {
    let fixture = Fixture::new();
    let mut profiles = fixture.profiles();
    for (name, provider, directory) in [
        ("CodexWork", Provider::Codex, "codex-work"),
        ("ClaudeWork", Provider::Claude, "claude-work"),
        ("ClaudeHome", Provider::Claude, "claude-home"),
    ] {
        profiles
            .add(name.into(), provider, fixture.path(directory))
            .unwrap();
    }
    let registered = fs::read(fixture.path("registry/profiles.toml")).unwrap();
    assert_eq!(profiles.display_order(), vec![0, 3, 4, 1, 2]);
    assert_eq!(profiles.items[0].name, "Claude · Default");
    assert_eq!(profiles.items[1].name, "Codex · Default");
    assert_eq!(profiles.items[2].name, "CodexWork");
    assert_eq!(
        fs::read(fixture.path("registry/profiles.toml")).unwrap(),
        registered
    );

    let mut app = App::new(
        profiles,
        fixture.directory.path().to_owned(),
        Some("Codex · Default"),
    )
    .unwrap();
    assert_eq!(app.selected, 1);
    assert_eq!(app.profile_state.selected(), Some(3));
    let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let text = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>();
    let positions = [
        "Claude · Default",
        "ClaudeWork",
        "ClaudeHome",
        "Codex · Default",
        "CodexWork",
    ]
    .map(|name| text.find(name).unwrap());
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn profile_navigation_follows_the_grouped_order_and_preserves_drafts() {
    let fixture = Fixture::new();
    fixture.write("claude-work/settings.json", "{\"model\":\"sonnet\"}");
    let mut profiles = fixture.profiles();
    profiles
        .add(
            "ClaudeWork".into(),
            Provider::Claude,
            fixture.path("claude-work"),
        )
        .unwrap();
    profiles
        .add(
            "CodexWork".into(),
            Provider::Codex,
            fixture.path("codex-work"),
        )
        .unwrap();
    let mut app = App::new(profiles, fixture.directory.path().to_owned(), None).unwrap();
    app.handle_key(key(KeyCode::Char(']')));
    assert_eq!(app.selected, 2);
    assert_eq!(app.profile_state.selected(), Some(1));
    assert_eq!(app.profiles.items[app.selected].name, "ClaudeWork");
    app.config_mut()
        .unwrap()
        .set(&path(&["model"]), "opus", true)
        .unwrap();
    app.handle_key(key(KeyCode::Char(']')));
    assert_eq!(app.selected, 1);
    assert_eq!(app.profile_state.selected(), Some(2));
    assert_eq!(app.config().unwrap().provider, Provider::Codex);
    app.handle_key(key(KeyCode::Char('[')));
    assert!(app.config().unwrap().text.contains("opus"));
    assert!(app.config().unwrap().dirty());
    assert_eq!(
        fs::read_to_string(fixture.path("claude-work/settings.json")).unwrap(),
        "{\"model\":\"sonnet\"}"
    );
    app.handle_key(key(KeyCode::Left));
    app.handle_key(key(KeyCode::Down));
    assert_eq!(app.selected, 1);
    app.handle_key(key(KeyCode::Up));
    assert_eq!(app.selected, 2);
    app.handle_key(key(KeyCode::PageDown));
    assert_eq!(app.selected, 3);
    assert_eq!(app.profile_state.selected(), Some(3));
    app.handle_key(key(KeyCode::PageUp));
    assert_eq!(app.selected, 0);
    assert_eq!(app.dirty_count(), 1);
}

#[test]
fn adding_a_claude_profile_selects_its_grouped_position_without_moving_drafts() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    app.config_mut()
        .unwrap()
        .set(&path(&["model"]), "custom-codex-model", true)
        .unwrap();
    app.handle_key(key(KeyCode::Char('a')));
    let Some(Modal::Add {
        provider,
        name,
        directory,
        ..
    }) = &mut app.modal
    else {
        panic!()
    };
    *provider = Some(Provider::Claude);
    *name = Editor::new("ClaudeWork");
    *directory = Editor::new(fixture.path("claude-work").to_str().unwrap());
    app.handle_key(control('s'));
    assert_eq!(app.selected, 2);
    assert_eq!(app.profile_state.selected(), Some(1));
    assert_eq!(app.config().unwrap().provider, Provider::Claude);
    app.handle_key(key(KeyCode::Char(']')));
    assert_eq!(app.selected, 1);
    assert_eq!(app.config().unwrap().provider, Provider::Codex);
    assert!(app.config().unwrap().text.contains("custom-codex-model"));
    assert_eq!(app.dirty_count(), 1);
}

#[test]
fn removing_a_grouped_profile_keeps_defaults_protected_and_documents_aligned() {
    let fixture = Fixture::new();
    let mut profiles = fixture.profiles();
    profiles
        .add(
            "ClaudeWork".into(),
            Provider::Claude,
            fixture.path("claude-work"),
        )
        .unwrap();
    profiles
        .add(
            "CodexWork".into(),
            Provider::Codex,
            fixture.path("codex-work"),
        )
        .unwrap();
    let mut app = App::new(
        profiles,
        fixture.directory.path().to_owned(),
        Some("CodexWork"),
    )
    .unwrap();
    app.config_mut()
        .unwrap()
        .set(&path(&["model"]), "custom-model", true)
        .unwrap();
    app.handle_key(key(KeyCode::Char('[')));
    app.handle_key(key(KeyCode::Char('[')));
    assert_eq!(app.profiles.items[app.selected].name, "ClaudeWork");
    assert_eq!(app.profile_state.selected(), Some(1));
    app.handle_key(key(KeyCode::Left));
    app.handle_key(key(KeyCode::Char('x')));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.profiles.items[app.selected].name, "Codex · Default");
    assert_eq!(app.profile_state.selected(), Some(1));
    app.handle_key(key(KeyCode::Char('x')));
    assert!(app.modal.is_none());
    assert!(app.is_error);
    app.handle_key(key(KeyCode::Down));
    assert_eq!(app.profiles.items[app.selected].name, "CodexWork");
    assert_eq!(app.config().unwrap().provider, Provider::Codex);
    assert!(app.config().unwrap().text.contains("custom-model"));
    assert!(
        app.config()
            .unwrap()
            .snapshot
            .path
            .ends_with("codex-work/config.toml")
    );
}

#[test]
fn arrays_of_tables_open_the_whole_document_editor_without_inlining() {
    // テーブルの配列は、カタログやテンプレートの型が構造化された値でも全体編集で扱う。
    // 変えずに反映しても、インラインの配列に書き直してコメントを失わない。
    let fixture = Fixture::new();
    let original = "# skills\n[[skills.config]]\n# first\npath = \"/a/SKILL.md\"\nenabled = false\n\n[[skills.config]]\npath = \"/b/SKILL.md\"\nenabled = true\n\n# guard\n[[hooks.ExampleEvent]]\nmatcher = \"shell\"\n";
    fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    let rows = app.rows();
    // 任意のイベント名の項目は、カタログのテンプレートから作られる。
    assert!(
        rows.iter()
            .find(|field| field.key() == "hooks.ExampleEvent")
            .unwrap()
            .common
    );
    for name in ["skills.config", "hooks.ExampleEvent"] {
        let field = rows.iter().find(|field| field.key() == name).unwrap();
        assert_eq!(field.kind, fields::Kind::Document, "{name}");
        select_field(&mut app, name);
        assert!(
            matches!(&app.modal, Some(Modal::Edit { path: None, .. })),
            "{name}"
        );
        app.handle_key(control('s'));
        assert!(app.modal.is_none());
        assert_eq!(app.config().unwrap().text, original);
        assert_eq!(app.dirty_count(), 0);
    }
}

#[test]
fn raw_values_holding_strings_open_with_their_literal_and_apply_unchanged() {
    // 文字列も配列も取る項目では、文字列の値を元の引用符の表記で入力欄に出す。
    // 変えずに反映しても数値に変えたり、構文の誤りにしたりしない。
    let fixture = Fixture::new();
    let json = "{\n  \"forceLoginOrgUUID\": \"123e4567-e89b-12d3-a456-426614174000\"\n}\n";
    let toml = "chatgpt_base_url = 'https://chatgpt.example/backend-api/'\n\n[tui.keymap.vim_normal]\nmove_line_start = '0' # keep\n";
    fixture.write(".claude/settings.json", json);
    fixture.write(".codex/config.toml", toml);
    let mut app = fixture.app();
    select_field(&mut app, "forceLoginOrgUUID");
    let Some(Modal::Edit { editor, plain, .. }) = &app.modal else {
        panic!()
    };
    assert!(!plain);
    assert_eq!(editor.text(), "\"123e4567-e89b-12d3-a456-426614174000\"");
    app.handle_key(control('s'));
    assert!(app.modal.is_none());
    assert_eq!(app.config().unwrap().text, json);
    app.handle_key(key(KeyCode::Char(']')));
    select_field(&mut app, "tui.keymap.vim_normal.move_line_start");
    let Some(Modal::Edit { editor, plain, .. }) = &app.modal else {
        panic!()
    };
    assert!(!plain);
    assert_eq!(editor.text(), "'0'");
    app.handle_key(control('s'));
    assert!(app.modal.is_none());
    assert_eq!(app.config().unwrap().text, toml);
    assert_eq!(app.dirty_count(), 0);
    // 文字列だけの項目は、これまでどおり引用符なしで編集する。
    select_field(&mut app, "chatgpt_base_url");
    let Some(Modal::Edit { editor, plain, .. }) = &app.modal else {
        panic!()
    };
    assert!(plain);
    assert_eq!(editor.text(), "https://chatgpt.example/backend-api/");
}

#[test]
fn string_settings_holding_other_types_open_with_their_literal_and_apply_unchanged() {
    // 文字列の項目に配列や数値が入っていれば、その表記のまま編集する。中身を文字列として
    // 開くと、変えずに反映しただけで型が変わる。
    let codex = ".codex/config.toml";
    for (file, original, name, literal) in [
        (
            codex,
            "developer_instructions = ['a', 'b'] # keep\n",
            "developer_instructions",
            "['a', 'b']",
        ),
        (
            codex,
            "developer_instructions = 5\n",
            "developer_instructions",
            "5",
        ),
        (
            codex,
            "[mcp_servers.work]\ncwd = true\n",
            "mcp_servers.work.cwd",
            "true",
        ),
        (
            ".claude/settings.json",
            "{\n  \"plansDirectory\": 5\n}\n",
            "plansDirectory",
            "5",
        ),
    ] {
        let fixture = Fixture::new();
        fixture.write(file, original);
        let mut app = fixture.app();
        if file == codex {
            app.handle_key(key(KeyCode::Char(']')));
        }
        select_field(&mut app, name);
        let Some(Modal::Edit { editor, plain, .. }) = &app.modal else {
            panic!()
        };
        assert!(!plain);
        assert_eq!(editor.text(), literal);
        app.handle_key(control('s'));
        assert!(app.modal.is_none());
        assert_eq!(app.config().unwrap().text, original);
        assert_eq!(app.dirty_count(), 0);
        // 詳細欄も「引用符不要」とは案内しない。
        let screen = screen(&mut app, 160, 40);
        assert!(screen.contains("構造化された値"), "{screen}");
    }
}

#[test]
fn pasted_cr_and_crlf_line_breaks_start_new_lines() {
    // 端末によっては貼り付けの改行がCRだけやCRLFで届く。複数行の入力欄では改行にし、
    // 1行の入力欄ではこれまでどおり取り除く。
    let mut editor = Editor::new("");
    editor.insert(
        "# fast model\rmodel = \"gpt-5-mini\"\r\napproval_policy = \"never\"\r",
        true,
    );
    assert_eq!(
        editor.lines,
        [
            "# fast model",
            "model = \"gpt-5-mini\"",
            "approval_policy = \"never\"",
            ""
        ]
    );
    let Parsed::Toml(document) = parse(Provider::Codex, &editor.text()).unwrap() else {
        panic!()
    };
    assert_eq!(document["model"].as_str(), Some("gpt-5-mini"));
    let mut editor = Editor::new("");
    editor.insert("a\rb\r\nc", false);
    assert_eq!(editor.text(), "abc");
}

#[test]
fn unchanged_toml_strings_keep_their_quotes_and_escapes_and_stay_clean() {
    // 同じ文字列を反映しても、リテラル文字列・エスケープ・\u表記を書き換えず、
    // 変更や取り消しの履歴として数えない。
    for (original, name, value) in [
        (
            "chatgpt_base_url = 'https://chatgpt.example/backend-api/' # proxy\n",
            "chatgpt_base_url",
            "https://chatgpt.example/backend-api/",
        ),
        (
            "model_instructions_file = \"C:\\\\Users\\\\me\\\\AGENTS.md\"\n",
            "model_instructions_file",
            "C:\\Users\\me\\AGENTS.md",
        ),
        (
            "developer_instructions = \"caf\\u00e9\"\n",
            "developer_instructions",
            "café",
        ),
    ] {
        let fixture = Fixture::new();
        let mut config = fixture.config(Provider::Codex, original);
        config.set(&path(&[name]), value, true).unwrap();
        // 構造化された値の入力欄で別の引用符にしても、同じ内容なら書き換えない。
        let quoted = serde_json::to_string(value).unwrap();
        config.set(&path(&[name]), &quoted, false).unwrap();
        assert_eq!(config.text, original);
        assert!(!config.dirty());
        assert!(!config.undo());
    }
    let fixture = Fixture::new();
    let mut config = fixture.config(
        Provider::Codex,
        "chatgpt_base_url = 'https://chatgpt.example/backend-api/' # proxy\n",
    );
    config
        .set(&path(&["chatgpt_base_url"]), "https://other.example/", true)
        .unwrap();
    assert_eq!(
        config.text,
        "chatgpt_base_url = \"https://other.example/\" # proxy\n"
    );
}

#[test]
fn removing_tables_keeps_comments_above_array_and_child_table_headers() {
    // テーブルの配列や、子テーブルだけを持つ暗黙のテーブルを未設定に戻しても、
    // 見出しの上と行末のコメントは文書の末尾に残す。
    for (original, parts, comments, removed) in [
        (
            "model = \"gpt-5\"\n\n# keep: why these skills are disabled\n[[skills.config]] # first entry\npath = \"/a/SKILL.md\"\nenabled = false\n\n# second skill\n[[skills.config]]\npath = \"/b/SKILL.md\"\n",
            vec!["skills", "config"],
            vec![
                "# keep: why these skills are disabled",
                "# first entry",
                "# second skill",
            ],
            "SKILL.md",
        ),
        (
            "model = \"gpt-5\"\n\n# keep: github server for reviews\n[mcp_servers.github]\ncommand = \"gh-mcp\"\n",
            vec!["mcp_servers"],
            vec!["# keep: github server for reviews"],
            "gh-mcp",
        ),
    ] {
        let fixture = Fixture::new();
        let mut config = fixture.config(Provider::Codex, original);
        config.remove(&path(&parts)).unwrap();
        for comment in comments {
            assert!(config.text.contains(comment), "{}", config.text);
        }
        assert!(!config.text.contains(removed), "{}", config.text);
        assert!(config.text.starts_with("model = \"gpt-5\"\n"));
        assert!(parse(Provider::Codex, &config.text).is_ok());
        assert!(config.undo());
        assert_eq!(config.text, original);
    }
}

#[test]
fn editor_accepts_altgr_characters_and_keeps_control_shortcuts() {
    // WindowsではAltGrの文字がCtrl+Alt付きで届くため、文字として入力する。
    let altgr = |character| {
        KeyEvent::new(
            KeyCode::Char(character),
            KeyModifiers::CONTROL | KeyModifiers::ALT,
        )
    };
    let mut editor = Editor::new("");
    for character in ['{', '[', '@', '\\', '|', '~', '}', ']'] {
        editor.handle(altgr(character), true);
    }
    assert_eq!(editor.text(), "{[@\\|~}]");
    // Ctrlだけのショートカットはこれまでどおり動き、Altだけの文字は入力しない。
    editor.handle(control('a'), true);
    editor.handle(altgr('€'), true);
    assert_eq!(editor.text(), "€{[@\\|~}]");
    editor.handle(control('k'), true);
    assert_eq!(editor.text(), "€");
    editor.handle(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::ALT), true);
    assert_eq!(editor.text(), "€");
    editor.handle(control('u'), true);
    assert_eq!(editor.text(), "");
}

#[test]
fn pasting_a_long_single_line_inserts_every_character_at_the_cursor() {
    // 10万文字の1行を貼り付けても、文字ごとに挿入位置を探し直さずにまとめて挿入する。
    // タブは空白2つにし、制御文字は入れない。
    let pasted = format!("{}\t{}\u{1b}", "x".repeat(50_000), "日本".repeat(25_000));
    let expected = format!("{}  {}", "x".repeat(50_000), "日本".repeat(25_000));
    let mut editor = Editor::new("{}");
    editor.handle(key(KeyCode::Left), true);
    editor.insert(&pasted, true);
    assert_eq!(editor.text(), format!("{{{expected}}}"));
    assert_eq!(editor.col, 1 + expected.chars().count());
    editor.handle(key(KeyCode::Char('!')), true);
    assert!(editor.text().ends_with("日本!}"));
}

#[test]
fn sensitive_values_outside_the_choices_stay_hidden_in_the_picker() {
    // 候補外の現在の値も、一覧と同じく表示を許可するまで伏せる。伏せても値は保持する。
    let fixture = Fixture::new();
    let original =
        "[mcp_servers.work.oauth]\ntoken_endpoint_auth_method = 'example-private-value'\n";
    fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    let name = "mcp_servers.work.oauth.token_endpoint_auth_method";
    select_field(&mut app, name);
    let mut terminal = Terminal::new(TestBackend::new(160, 45)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let screen = screen_text(&terminal);
    assert!(screen.contains("現在の値: [hidden]（候補外）"), "{screen}");
    assert!(!screen.contains("example-private-value"), "{screen}");
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.config().unwrap().text, original);
    assert_eq!(app.dirty_count(), 0);
    app.handle_key(key(KeyCode::Char('h')));
    select_field(&mut app, name);
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    assert!(screen_text(&terminal).contains("現在の値: example-private-value（候補外）"));
}

#[test]
fn managed_and_other_file_settings_cannot_be_reset_by_shortcut() {
    let fixture = Fixture::new();
    let original = r#"{"permissions":{"webFetchAllowRulesSkipAsk":true},"autoConnectIde":false}"#;
    fixture.write(".claude/settings.json", original);
    let mut app = fixture.app();
    for name in ["permissions.webFetchAllowRulesSkipAsk", "autoConnectIde"] {
        select_field(&mut app, name);
        assert!(app.current_field().unwrap().read_only.is_some(), "{name}");
        for code in [KeyCode::Enter, KeyCode::Char(' '), KeyCode::Char('d')] {
            app.handle_key(key(code));
            assert!(app.modal.is_none(), "{name}: {code:?}");
            assert!(app.is_error);
        }
    }
    assert_eq!(app.config().unwrap().text, original);
    assert_eq!(app.dirty_count(), 0);
}

#[test]
fn reference_details_do_not_advertise_disabled_shortcuts() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    select_field(&mut app, "sandbox.allowManagedExcludedCommandsOnly");
    let mut terminal = Terminal::new(TestBackend::new(210, 52)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let screen = screen_text(&terminal);
    assert!(screen.contains("管理者専用"));
    assert!(!screen.contains("Spaceで切替"));
    assert!(!screen.contains("Enter: 候補から選択"));
}

#[test]
fn retired_profile_tables_do_not_offer_editable_descendants() {
    let fixture = Fixture::new();
    let original = "model = 'local'\n[profiles.'work.example']\nmodel = 'older'\n";
    fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    app.query = "profiles".into();
    let rows = app.rows();
    assert!(rows.iter().any(|f| f.key() == "profiles" && f.retired));
    assert!(
        !rows
            .iter()
            .any(|f| f.path[0] == "profiles" && f.path.len() > 1)
    );
    select_field(&mut app, "profiles");
    assert!(app.modal.is_none());
    app.handle_key(key(KeyCode::Char('d')));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.config().unwrap().text, "model = 'local'\n");
    app.handle_key(key(KeyCode::Char('u')));
    assert_eq!(app.config().unwrap().text, original);
}

#[test]
fn legacy_profile_tables_show_their_contents_unless_they_hold_secrets() {
    // 旧 profiles の子は行に分けないので、どの表記でも 1 行に内容をまとめて見せる。
    // 環境変数の値はキー名で判定できないため、入れ子の set も丸ごと隠す。
    let fixture = Fixture::new();
    for text in [
        "[profiles.work]\nmodel = 'older'\n",
        "[profiles.work.features]\nundo = 'older'\n",
        "profiles.work = { model = 'older' }\n",
        "profiles.work.model = 'older'\n",
        "[profiles]\nwork = { model = 'older' }\n",
    ] {
        let rows = fields::fields(&fixture.config(Provider::Codex, text));
        let field = rows.iter().find(|field| field.key() == "profiles").unwrap();
        let value = field.value.as_deref().unwrap();
        assert!(!field.sensitive, "{text}");
        assert!(
            value.contains("work") && value.contains("older"),
            "{text}{value:?}"
        );
    }
    for text in [
        "[profiles.work.shell_environment_policy.set]\nFOO = 'hidden123'\n",
        "[profiles]\nwork = { shell_environment_policy = { set = { FOO = 'hidden123' } } }\n",
        "profiles.work.shell_environment_policy.set.FOO = 'hidden123'\n",
    ] {
        fixture.write(".codex/config.toml", text);
        let mut app = fixture.app();
        app.handle_key(key(KeyCode::Char(']')));
        assert_eq!(app.current_field().unwrap().key(), "profiles");
        let screen = screen(&mut app, 120, 40);
        assert!(screen.contains("[hidden]"), "{screen}");
        assert!(!screen.contains("hidden123"), "{screen}");
    }
}

#[test]
fn resetting_table_keeps_comments_on_nested_values() {
    let fixture = Fixture::new();
    let original = "model = 'local'\n[tui]\n# 表示幅\nmax_conversation_width = 80 # 桁数\n[tui.keymap.chat]\nscroll_up = 'ctrl+k' # 1行\n";
    let mut config = fixture.config(Provider::Codex, original);
    config.remove(&path(&["tui"])).unwrap();
    for comment in ["# 表示幅", "# 桁数", "# 1行"] {
        assert_eq!(config.text.matches(comment).count(), 1, "{}", config.text);
    }
    assert!(!config.text.contains("ctrl+k"));
    assert!(config.text.starts_with("model = 'local'\n"));
    assert!(config.undo());
    assert_eq!(config.text, original);
}

#[test]
fn new_claude_preset_is_searchable_and_saves_a_single_string() {
    let fixture = Fixture::new();
    let file = fixture.write(".claude/settings.json", r#"{"other":false}"#);
    let mut app = fixture.app();
    let name = "sandbox.credentials.preset";
    for query in [name, "認証情報の標準保護", "SSHやAWS"] {
        app.query = query.into();
        assert!(
            app.rows()
                .iter()
                .any(|f| f.key() == name && f.value.is_none())
        );
    }
    select_field(&mut app, name);
    let Some(Modal::Select { options, .. }) = &app.modal else {
        panic!()
    };
    assert!(
        options
            .iter()
            .any(|o| o.label == "standard" && o.help.description.contains("allowRead"))
    );
    choose(&mut app, "standard");
    app.handle_key(control('s'));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&fs::read_to_string(file).unwrap()).unwrap(),
        serde_json::json!({"other": false, "sandbox": {"credentials": {"preset": "standard"}}})
    );
}

#[test]
fn codex_oauth_picker_saves_only_the_new_mode_and_can_unset_it() {
    let fixture = Fixture::new();
    let original = "model = 'custom'\nmcp_oauth_credentials_store = 'auto' # 保存先\n[plugins.'a.b'.mcp_servers.'c.d']\nenabled = false\n";
    let file = fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    let name = "mcp_oauth_credentials_store";
    select_field(&mut app, name);
    let Some(Modal::Select { field, options, .. }) = &app.modal else {
        panic!()
    };
    assert_eq!(field.default_value, "null");
    assert!(
        options
            .iter()
            .any(|o| o.label == "disabled" && o.help.description.contains("ホスト"))
    );
    choose(&mut app, "disabled");
    app.handle_key(control('s'));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        original.replace("'auto'", "\"disabled\"")
    );
    select_field(&mut app, name);
    app.handle_key(key(KeyCode::Home));
    app.handle_key(key(KeyCode::Enter));
    assert!(app.config().unwrap().text.contains("# 保存先"));
    assert!(!app.config().unwrap().text.contains(name));
    assert!(!app.config().unwrap().text.contains("null"));
    app.handle_key(key(KeyCode::Char('u')));
    assert_eq!(app.dirty_count(), 0);
}

#[test]
fn skill_catalog_choice_preserves_unknowns_and_cancels_without_changes() {
    let fixture = Fixture::new();
    let original = "model = 'custom'\n[skills]\ncatalog_layout = 'future' # 表示\nother = 12\n";
    let file = fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    let name = "skills.catalog_layout";
    app.query = "スキル一覧の形式".into();
    assert!(app.rows().iter().any(|row| row.key() == name));
    select_field(&mut app, name);
    let Some(Modal::Select { options, .. }) = &app.modal else {
        panic!()
    };
    assert!(
        options
            .iter()
            .any(|option| option.label == "descriptions_and_names"
                && option.help.description.contains("スキルの名前"))
    );
    app.handle_key(key(KeyCode::Esc));
    assert_eq!(app.config().unwrap().text, original);
    select_field(&mut app, name);
    choose(&mut app, "descriptions");
    app.handle_key(control('s'));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        original.replace("'future'", "\"descriptions\"")
    );
    select_field(&mut app, name);
    app.handle_key(key(KeyCode::Home));
    app.handle_key(key(KeyCode::Enter));
    assert!(!app.config().unwrap().text.contains("catalog_layout"));
    assert!(app.config().unwrap().text.contains("# 表示"));
}

#[test]
fn shared_definitions_do_not_share_profile_data() {
    let fixture = Fixture::new();
    let first = fixture.config(
        Provider::Codex,
        "model_provider = 'work'\n[model_providers.work]\nname = 'Work'\n",
    );
    let second = fixture.config(Provider::Codex, "[model_providers.home]\nname = 'Home'\n");
    let provider = |config: &Config| {
        fields::fields(config)
            .into_iter()
            .find(|row| row.key() == "model_provider")
            .unwrap()
    };
    let work = provider(&first);
    let home = provider(&second);
    assert_eq!(work.value.as_deref(), Some("work"));
    assert_eq!(home.value, None);
    assert_eq!(work.choices, ["openai", "work"]);
    assert_eq!(home.choices, ["openai", "home"]);
    assert_eq!(provider(&first).choices, work.choices);
}

#[test]
fn named_server_paths_and_masking_are_local_to_the_profile() {
    let fixture = Fixture::new();
    let work = fixture.config(
        Provider::Codex,
        "[mcp_servers.'a.b']\ncommand = 'work'\nhttpHeaders = { Cookie = 'private' }\n",
    );
    let home = fixture.config(Provider::Codex, "[mcp_servers.home]\ncommand = 'home'\n");
    for (config, server, value, masked) in [
        (&work, "a.b", "work", true),
        (&home, "home", "home", false),
        (&work, "a.b", "work", true),
    ] {
        let rows = fields::fields(config);
        let parent = rows.iter().find(|row| row.key() == "mcp_servers").unwrap();
        assert_eq!(parent.sensitive, masked);
        let commands = rows
            .iter()
            .filter(|row| row.path.last().is_some_and(|key| key == "command"))
            .filter(|row| row.path[0] == "mcp_servers" && row.value.is_some())
            .collect::<Vec<_>>();
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].path, ["mcp_servers", server, "command"]);
        assert_eq!(commands[0].value.as_deref(), Some(value));
    }
}

#[test]
fn new_claude_settings_are_reference_only_and_old_values_keep_their_status() {
    let fixture = Fixture::new();
    let original = r#"{"advisorModel":"opus","feedbackDrafts":"off"}"#;
    let config = fixture.config(Provider::Claude, original);
    let rows = fields::fields(&config);
    let find = |key: &str| rows.iter().find(|row| row.key() == key).unwrap();
    for name in [
        "inferenceIdpOidc",
        "showNotificationPreviews",
        "allowMobileSimulatorToolsOutsideSandbox",
    ] {
        let field = find(name);
        assert!(field.disabled_reason().is_some() && field.value.is_none());
        assert!(!field.description.is_empty());
    }
    assert!(find("advisorModel").deprecated);
    assert!(find("advisorModel").disabled_reason().is_none());
    assert!(find("feedbackDrafts").retired);
    assert!(find("feedbackDrafts").disabled_reason().is_some());
    for name in ["theme", "defaultShell", "workflowSizeGuideline"] {
        assert_eq!(find(name).default_value, "条件により異なります");
    }
    assert!(find("theme").description.contains("dark"));
    assert!(find("defaultShell").description.contains("Windows"));
    assert!(find("workflowSizeGuideline").description.contains("Pro"));
    assert_eq!(config.text, original);
}

#[test]
fn toml_item_changes_preserve_bom_and_end_of_file() {
    let fixture = Fixture::new();
    for prefix in ["", "\u{feff}"] {
        for ending in ["", "\r\n"] {
            let original = format!("{prefix}# 設定\r\nmodel = 'local'\r\nother = 1 # 注記{ending}");
            let mut config = fixture.config(Provider::Codex, &original);
            config.set(&path(&["other"]), "2", false).unwrap();
            let expected = original.replace("other = 1", "other = 2");
            assert_eq!(config.text, expected);
            config.remove(&path(&["model"])).unwrap();
            assert_eq!(config.text, expected.replace("model = 'local'\r\n", ""));
            assert!(config.undo());
            let backup = config.save().unwrap().unwrap();
            assert_eq!(fs::read_to_string(backup).unwrap(), original);
            assert_eq!(
                fs::read_to_string(fixture.path("config.toml")).unwrap(),
                expected
            );
            // 全体編集では利用者が指定した先頭と末尾をそのまま使う。
            config.replace("other = 3".into()).unwrap();
            assert_eq!(config.text, "other = 3");
        }
    }
}

#[test]
fn unsetting_an_absent_option_does_not_rewrite_toml() {
    let fixture = Fixture::new();
    let original = "\u{feff}other = 1 # 注記";
    fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    select_field(&mut app, "web_search");
    app.handle_key(key(KeyCode::Enter));
    let config = app.config_mut().unwrap();
    assert_eq!(config.text, original);
    assert!(!config.dirty());
    assert!(!config.undo());
}

#[test]
fn narrow_detail_shows_scope_and_source_without_editing_or_revealing() {
    let fixture = Fixture::new();
    let mut app = fixture.app();
    select_field(&mut app, "defaultShell");
    app.handle_key(key(KeyCode::Esc));
    for (width, height) in [(60, 16), (80, 24)] {
        let normal = screen(&mut app, width, height);
        assert!(normal.contains("i 詳細"), "{normal}");
        assert!(normal.contains("q 終了"), "{normal}");
        app.handle_key(key(KeyCode::Char('i')));
        let top = screen(&mut app, width, height);
        assert!(top.contains("Windows"), "{top}");
        let mut pages = top.clone();
        for _ in 0..6 {
            app.handle_key(key(KeyCode::PageDown));
            pages.push_str(&screen(&mut app, width, height));
        }
        for expected in ["適用範囲", "条件により異なります", "code.claude.com"] {
            assert!(pages.contains(expected), "{pages}");
        }
        for _ in 0..6 {
            app.handle_key(key(KeyCode::PageUp));
        }
        assert_eq!(screen(&mut app, width, height), top);
        app.handle_key(key(KeyCode::Esc));
        assert_eq!(app.current_field().unwrap().key(), "defaultShell");
        assert!(app.modal.is_none());
    }
    assert_eq!(app.dirty_count(), 0);
    assert!(!fixture.path(".claude/settings.json").exists());
    fixture.write(
        ".claude/settings.json",
        r#"{"env":{"NAME":"private-value"}}"#,
    );
    app.handle_key(key(KeyCode::Char('r')));
    select_field(&mut app, "env");
    app.handle_key(key(KeyCode::Esc));
    app.handle_key(key(KeyCode::Char('i')));
    let text = screen(&mut app, 80, 32);
    assert!(text.contains("[hidden]"), "{text}");
    assert!(!text.contains("private-value"), "{text}");
}

#[test]
fn gateway_help_search_selects_the_concrete_provider_and_saves_its_choice() {
    let fixture = Fixture::new();
    let original = "model = 'custom'\n[model_providers.'one.two'.gateway_oauth]\ncredentials_store = 'file' # 保存先\n";
    let file = fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    for query in ["ゲートウェイの認証情報の保存方式", "保管したパスフレーズ"]
    {
        app.modal = Some(Modal::Search(Editor::new(query)));
        app.handle_key(key(KeyCode::Enter));
        let field = app.current_field().unwrap();
        assert_eq!(
            field.path,
            path(&[
                "model_providers",
                "one.two",
                "gateway_oauth",
                "credentials_store"
            ])
        );
    }
    app.handle_key(key(KeyCode::Enter));
    assert!(screen(&mut app, 90, 28).contains("平文"));
    choose(&mut app, "keyring");
    app.handle_key(control('s'));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        original.replace("'file'", "\"keyring\"")
    );
}

#[test]
fn persistent_effort_keeps_custom_values_and_saves_only_the_selected_key() {
    let fixture = Fixture::new();
    let original =
        "model_reasoning_effort = 'custom' # 通常\nplan_mode_reasoning_effort = 'high'\n";
    let file = fixture.write(".codex/config.toml", original);
    let mut app = fixture.app();
    app.handle_key(key(KeyCode::Char(']')));
    for name in ["model_reasoning_effort", "plan_mode_reasoning_effort"] {
        select_field(&mut app, name);
        let Some(Modal::Select { options, .. }) = &app.modal else {
            panic!()
        };
        assert!(options.iter().any(|v| v.label == "任意の値を入力…"));
        let option = options.iter().find(|v| v.label == "persistent").unwrap();
        assert!(option.help.description.contains("長時間"));
        app.handle_key(key(KeyCode::Esc));
    }
    select_field(&mut app, "model_reasoning_effort");
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.config().unwrap().text, original);
    select_field(&mut app, "plan_mode_reasoning_effort");
    choose(&mut app, "persistent");
    app.handle_key(control('s'));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        original.replace("'high'", "\"persistent\"")
    );
}
