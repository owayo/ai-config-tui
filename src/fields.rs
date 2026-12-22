use crate::{
    catalog,
    document::{Config, Parsed},
    profile::Provider,
};
use serde_json::Value as Json;
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};
use toml_edit::TableLike;

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    String,
    Bool,
    Raw,
    Document,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub path: Vec<String>,
    pub label: String,
    pub description: String,
    pub kind: Kind,
    pub suggestions: &'static str,
    pub value: Option<String>,
    pub common: bool,
    pub choices: Vec<Json>,
    pub custom: bool,
    pub scope: &'static str,
    pub source: &'static str,
    pub default_value: &'static str,
    pub read_only: Option<String>,
    pub initial: String,
    pub template: bool,
    pub group: bool,
    pub tree_prefix: String,
    pub retired: bool,
    pub deprecated: bool,
    /// 同梱カタログの状態の理由と出典。一覧を作るたびに複製しないよう参照で持つ。
    pub status_reason: Option<&'static str>,
    pub status_source: Option<&'static str>,
    /// 公式資料が認める別名の、正規のキー。別名はファイルに値があるときだけ表示する。
    pub alias_of: Option<&'static str>,
    pub sensitive: bool,
}

impl Field {
    /// 表示・検索・名前の辞書の参照に使う正規表記のキー。編集には `path` を使う。
    pub fn key(&self) -> String {
        catalog::key_text(&self.path)
    }
    pub fn display_value(&self) -> String {
        self.value.as_deref().unwrap_or("未設定").replace('\n', " ")
    }
    pub fn matches_query(&self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let key = self.key();
        let mut text = format!("{key} {} {}", self.label, self.description);
        // 引用符を付けずにドットでつないだ表記でも見つける。
        if key.contains('"') {
            text.push(' ');
            text.push_str(&self.path.join("."));
        }
        text.to_lowercase().contains(&query.to_lowercase())
    }
    pub fn warning_label(&self) -> Option<&'static str> {
        if self.retired {
            Some("廃止")
        } else if self.deprecated {
            Some("非推奨")
        } else {
            None
        }
    }
    pub fn disabled_reason(&self) -> Option<&str> {
        self.read_only.as_deref().or(if self.template {
            Some("任意の名前や配列要素を含む参照用のテンプレートです。Eの全体編集で実際の名前や配列を設定してください。既存の名前付き項目は具体名でも一覧に表示されます。")
        } else { None })
    }
}

// 同梱データだけから作る。プロファイルの値や独自の候補、マスクの状態は共有しない。
struct Definitions {
    fields: Vec<Field>,
    paths: FieldPaths,
}

