use crate::{
    catalog,
    document::{Config, Parsed},
    profile::Provider,
};
use indexmap::IndexMap;
use serde_json::Value as Json;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock},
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
pub struct FieldInfo {
    pub path: Vec<String>,
    pub label: String,
    pub description: String,
    pub choices: Vec<Json>,
    pub read_only: Option<String>,
    pub initial: String,
}

#[derive(Clone, Debug)]
pub struct Field {
    // パスや説明、候補の複製は具体名の展開や候補の追加が必要な行に限る。
    info: Arc<FieldInfo>,
    pub kind: Kind,
    pub suggestions: &'static str,
    pub value: Option<String>,
    pub common: bool,
    pub custom: bool,
    pub scope: &'static str,
    pub source: &'static str,
    pub default_value: &'static str,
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

impl std::ops::Deref for Field {
    type Target = FieldInfo;

    fn deref(&self) -> &Self::Target {
        &self.info
    }
}

impl Field {
    /// 表示・検索・名前の辞書の参照に使う正規表記のキー。編集には `path` を使う。
    pub fn key(&self) -> String {
        catalog::key_text(&self.path)
    }
    pub fn display_value(&self) -> String {
        let value = self.value.as_deref().unwrap_or("未設定");
        value.replace("\r\n", "\n").replace('\n', " ")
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
    /// 値を入れ、実際の型に合わせて編集の方法を決める。テーブルは定義の型によらず全体編集に
    /// する。文字列の項目に別の型の値が入っていれば、その表記のまま編集する。文字列として
    /// 開くと、変えずに反映しただけで型が変わる。
    fn set_value(&mut self, value: String, actual: Kind) {
        self.value = Some(value);
        if actual == Kind::Document {
            self.kind = Kind::Document;
        } else if self.kind == Kind::String && actual != Kind::String {
            self.kind = Kind::Raw;
        }
    }
}

// 同梱データだけから作る。プロファイルの値や独自の候補、マスクの状態は共有しない。
struct Definitions {
    fields: Vec<Field>,
    paths: FieldPaths,
}

impl Definitions {
    fn bundled(provider: Provider) -> &'static Self {
        static CLAUDE: LazyLock<Definitions> = LazyLock::new(|| definitions(Provider::Claude));
        static CODEX: LazyLock<Definitions> = LazyLock::new(|| definitions(Provider::Codex));
        match provider {
            Provider::Claude => &CLAUDE,
            Provider::Codex => &CODEX,
        }
    }
}

fn definitions(provider: Provider) -> Definitions {
    // よく使う設定は、ここで型と入力の例だけを決める。名前と説明は、公式資料で確かめて
    // 管理している同梱の日本語の説明 (data/settings-help.ja.json) から引き、ほかの
    // 設定と同じ文言を表示・検索する。
    let common = |key: &str, kind: Kind, suggestions: &'static str| {
        let (label, description) = catalog::help(provider, key);
        preset(
            catalog::key_path(key),
            label,
            description,
            kind,
            suggestions,
        )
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
                catalog::key_path(&entry.key),
                label,
                description,
                entry.kind.clone(),
                &entry.type_name,
            ));
            fields.last_mut().expect("field was pushed")
        };
        field.kind = entry.kind.clone();
        let info = Arc::make_mut(&mut field.info);
        info.choices = entry.choices.clone();
        info.read_only = entry.read_only.clone();
        info.initial = entry.initial.clone();
        field.custom = entry.custom;
        field.scope = &entry.scope;
        field.source = &entry.source;
        field.default_value = &entry.default;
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
    let definitions = Definitions::bundled(config.provider);
    let mut fields = definitions.fields.clone();
    if let Some(parsed) = &config.parsed {
        for field in &mut fields {
            load_value(parsed, field);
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
                    Arc::make_mut(&mut field.info).choices.push(name);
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
    if path
        .windows(2)
        .any(|pair| pair[0] == "shell_environment_policy" && pair[1] == "set")
    {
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
    path: Vec<String>,
    label: String,
    description: String,
    kind: Kind,
    suggestions: &'static str,
) -> Field {
    Field {
        info: Arc::new(FieldInfo {
            path,
            label,
            description,
            choices: Vec::new(),
            read_only: None,
            initial: String::new(),
        }),
        kind,
        suggestions,
        value: None,
        common: true,
        custom: true,
        scope: "",
        source: "",
        default_value: "",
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
    let label = path.last().cloned().unwrap_or_default();
    let mut field = preset(
        path,
        label,
        "ファイル内の追加設定。キーと値は元の形式のまま保持されます。".into(),
        kind,
        "",
    );
    field.value = Some(value);
    field.common = false;
    field.scope = "ファイル内の追加設定";
    if field.kind == Kind::Bool {
        Arc::make_mut(&mut field.info).choices = vec![Json::Bool(true), Json::Bool(false)];
        field.custom = false;
    }
    field
}

fn load_value(parsed: &Parsed, field: &mut Field) {
    match parsed {
        Parsed::Json(root) => {
            if let Some(item) = field.path.iter().try_fold(root, |item, key| item.get(key)) {
                field.set_value(json_display(item), json_kind(item));
            }
        }
        Parsed::Toml(root) => {
            if let Some(item) = field
                .path
                .iter()
                .try_fold(root.as_item(), |item, key| item.get(key))
            {
                // 参照専用の表は子の行を出さないので、子の表も見出し付きで値に含める。
                // Table の Display は直下の値しか書かない。
                let value = match item.as_table() {
                    Some(table) if field.disabled_reason().is_some() => {
                        let mut table = table.clone();
                        // ドット付きキーの表は、文書の根にすると書き出されない。
                        table.set_dotted(false);
                        let text = toml_edit::DocumentMut::from(table).to_string();
                        text.trim().into()
                    }
                    _ => toml_display(item),
                };
                field.set_value(value, toml_kind(item));
            }
        }
    }
}

fn json_kind(value: &Json) -> Kind {
    match value {
        Json::String(_) => Kind::String,
        Json::Bool(_) => Kind::Bool,
        _ => Kind::Raw,
    }
}

/// テーブルの配列も全体編集にし、インラインの配列に書き直さない。
fn toml_kind(item: &toml_edit::Item) -> Kind {
    if item.is_str() {
        Kind::String
    } else if item.is_bool() {
        Kind::Bool
    } else if item.is_table() || item.is_array_of_tables() {
        Kind::Document
    } else {
        Kind::Raw
    }
}

fn json_display(value: &Json) -> String {
    value
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| serde_json::to_string_pretty(value).unwrap_or_default())
}

/// 一覧では文字列の中身だけを表示する。構造化された値の入力欄では、JSON は
/// 引用符付きの文字列、TOML は外側の装飾を除いた元の表記にする。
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
    /// 最上位のキーと部品の数で分けた、テンプレートの定義の位置。
    templates: HashMap<String, HashMap<usize, Vec<usize>>>,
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
                // 最上位のキーはどの定義でも固定の名前なので、照合する範囲を先に絞れる。
                debug_assert!(!catalog::is_template_part(&field.path[0]));
                paths
                    .templates
                    .entry(field.path[0].clone())
                    .or_default()
                    .entry(field.path.len())
                    .or_default()
                    .push(index);
            }
        }
        paths
    }

    /// 具体名のパスに対応するテンプレートの定義を、同じ並びの `fields` から探す。
    fn template<'a>(&self, path: &[String], fields: &'a [Field]) -> Option<&'a Field> {
        self.templates
            .get(path.first()?)?
            .get(&path.len())?
            .iter()
            .map(|&index| &fields[index])
            .find(|field| {
                field
                    .path
                    .iter()
                    .zip(path)
                    .all(|(expected, actual)| catalog::segment_matches(expected, actual))
            })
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
            append_extra(fields, path, json_display(value), json_kind(value), paths);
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
            append_extra(fields, path, toml_display(value), toml_kind(value), paths);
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
    let field = if let Some(template) = paths.template(&path, fields) {
        let mut field = template.clone();
        Arc::make_mut(&mut field.info).path = path;
        field.set_value(text, kind);
        field.template = false;
        field
    } else {
        extra(path, text, kind)
    };
    fields.push(field);
}

