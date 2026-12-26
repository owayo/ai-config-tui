use std::path::PathBuf;

use anyhow::{Result, bail, ensure};
use serde_json::Value as Json;
use toml_edit::{DocumentMut, Item, TableLike, Value as Toml};

use crate::{profile::Provider, storage::Snapshot};

#[derive(Clone, Debug)]
pub enum Parsed {
    Json(Json),
    Toml(DocumentMut),
}

pub struct Config {
    pub snapshot: Snapshot,
    pub provider: Provider,
    pub original: String,
    pub text: String,
    pub parsed: Option<Parsed>,
    pub error: Option<String>,
    history: Vec<String>,
}

impl Config {
    pub fn load(path: PathBuf, provider: Provider, state_dir: PathBuf) -> Result<Self> {
        let snapshot = Snapshot::load(path, state_dir)?;
        let text = snapshot
            .text()?
            .unwrap_or(match provider {
                Provider::Claude => "{}\n",
                Provider::Codex => "",
            })
            .to_owned();
        let parsed = parse(provider, &text);
        let error = parsed.as_ref().err().map(ToString::to_string);
        Ok(Self {
            snapshot,
            provider,
            original: text.clone(),
            text,
            parsed: parsed.ok(),
            error,
            history: Vec::new(),
        })
    }
    pub fn dirty(&self) -> bool {
        self.text != self.original
    }

    pub fn matches_choice(&self, path: &[String], value: &Json) -> bool {
        match &self.parsed {
            Some(Parsed::Json(root)) => {
                path.iter().try_fold(root, |item, key| item.get(key)) == Some(value)
            }
            Some(Parsed::Toml(root)) => {
                let Some(item) = path
                    .iter()
                    .try_fold(root.as_item(), |item, key| item.get(key))
                else {
                    return false;
                };
                match value {
                    Json::String(value) => item.as_str() == Some(value),
                    Json::Bool(value) => item.as_bool() == Some(*value),
                    Json::Number(value) if value.is_f64() => item.as_float() == value.as_f64(),
                    Json::Number(value) => {
                        item.as_integer().is_some_and(|n| Some(n) == value.as_i64())
                    }
                    // 日時・テーブル・配列は、単一値の候補との照合対象にしない。
                    _ => false,
                }
            }
            None => false,
        }
    }

    pub fn replace(&mut self, text: String) -> Result<()> {
        // 書き出し (serde_json・toml_edit) と全体編集は LF で行を分ける。改行がすべて
        // CRLF のファイルでは、触っていない行の改行まで書き換えないよう CRLF に戻す。
        let text = if uses_crlf(&self.text) {
            to_crlf(&text)
        } else {
            text
        };
        let parsed = parse(self.provider, &text)?;
        if text == self.text {
            return Ok(());
        }
        self.history.push(self.text.clone());
        if self.history.len() > 30 {
            self.history.remove(0);
        }
        self.text = text;
        self.parsed = Some(parsed);
        self.error = None;
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.history.pop() else {
            return false;
        };
        let parsed = parse(self.provider, &previous);
        self.error = parsed.as_ref().err().map(ToString::to_string);
        self.parsed = parsed.ok();
        self.text = previous;
        true
    }