fn definitions(provider: Provider) -> Definitions {
    // よく使う設定は、ここで型と入力の例だけを決める。名前と説明は、公式資料で確かめて
    // 管理している同梱の日本語の説明 (data/settings-help.ja.json) から引き、ほかの
    // 設定と同じ文言を表示・検索する。
    let common = |key: &str, kind: Kind, suggestions: &'static str| {
        let (label, description) = catalog::help(provider, key);
        preset(key, &label, &description, kind, suggestions)
    };
    let mut fields = match provider {
        Provider::Claude => vec![
            common(
                "model",
                Kind::String,
                "opus / sonnet / haiku またはモデルID",
            ),
            common("modelSettings", Kind::Raw, "JSONオブジェクト"),
            common("effortLevel", Kind::String, "low / medium / high / xhigh"),
            common("language", Kind::String, "Japanese / English"),
            common(
                "permissions.defaultMode",
                Kind::String,
                "default / acceptEdits / plan / auto / bypassPermissions",
            ),
            common(
                "permissions.allow",
                Kind::Raw,
                "JSON配列: [\"Bash(cargo test *)\"]",
            ),
            common("permissions.ask", Kind::Raw, "JSON文字列配列"),
            common("permissions.deny", Kind::Raw, "JSON文字列配列"),
            common("alwaysThinkingEnabled", Kind::Bool, "true / false"),
            common("env", Kind::Raw, "JSONオブジェクト: {\"KEY\": \"value\"}"),
            common("hooks", Kind::Raw, "JSONオブジェクト"),
            common("enabledPlugins", Kind::Raw, "JSONオブジェクト"),
        ],
        Provider::Codex => vec![
            common("model", Kind::String, "アカウントで利用可能なモデルID"),
            common("model_provider", Kind::String, "プロバイダーID"),
            common(
                "model_reasoning_effort",
                Kind::String,
                "low / medium / high / xhigh / max / ultra",
            ),
            common("approval_policy", Kind::String, "on-request / never"),
            common(
                "sandbox_mode",
                Kind::String,
                "read-only / workspace-write / danger-full-access",
            ),
            common(
                "web_search",
                Kind::String,
                "disabled / cached / indexed / live",
            ),
            common(
                "sandbox_workspace_write.network_access",
                Kind::Bool,
                "true / false",
            ),
            common("history.persistence", Kind::String, "save-all / none"),
            common("hide_agent_reasoning", Kind::Bool, "true / false"),
            common(
                "tui.notifications",
                Kind::Raw,
                "true / false / [\"agent-turn-complete\"]",
            ),
        ],
    };
    let indexes = fields
        .iter()
        .enumerate()
        .map(|(index, field)| (field.key(), index))
        .collect::<std::collections::HashMap<_, _>>();
    for entry in catalog::entries(provider) {
        if entry.retired_parent.is_some() {
            continue;
        }
        let field = if let Some(&index) = indexes.get(&entry.key) {
            &mut fields[index]
        } else {
            let (label, description) = catalog::help(provider, &entry.key);
            fields.push(preset(
                &entry.key,
                &label,
                &description,
                entry.kind.clone(),
                &entry.type_name,
            ));
            fields.last_mut().expect("field was pushed")
        };
        field.kind = entry.kind.clone();
        field.choices = entry.choices.clone();
        field.custom = entry.custom;
        field.scope = &entry.scope;
        field.source = &entry.source;
        field.default_value = &entry.default;
        field.read_only = entry.read_only.clone();
        field.initial = entry.initial.clone();
        field.retired = entry.retired;
        field.deprecated = entry.deprecated;
        field.status_reason = entry.status_reason.as_deref();
        field.status_source = entry.status_source.as_deref();
        field.alias_of = entry.alias_of.as_deref();
        // 引用された部品は具体名なので、テンプレートの判定は分けた部品で行う。
        field.template = field
            .path
            .iter()
            .any(|part| catalog::is_template_part(part));
    }
    let paths = FieldPaths::new(&fields);
    Definitions { fields, paths }
}