#[derive(Default)]
struct SettingNode {
    field: Option<Field>,
    children: IndexMap<String, SettingNode>,
}

impl SettingNode {
    fn insert(&mut self, field: Field) {
        let mut node = self;
        for component in &field.path {
            // 最初に現れた順を保ち、同じ親の子を一か所にまとめる。
            node = node.children.entry(component.clone()).or_default();
        }
        node.field = Some(field);
    }

    /// この階層のパス。行がない階層にも、行を持つ子孫が必ずある。
    fn path(&self, depth: usize) -> &[String] {
        match &self.field {
            Some(field) => &field.path[..depth],
            None => self
                .children
                .values()
                .next()
                .map_or(&[], |child| child.path(depth)),
        }
    }

    fn retain_matches(&mut self, depth: usize, provider: Provider, query: &str) -> bool {
        // 親が一致したら子も含める。子が一致したら親を残し、実在する親項目の
        // 編集用メタデータも保持する。行がない具体名の表は、テンプレートの名称と説明で照合する。
        let definition = match &self.field {
            Some(field) => Some(field),
            None => named_template(self.path(depth), provider),
        };
        if definition.is_some_and(|field| field.matches_query(query)) {
            return true;
        }
        self.children
            .retain(|_, child| child.retain_matches(depth + 1, provider, query));
        !self.children.is_empty()
    }
}

/// 具体名の表に対応する、名称と説明を登録したテンプレートの定義。登録していない
/// テンプレートの合成名は具体名を含まず、見分けられないので使わない。
fn named_template(path: &[String], provider: Provider) -> Option<&'static Field> {
    let definitions = Definitions::bundled(provider);
    definitions
        .paths
        .template(path, &definitions.fields)
        .filter(|field| !field.description.is_empty())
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
    if !query.is_empty() {
        root.children
            .retain(|_, node| node.retain_matches(1, provider, query));
    }
    flatten_tree(root.children, &mut Vec::new(), "", &mut rows, provider);
    rows
}

fn flatten_tree(
    nodes: IndexMap<String, SettingNode>,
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
            let (label, description) = match named_template(path, provider) {
                Some(template) => (template.label.clone(), template.description.clone()),
                None => (
                    catalog::help(provider, &catalog::key_text(path)).0,
                    "関連する設定をまとめた階層です。".into(),
                ),
            };
            let mut group = preset(path.clone(), label, description, Kind::Document, "");
            group.group = true;
            Arc::make_mut(&mut group.info).read_only =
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