    pub fn set(&mut self, path: &[String], value: &str, plain_string: bool) -> Result<()> {
        let mut parsed = self
            .parsed
            .clone()
            .ok_or_else(|| anyhow::anyhow!("全体編集で構文を修正してください"))?;
        // 文字列は LF で編集する。元の値の改行がすべて CRLF なら、反映する値も CRLF に戻す。
        let restored = (plain_string && self.string_uses_crlf(path)).then(|| to_crlf(value));
        let value = restored.as_deref().unwrap_or(value);
        match &mut parsed {
            Parsed::Json(root) => {
                let value = if plain_string {
                    Json::String(value.into())
                } else {
                    serde_json::from_str(value).map_err(|error| json_error(value, error))?
                };
                set_json(root, path, Some(value))?;
            }
            Parsed::Toml(root) => {
                let value: Toml = if plain_string {
                    Toml::from(value)
                } else {
                    let fragment = format!("value = {value}");
                    let parsed = fragment
                        .parse::<DocumentMut>()
                        .map_err(|_| anyhow::anyhow!("TOMLの値として読み取れません"))?;
                    ensure!(parsed.as_table().len() == 1, "値を1つだけ入力してください");
                    parsed
                        .get("value")
                        .and_then(Item::as_value)
                        .cloned()
                        .ok_or_else(|| anyhow::anyhow!("TOMLの値を入力してください"))?
                };
                // 同じ型・同じ内容なら、引用符やエスケープの表記を書き換えずに文書を残す。
                if path
                    .iter()
                    .try_fold(root.as_item(), |item, key| item.get(key))
                    .and_then(Item::as_value)
                    .is_some_and(|current| same_scalar(current, &value))
                {
                    return Ok(());
                }
                let value = match value.as_str() {
                    Some(text) if plain_string && uses_crlf(&self.text) => crlf_toml_string(text)?,
                    _ => value,
                };
                let _ = set_toml(root.as_table_mut(), path, Some(value))?;
            }
        }
        self.apply_edit(parsed)
    }

    /// 文字列の値の改行がすべて CRLF か。入力欄を LF で開くかどうかの判定にも使う。
    /// 単独の CR が混ざる値は、LF にそろえると元へ戻せないので含めない。
    pub fn string_uses_crlf(&self, path: &[String]) -> bool {
        match &self.parsed {
            Some(Parsed::Json(root)) => path
                .iter()
                .try_fold(root, |item, key| item.get(key))
                .and_then(Json::as_str),
            Some(Parsed::Toml(root)) => path
                .iter()
                .try_fold(root.as_item(), |item, key| item.get(key))
                .and_then(Item::as_str),
            None => None,
        }
        .is_some_and(|value| uses_crlf(value) && !value.replace("\r\n", "").contains('\r'))
    }

    pub fn remove(&mut self, path: &[String]) -> Result<()> {
        let mut parsed = self
            .parsed
            .clone()
            .ok_or_else(|| anyhow::anyhow!("全体編集で構文を修正してください"))?;
        match &mut parsed {
            Parsed::Json(root) => set_json(root, path, None)?,
            Parsed::Toml(root) => {
                if let Some(comments) = set_toml(root.as_table_mut(), path, None)? {
                    let trailing = root.trailing().as_str().unwrap_or("");
                    root.set_trailing(format!("{comments}{trailing}"));
                }
            }
        }
        self.apply_edit(parsed)
    }

    fn apply_edit(&mut self, parsed: Parsed) -> Result<()> {
        if matches!((&self.parsed, &parsed), (Some(Parsed::Json(before)), Parsed::Json(after)) if before == after)
        {
            return Ok(());
        }
        self.replace(render(&parsed, &self.text)?)
    }

    pub fn save(&mut self) -> Result<Option<PathBuf>> {
        parse(self.provider, &self.text)?;
        if !self.dirty() {
            return Ok(None);
        }
        let backup = self.snapshot.save(&self.text)?;
        self.original = self.text.clone();
        Ok(backup)
    }
}

/// 改行がすべて CRLF か。改行のない文や、LF が混ざる文では false。
pub fn uses_crlf(text: &str) -> bool {
    text.contains("\r\n") && text.matches('\n').count() == text.matches("\r\n").count()
}

fn to_crlf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

pub fn parse(provider: Provider, text: &str) -> Result<Parsed> {
    match provider {
        Provider::Claude => {
            let value: Json =
                serde_json::from_str(text).map_err(|error| json_error(text, error))?;
            ensure!(
                value.is_object(),
                "JSONの最上位はオブジェクトにしてください"
            );
            Ok(Parsed::Json(value))
        }
        Provider::Codex => text
            .parse::<DocumentMut>()
            .map(Parsed::Toml)
            .map_err(|error| {
                let offset = error
                    .span()
                    .map(|span| span.start)
                    .unwrap_or(0)
                    .min(text.len());
                let prefix = &text[..text.floor_char_boundary(offset)];
                let line = prefix.bytes().filter(|&byte| byte == b'\n').count() + 1;
                let column = prefix
                    .rsplit('\n')
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .count()
                    + 1;
                anyhow::anyhow!("TOMLの構文が不正です（{line}行 {column}列）")
            }),
    }
}