pub fn fields(config: &Config) -> Vec<Field> {
    static CLAUDE: LazyLock<Definitions> = LazyLock::new(|| definitions(Provider::Claude));
    static CODEX: LazyLock<Definitions> = LazyLock::new(|| definitions(Provider::Codex));
    let definitions = match config.provider {
        Provider::Claude => &*CLAUDE,
        Provider::Codex => &*CODEX,
    };
    let mut fields = definitions.fields.clone();
    if let Some(parsed) = &config.parsed {
        for field in &mut fields {
            field.value = get_value(parsed, &field.path);
            if let Parsed::Toml(root) = parsed {
                let item = field
                    .path
                    .iter()
                    .try_fold(root.as_item(), |item, key| item.get(key));
                // テーブルの配列もテーブルと同じく全体編集にし、インラインの配列に書き直さない。
                if item.is_some_and(|item| item.is_table() || item.is_array_of_tables()) {
                    field.kind = Kind::Document;
                }
            }
        }
        let paths = &definitions.paths;
        match parsed {
            Parsed::Json(root) => collect_json(root, &[], &mut fields, paths),
            Parsed::Toml(root) => collect_toml(root.as_table(), &[], &mut fields, paths),
        }
        // プロバイダーIDは利用者が定義でき、同梱の一覧にないものもある。
        let providers = match parsed {
            Parsed::Toml(root) => root
                .get("model_providers")
                .and_then(toml_edit::Item::as_table_like),
            _ => None,
        };
        if let (Some(providers), Some(field)) = (
            providers,
            fields
                .iter_mut()
                .find(|field| field.key() == "model_provider"),
        ) {
            for (name, _) in providers.iter() {
                let name = Json::String(name.into());
                if !field.choices.contains(&name) {
                    field.choices.push(name);
                }
            }
        }
    }
    // 廃止・非推奨と、別名 (正規のキーの行で設定する) は、ファイルに値があるときだけ表示する。
    fields.retain(|field| {
        (field.warning_label().is_none() && field.alias_of.is_none()) || field.value.is_some()
    });
    // 検索で子項目が隠れていても、秘密情報を含む親の値はマスクする。
    let mut sensitive_ancestors = std::collections::HashSet::new();
    for field in &mut fields {
        // 一覧で子の行に分けない値 (配列、テーブルの配列、子の定義がないオブジェクト) は、
        // 値の中のキー名でも判定する。HTTPフックのheadersなどを平文で出さない。
        field.sensitive = field.value.is_some()
            && ((sensitive_path(&field.path) && !public_scalar(config, field))
                || config
                    .parsed
                    .as_ref()
                    .is_some_and(|parsed| nested_sensitive(parsed, &field.path)));
        if field.sensitive {
            for length in 1..=field.path.len() {
                sensitive_ancestors.insert(field.path[..length].to_vec());
            }
        }
    }
    if !sensitive_ancestors.is_empty() {
        for field in &mut fields {
            field.sensitive |= sensitive_ancestors.contains(field.path.as_slice());
        }
    }
    fields
}

fn public_scalar(config: &Config, field: &Field) -> bool {
    // 公式定義が数値・真偽値の項目だけを除外する。未知のキーや環境変数の
    // 数字だけの秘密情報は、文字列かどうかにかかわらずマスクを保つ。
    if !field.common {
        return false;
    }
    let numeric =
        field.suggestions.starts_with("integer") || field.suggestions.starts_with("number");
    match &config.parsed {
        Some(Parsed::Json(root)) => field
            .path
            .iter()
            .try_fold(root, |value, key| value.get(key))
            .is_some_and(|value| {
                (numeric && value.is_number()) || (field.kind == Kind::Bool && value.is_boolean())
            }),
        Some(Parsed::Toml(root)) => field
            .path
            .iter()
            .try_fold(root.as_item(), |value, key| value.get(key))
            .is_some_and(|value| {
                (numeric && (value.is_integer() || value.is_float()))
                    || (field.kind == Kind::Bool && value.is_bool())
            }),
        None => false,
    }
}

/// 値の中に、秘密情報を示す名前のキーがあるか。配列の要素は親と同じパスとして扱う。
fn nested_sensitive(parsed: &Parsed, path: &[String]) -> bool {
    let mut keys = path.to_vec();
    match parsed {
        Parsed::Json(root) => path
            .iter()
            .try_fold(root, |value, key| value.get(key))
            .is_some_and(|value| json_has_sensitive_key(value, &mut keys)),
        Parsed::Toml(root) => path
            .iter()
            .try_fold(root.as_item(), |item, key| item.get(key))
            .is_some_and(|item| toml_has_sensitive_key(item, &mut keys)),
    }
}

fn json_has_sensitive_key(value: &Json, path: &mut Vec<String>) -> bool {
    match value {
        Json::Object(object) => object.iter().any(|(key, child)| {
            path.push(key.clone());
            let found = sensitive_path(path) || json_has_sensitive_key(child, path);
            path.pop();
            found
        }),
        Json::Array(items) => items
            .iter()
            .any(|child| json_has_sensitive_key(child, path)),
        _ => false,
    }
}