/// serde_json の列は行頭からのバイト数なので、TOML と同じく文字数に直す。
fn json_error(text: &str, error: serde_json::Error) -> anyhow::Error {
    let column =
        text.split('\n')
            .nth(error.line().saturating_sub(1))
            .map_or(error.column(), |line| {
                let end = line.ceil_char_boundary(error.column().min(line.len()));
                line[..end].chars().count()
            });
    anyhow::anyhow!("JSONの構文が不正です（{}行 {column}列）", error.line())
}

fn render(parsed: &Parsed, previous: &str) -> Result<String> {
    Ok(match parsed {
        Parsed::Json(value) => format!("{}\n", serde_json::to_string_pretty(value)?),
        Parsed::Toml(value) => {
            // toml_edit は先頭の BOM を読み飛ばし、末尾に改行を補う。
            // 項目編集では元の形式を保つ。全体編集はこの処理を通らない。
            let mut text = value.to_string();
            if previous.starts_with('\u{feff}') && !text.starts_with('\u{feff}') {
                text.insert(0, '\u{feff}');
            }
            if !previous.is_empty() && !previous.ends_with('\n') && text.ends_with('\n') {
                text.pop();
            }
            text
        }
    })
}

fn set_json(root: &mut Json, path: &[String], value: Option<Json>) -> Result<()> {
    let (key, rest) = path
        .split_first()
        .ok_or_else(|| anyhow::anyhow!("設定キーがありません"))?;
    let object = root
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("親の設定値がオブジェクトではありません"))?;
    if rest.is_empty() {
        if let Some(value) = value {
            object.insert(key.clone(), value);
        } else {
            object.shift_remove(key);
        }
    } else {
        if !object.contains_key(key) {
            if value.is_none() {
                return Ok(());
            }
            object.insert(key.clone(), Json::Object(Default::default()));
        }
        set_json(object.get_mut(key).expect("key exists"), rest, value)?;
    }
    Ok(())
}

/// 改行がすべて CRLF の文書に入れる文字列。書き出しで LF は CRLF に変わるため、複数行の表記で
/// 内容が変わらないのは、改行がすべて CRLF の値だけ。ほかの値は 1 行のエスケープ表記にする。
fn crlf_toml_string(value: &str) -> Result<Toml> {
    if !value.contains('\n') {
        return Ok(Toml::from(value));
    }
    if uses_crlf(value) {
        return Ok(Toml::from(value.replace("\r\n", "\n")));
    }
    // JSON の文字列は、エスケープされない DEL を除けば TOML の基本文字列としても読める。
    Ok(serde_json::to_string(value)?
        .replace('\u{7f}', "\\u007F")
        .parse()?)
}

/// 単一の値どうしが同じ型・同じ内容か。表記 (引用符・エスケープ・数値の書き方) は比べない。
/// 配列とインラインテーブルは、中の書式やコメントの変更も反映するため対象にしない。
fn same_scalar(current: &Toml, new: &Toml) -> bool {
    match (current, new) {
        (Toml::String(current), Toml::String(new)) => current.value() == new.value(),
        (Toml::Integer(current), Toml::Integer(new)) => current.value() == new.value(),
        (Toml::Float(current), Toml::Float(new)) => {
            current.value().to_bits() == new.value().to_bits()
        }
        (Toml::Boolean(current), Toml::Boolean(new)) => current.value() == new.value(),
        (Toml::Datetime(current), Toml::Datetime(new)) => current.value() == new.value(),
        _ => false,
    }
}