fn toml_has_sensitive_key(item: &toml_edit::Item, path: &mut Vec<String>) -> bool {
    match item {
        toml_edit::Item::Table(table) => toml_table_has_sensitive_key(table, path),
        toml_edit::Item::ArrayOfTables(array) => array
            .iter()
            .any(|table| toml_table_has_sensitive_key(table, path)),
        toml_edit::Item::Value(value) => toml_value_has_sensitive_key(value, path),
        toml_edit::Item::None => false,
    }
}

fn toml_value_has_sensitive_key(value: &toml_edit::Value, path: &mut Vec<String>) -> bool {
    match value {
        toml_edit::Value::InlineTable(table) => toml_table_has_sensitive_key(table, path),
        toml_edit::Value::Array(array) => array
            .iter()
            .any(|value| toml_value_has_sensitive_key(value, path)),
        _ => false,
    }
}

fn toml_table_has_sensitive_key(table: &dyn TableLike, path: &mut Vec<String>) -> bool {
    table.iter().any(|(key, child)| {
        path.push(key.to_owned());
        let found = sensitive_path(path) || toml_has_sensitive_key(child, path);
        path.pop();
        found
    })
}

fn sensitive_path(path: &[String]) -> bool {
    if path.len() >= 2 && path[0] == "shell_environment_policy" && path[1] == "set" {
        return true;
    }
    path.iter().any(|part| {
        let key = part.to_lowercase().replace('-', "_");
        matches!(
            key.as_str(),
            "env" | "headers" | "http_headers" | "httpheaders"
        ) || [
            "token",
            "secret",
            "password",
            "api_key",
            "apikey",
            "authorization",
        ]
        .iter()
        .any(|word| key.contains(word))
    })
}

fn preset(
    key: &str,
    label: &str,
    description: &str,
    kind: Kind,
    suggestions: &'static str,
) -> Field {
    Field {
        path: catalog::key_path(key),
        label: label.into(),
        description: description.into(),
        kind: kind.clone(),
        suggestions,
        value: None,
        common: true,
        choices: Vec::new(),
        custom: true,
        scope: "",
        source: "",
        default_value: "",
        read_only: None,
        initial: String::new(),
        template: false,
        group: false,
        tree_prefix: String::new(),
        retired: false,
        deprecated: false,
        status_reason: None,
        status_source: None,
        alias_of: None,
        sensitive: false,
    }
}

fn extra(path: Vec<String>, value: String, kind: Kind) -> Field {
    Field {
        label: path.last().cloned().unwrap_or_default(),
        path,
        description: "ファイル内の追加設定。キーと値は元の形式のまま保持されます。".into(),
        kind: kind.clone(),
        suggestions: "",
        value: Some(value),
        common: false,
        choices: if kind == Kind::Bool {
            vec![Json::Bool(true), Json::Bool(false)]
        } else {
            Vec::new()
        },
        custom: kind != Kind::Bool,
        scope: "ファイル内の追加設定",
        source: "",
        default_value: "",
        read_only: None,
        initial: String::new(),
        template: false,
        group: false,
        tree_prefix: String::new(),
        retired: false,
        deprecated: false,
        status_reason: None,
        status_source: None,
        alias_of: None,
        sensitive: false,
    }
}

fn get_value(parsed: &Parsed, path: &[String]) -> Option<String> {
    match parsed {
        Parsed::Json(root) => {
            let mut item = root;
            for key in path {
                item = item.get(key)?;
            }
            Some(match item {
                Json::String(value) => value.clone(),
                _ => serde_json::to_string_pretty(item).ok()?,
            })
        }
        Parsed::Toml(root) => {
            let mut item = root.as_item();
            for key in path {
                item = item.get(key)?;
            }
            Some(toml_display(item))
        }
    }
}

/// 現在の値が文字列なら、構造化された値の入力欄に出す表記を返す。`get_value` は文字列の
/// 中身だけを返すため、JSON は引用符付きの文字列、TOML は外側の装飾を除いた元の表記にする。
pub fn string_literal(parsed: &Parsed, path: &[String]) -> Option<String> {
    match parsed {
        Parsed::Json(root) => path
            .iter()
            .try_fold(root, |item, key| item.get(key))
            .filter(|value| value.is_string())
            .and_then(|value| serde_json::to_string(value).ok()),
        Parsed::Toml(root) => {
            let mut value = path
                .iter()
                .try_fold(root.as_item(), |item, key| item.get(key))?
                .as_value()
                .filter(|value| value.is_str())?
                .clone();
            value.decor_mut().clear();
            Some(value.to_string())
        }
    }
}

fn toml_display(item: &toml_edit::Item) -> String {
    if let Some(value) = item.as_value() {
        if let Some(text) = value.as_str() {
            return text.into();
        }
        let mut value = value.clone();
        value.decor_mut().clear();
        value.to_string()
    } else {
        item.to_string().trim().into()
    }
}

struct FieldPaths {
    exact: HashMap<Vec<String>, usize>,
    parents: HashSet<Vec<String>>,
    templates: HashMap<usize, Vec<usize>>,
}

impl FieldPaths {
    fn new(fields: &[Field]) -> Self {
        let mut paths = Self {
            exact: HashMap::with_capacity(fields.len()),
            parents: HashSet::new(),
            templates: HashMap::new(),
        };
        for (index, field) in fields.iter().enumerate() {
            paths.exact.insert(field.path.clone(), index);
            for length in 1..field.path.len() {
                paths.parents.insert(field.path[..length].to_vec());
            }
            if field.template {
                paths
                    .templates
                    .entry(field.path.len())
                    .or_default()
                    .push(index);
            }
        }
        paths
    }
}

fn collect_json(value: &Json, prefix: &[String], fields: &mut Vec<Field>, paths: &FieldPaths) {
    let Some(object) = value.as_object() else {
        return;
    };
    for (key, value) in object {
        let mut path = prefix.to_vec();
        path.push(key.clone());
        if let Some(&index) = paths.exact.get(&path) {
            if fields[index].disabled_reason().is_none()
                && value.is_object()
                && paths.parents.contains(&path)
            {
                collect_json(value, &path, fields, paths);
            }
            continue;
        }
        if paths.parents.contains(&path) && value.is_object() {
            collect_json(value, &path, fields, paths);
        } else {
            let kind = match value {
                Json::String(_) => Kind::String,
                Json::Bool(_) => Kind::Bool,
                _ => Kind::Raw,
            };
            let text = value
                .as_str()
                .map(String::from)
                .unwrap_or_else(|| serde_json::to_string_pretty(value).unwrap_or_default());
            append_extra(fields, path, text, kind, paths);
        }
    }
}

fn collect_toml(
    table: &dyn TableLike,
    prefix: &[String],
    fields: &mut Vec<Field>,
    paths: &FieldPaths,
) {
    for (key, value) in table.iter() {
        let mut path = prefix.to_vec();
        path.push(key.into());
        if let Some(&index) = paths.exact.get(&path) {
            // 旧 profiles 表など、参照専用の項目を編集可能な追加設定に分解しない。
            if fields[index].disabled_reason().is_none()
                && let Some(table) = value.as_table_like()
            {
                collect_toml(table, &path, fields, paths);
            }
            continue;
        }
        if let Some(table) = value.as_table_like().filter(|table| !table.is_empty()) {
            collect_toml(table, &path, fields, paths);
        } else {
            let kind = if value.is_str() {
                Kind::String
            } else if value.is_bool() {
                Kind::Bool
            } else if value.is_array_of_tables() || value.is_table() {
                Kind::Document
            } else {
                Kind::Raw
            };
            let text = toml_display(value);
            append_extra(fields, path, text, kind, paths);
        }
    }
}