fn set_toml(
    table: &mut dyn TableLike,
    path: &[String],
    value: Option<Toml>,
) -> Result<Option<String>> {
    let (key, rest) = path
        .split_first()
        .ok_or_else(|| anyhow::anyhow!("設定キーがありません"))?;
    if rest.is_empty() {
        if let Some(mut value) = value {
            if let Some(previous) = table.get(key).and_then(Item::as_value) {
                *value.decor_mut() = previous.decor().clone();
            }
            if let Some(item) = table.get_mut(key) {
                let mut comments = String::new();
                push_item_header_comments(item, &mut comments);
                *item = Item::Value(value);
                if !comments.is_empty()
                    && let Some(mut key) = table.key_mut(key)
                {
                    let decor = key.leaf_decor_mut();
                    let prefix = decor
                        .prefix()
                        .and_then(|prefix| prefix.as_str())
                        .unwrap_or("");
                    decor.set_prefix(format!("{prefix}{comments}"));
                }
            } else {
                table.insert(key, Item::Value(value));
            }
        } else {
            return Ok(remove_toml_key(table, key));
        }
    } else {
        if !table.contains_key(key) {
            if value.is_none() {
                return Ok(None);
            }
            let mut nested = toml_edit::Table::new();
            nested.set_implicit(true);
            table.insert(key, Item::Table(nested));
        }
        let Some(nested) = table.get_mut(key).and_then(Item::as_table_like_mut) else {
            bail!("親の設定値がテーブルではありません");
        };
        return set_toml(nested, rest, value);
    }
    Ok(None)
}

/// 移し先のないコメントは呼び出し元へ返し、文書の末尾に残す。
fn remove_toml_key(table: &mut dyn TableLike, key: &str) -> Option<String> {
    let index = table.iter().position(|(name, _)| name == key)?;
    let mut comments = table
        .key(key)
        .and_then(|key| key.leaf_decor().prefix())
        .and_then(|prefix| prefix.as_str())
        .filter(|prefix| prefix.contains('#'))
        .unwrap_or("")
        .to_owned();
    let removed = table.remove(key)?;
    match &removed {
        Item::Value(value) => push_comments(value.decor(), false, &mut comments),
        item => push_item_header_comments(item, &mut comments),
    }
    if comments.is_empty() {
        return None;
    }
    if let Some((mut key, item)) = table.iter_mut().nth(index) {
        let decor = match item {
            // ドット付きキーの前置きは末尾のキーに付くので、親のキーに足しても書き出されない。
            Item::Value(Toml::InlineTable(table)) if table.is_dotted() => None,
            Item::Value(_) => Some(key.leaf_decor_mut()),
            Item::Table(table) if !table.is_implicit() && !table.is_dotted() => {
                Some(table.decor_mut())
            }
            _ => None,
        };
        if let Some(decor) = decor {
            let rest = decor
                .prefix()
                .and_then(|prefix| prefix.as_str())
                .unwrap_or("");
            decor.set_prefix(format!("{comments}{rest}"));
            return None;
        }
    }
    Some(comments)
}

/// テーブルやテーブルの配列を置き換えるときも、見出しと配下の設定のコメントを残す。
fn push_item_header_comments(item: &Item, comments: &mut String) {
    match item {
        Item::Table(table) => push_header_comments(table, comments),
        Item::ArrayOfTables(array) => {
            for table in array.iter() {
                push_header_comments(table, comments);
            }
        }
        _ => {}
    }
}

fn push_header_comments(table: &toml_edit::Table, comments: &mut String) {
    push_comments(table.decor(), true, comments);
    for (name, item) in table.iter() {
        if let Item::Value(value) = item {
            // 直前のコメントはキーに、行末のコメントは値に付いている。
            if let Some(key) = table.key(name) {
                push_comments(key.leaf_decor(), true, comments);
            }
            push_comments(value.decor(), false, comments);
        } else {
            push_item_header_comments(item, comments);
        }
    }
}

/// 装飾のうちコメントを含む部分を集める。値の前置きは `=` の後の空白なので、
/// 見出しを持つテーブルだけ前置きも集める。
fn push_comments(decor: &toml_edit::Decor, prefix: bool, comments: &mut String) {
    if prefix
        && let Some(prefix) = decor
            .prefix()
            .and_then(|prefix| prefix.as_str())
            .filter(|prefix| prefix.contains('#'))
    {
        comments.push_str(prefix);
    }
    if let Some(suffix) = decor
        .suffix()
        .and_then(|suffix| suffix.as_str())
        .filter(|suffix| suffix.contains('#'))
    {
        comments.push_str(suffix);
        if !comments.ends_with('\n') {
            comments.push('\n');
        }
    }
}