fn append_extra(
    fields: &mut Vec<Field>,
    path: Vec<String>,
    text: String,
    kind: Kind,
    paths: &FieldPaths,
) {
    let template = paths
        .templates
        .get(&path.len())
        .into_iter()
        .flatten()
        .map(|&index| &fields[index])
        .find(|field| {
            field
                .path
                .iter()
                .zip(&path)
                .all(|(expected, actual)| catalog::segment_matches(expected, actual))
        });
    let field = if let Some(template) = template {
        let mut field = template.clone();
        field.path = path;
        field.value = Some(text);
        field.template = false;
        // 実際の値がテーブルやテーブルの配列なら、テンプレートの型より優先して全体編集にする。
        if kind == Kind::Document {
            field.kind = Kind::Document;
        }
        field
    } else {
        extra(path, text, kind)
    };
    fields.push(field);
}

#[derive(Default)]
struct SettingNode {
    field: Option<Field>,
    children: Vec<(String, SettingNode)>,
    child_indexes: HashMap<String, usize>,
}

impl SettingNode {
    fn insert(&mut self, field: Field) {
        let mut node = self;
        for component in &field.path {
            // 並び順はVecで保ち、構築中の同階層の検索には索引を使う。
            let index = if let Some(&index) = node.child_indexes.get(component) {
                index
            } else {
                let index = node.children.len();
                node.children.push((component.clone(), Self::default()));
                node.child_indexes.insert(component.clone(), index);
                index
            };
            node = &mut node.children[index].1;
        }
        node.field = Some(field);
    }

    fn retain_matches(&mut self, query: &str) -> bool {
        // 親が一致したら子も含める。子が一致したら親を残し、実在する親項目の
        // 編集用メタデータも保持する。
        if self
            .field
            .as_ref()
            .is_some_and(|field| field.matches_query(query))
        {
            return true;
        }
        self.children
            .retain_mut(|(_, child)| child.retain_matches(query));
        !self.children.is_empty()
    }
}

pub fn hierarchy(fields: Vec<Field>, provider: Provider, query: &str) -> Vec<Field> {
    // 警告の行は完全なキーで冒頭に並べる。通常の行だけを階層に入れる。
    let mut rows = Vec::with_capacity(fields.len());
    let mut deprecated = Vec::new();
    let mut root = SettingNode::default();
    for field in fields {
        if !field.retired && !field.deprecated {
            root.insert(field);
        } else if field.matches_query(query) {
            if field.retired {
                rows.push(field);
            } else {
                deprecated.push(field);
            }
        }
    }
    rows.extend(deprecated);
    root.children
        .retain_mut(|(_, node)| node.retain_matches(query));
    flatten_tree(root.children, &mut Vec::new(), "", &mut rows, provider);
    rows
}

fn flatten_tree(
    nodes: Vec<(String, SettingNode)>,
    path: &mut Vec<String>,
    indent: &str,
    rows: &mut Vec<Field>,
    provider: Provider,
) {
    let count = nodes.len();
    for (index, (name, node)) in nodes.into_iter().enumerate() {
        path.push(name);
        let last = index + 1 == count;
        let root = path.len() == 1;
        let mut field = node.field.unwrap_or_else(|| {
            let key = catalog::key_text(path);
            let (label, _) = catalog::help(provider, &key);
            let mut group = preset(
                &key,
                &label,
                "関連する設定をまとめた表示用のグループです。子項目を選択して編集してください。",
                Kind::Document,
                "",
            );
            group.path = path.clone();
            group.group = true;
            group.read_only =
                Some("表示用のグループです。子項目を選択して編集してください。".into());
            group
        });
        field.tree_prefix = if root {
            String::new()
        } else {
            format!("{indent}{}", if last { "└─ " } else { "├─ " })
        };
        rows.push(field);
        let child_indent = if root {
            String::new()
        } else {
            format!("{indent}{}", if last { "   " } else { "│  " })
        };
        flatten_tree(node.children, path, &child_indent, rows, provider);
        path.pop();
    }
}
