# ai-config-tui — エージェント向けガイド

このリポジトリで作業する AI エージェント (と人間の開発者) 向けの案内。利用者向けの説明は [README.md](README.md) にある (日本語だけで書く。英語版は置かない)。

## プロジェクト概要

ai-config-tui は、Claude Code (`settings.json`) と Codex (`config.toml`) の設定を編集する Rust 製の TUI。設定ディレクトリを「プロファイル」として登録し、切り替えて編集する。画面の文言・CLI のヘルプ・設定の説明はすべて日本語で書く。

通信はしない。公式の設定の一覧と日本語の説明は `data/` の JSON に置き、`include_str!` でバイナリに埋め込む (`src/catalog.rs`)。

設定ファイルの値は自動で書き換えない。未知のキーと TOML のコメントを残し、保存の前に構文と外部からの変更を確かめる。

## 技術スタック

- Rust (edition 2024)。ツールチェーンの版は `mise.toml` が正 (`Cargo.toml` の `rust-version` は mise の rust の `major.minor` にそろえる)
- TUI: `ratatui` + `crossterm`、CLI: `clap`
- 設定ファイル: `serde_json` (`preserve_order` でキーの順を保つ)、`toml_edit` (コメントと書式を保つ)
- カタログの生成器: Python (標準ライブラリだけ) と curl。Python の版も `mise.toml` で固定している

## 構成

| パス | 役割 |
|---|---|
| `src/main.rs` | CLI の定義 (`profile` サブコマンド) と TUI の起動 |
| `src/app.rs` | TUI の状態とキー操作 (フォーカス、モーダル、候補の選択) |
| `src/ui.rs` | 描画 |
| `src/profile.rs` | プロファイルの登録 (`profiles.toml`)、種類の判定、環境変数からの追加 |
| `src/document.rs` | JSON / TOML の読み込み・編集・取り消し・書き出し |
| `src/fields.rs` | 設定の項目の一覧 (カタログと実際のファイルのキーを合わせる)、表示用の値、検索 |
| `src/catalog.rs` | `data/` の 3 つの JSON の読み込みと、キーの正規表記の分割・整形 (`key_path`・`key_text`) |
| `src/storage.rs` | 保存 (外部変更の検査、一時ファイルからの置き換え、バックアップの世代管理、Unix の権限) |
| `src/editor.rs` | テキストの入力欄 |
| `src/tests.rs` | 単体テスト (TUI の描画と操作を含む) |
| `tests/cli.rs` | バイナリを起動する結合テスト |
| `tests/install.rs` | Unix 向けのインストール・削除テスト。保存先名をシェルに解釈させないことも確認する |
| `data/settings-catalog.json` | 公式資料から `make catalog` が作る設定の一覧。手で書き換えない |
| `data/settings-help.ja.json` | 設定の日本語名と説明。手で管理する |
| `data/choice-help.ja.json` | 候補ごとの説明。グループごとに出典の URL を持ち、全体の確認日を `verified_at` に書く |
| `data/confirmed-status.json` | 公式の設定表・スキーマの外 (更新履歴、公開版のソース、関連ページ) で確かめた状態。廃止・非推奨 (`status`)、管理者の要件だけで効く設定 (`access`)、実装が受け付けない候補 (`remove_choices`) を、根拠の URL と確認した版と共に持つ。生成器が読む。手で管理する |
| `data/catalog-supplement.json` | 設定表の見出しの外 (本文の別名、関連ページ、公開版の更新履歴・公式 SDK の型定義) で確かめた設定。生成器がカタログに加える。一覧に載せない設定も、理由と確認した版を付けて `excluded` に書く。手で管理する |
| `scripts/update_catalog.py` | カタログの生成器 (`make catalog` が呼ぶ)。テストは `scripts/test_update_catalog.py` |

## テストとチェック

```bash
make setup         # 初回: mise.toml のツールと依存を入れる
make ci            # CI の quality ジョブと同じ検査 (fmt-check、clippy、カタログ生成器のテスト、cargo test)
make test          # テストだけ (カタログ生成器のテストも含む)
make catalog-test  # カタログ生成器のテストだけ (通信は要らない)
make fmt           # 整形 (ファイルを書き換える)
```

- 変更したら `make ci` を通してから終える
- CI は Linux と macOS で `make ci` を回し、Windows では build のジョブで `cargo test` と `cargo clippy` を直接呼ぶ。`#[cfg(unix)]` で分けたコード (`src/storage.rs` の権限など) を変えたら、Windows 向けの clippy も手元で確かめる

  ```bash
  mise exec -- rustup target add x86_64-pc-windows-msvc
  mise exec -- cargo clippy --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings
  ```

- テストは利用者の設定に触れない。一時ディレクトリを `HOME`・`XDG_CONFIG_HOME`・`XDG_STATE_HOME` に渡し、`CLAUDE_CONFIG_DIR` と `CODEX_HOME` を外す。プロファイルの登録先は `--registry` で一時ディレクトリを指す (`tests/cli.rs`)。Windows の `dirs::home_dir()` は `HOME` を見ないので、パスは引数で渡す作りにする
- 環境変数を使うテストは `Command::env` で子プロセスだけに渡し、テストプロセスの環境を変更しない。環境変数からの追加でも、通常の登録と同じディレクトリ照合を使い、プロファイル名の一意性を保つ
- プロファイルの由来は `ProfileOrigin` で区別し、登録由来だけを保存する。起動時には登録情報の名前を検証し、ディレクトリの不整合は項目を開くときや一覧表示時に検査する。壊れた登録があっても解除できることを保つ
- マスク対象は検索前の設定一覧で判定し、秘密情報を含む親項目にも引き継ぐ。一覧で子の行に分けない値 (配列、テーブルの配列、子の定義がないオブジェクト) は、値の中のキー名でも判定する。`env` や `shell_environment_policy.set` は、旧 `profiles` の下などへ入れ子になっていても同じ扱いにする。JSON の無変更の項目編集では元の書式を保ち、キー削除には順序を保つ API を使う。TOML のキー削除で移し先のないコメントは文書末尾に残す
- 改行がすべて CRLF のファイルは、書き出し (`Config::replace`) で CRLF に戻す。全体編集はそのファイルを LF で開く。改行が混在するファイルは、変えずに反映しても差分が出ないよう、そのまま開く
- TOML の項目編集では先頭の UTF-8 BOM と末尾の改行の有無を保つ。全体編集では入力内容を使う。未設定の候補を再び未設定にするときは文書を書き出さない。
- 文字列の値の中の改行も変えない。改行がすべて CRLF の値は LF で開き、反映するとき (`Config::set`) に CRLF へ戻す。単独の CR が混ざる値は、LF にそろえると元へ戻せないので、そのまま開く。CRLF の TOML に LF や混在した改行を含む値を書くときは、書き出しで CRLF に変わらないよう 1 行のエスケープ表記にする (`crlf_toml_string`)
- 項目の編集方法は、設定済みの値の型で決める (`Field::set_value`)。文字列の設定に配列や数値が入っていれば、JSON・TOML の値として開く。定義の型で開くと、変えずに反映しただけで文字列に変わる
- 行が増減する操作 (取り消し、編集の反映、再読み込み) の後は、`restore_selection` で同じ設定を選び直す。行の番号だけを残すと、続く `Space` や `d` が別の設定に効く
- 文字の幅は、描画と同じ書記素ごとの `cell_width()` で数える。文字列全体や 1 文字ずつの幅を使うと、合成した絵文字や半角カナの濁点で文字が消えたり、カーソルがずれたりする。`unicode-width` はテストだけで使う
- `tests/install.rs` は一時ディレクトリで `make` を動かす。ビルドとツールチェーンの呼び出しを省き、テスト用ファイルのコピー・削除だけを検査する。`INSTALL_PATH` は環境変数でレシピに渡し、シェル内では引用した `$$INSTALL_PATH` を使う
- 設定一覧の性能計測は `mise exec -- cargo test --release --locked benchmark_settings_rows -- --ignored --nocapture` で実行する。各プロバイダーで追加 0 / 1,000 項目を使い、5 回の準備実行後に 25 回計測する。時間の上限は通常のテストに設けない
- 詳細ペインと `i` の全画面表示は同じ `detail_lines` を使い、値のマスクと出典をそろえる。検索でテンプレートが最初に一致した場合は、同じ定義で検索条件にも合う設定済みの具体名があれば、その行を選ぶ。
- 管理者専用・別ファイル向け・テンプレートの参照項目は、詳細欄に使えない操作を案内せず、項目編集・真偽値切り替え・削除の各経路で保護する。参照専用の表を編集可能な追加設定に分解しない。設定済みの廃止・非推奨キーの削除と取り消しは維持する
- TOML の表を削除する場合は、見出しと配下の設定の直前・行末にあるコメントを残す。テーブルの配列や暗黙の親テーブルも検査する

## 設定の説明を足すとき

- 設定の日本語名と説明は `data/settings-help.ja.json`、候補の説明は `data/choice-help.ja.json` に足す。公式資料で確かめた内容だけを書き、推測で補わない。確かめられない候補は説明を登録しない (画面には「説明未登録」と出る)
- よく使う設定 (`src/fields.rs` のプリセット) にも、`data/settings-help.ja.json` の名前と説明を表示する。プリセットには型と入力の例だけを書き、名前や説明の文言を重ねて持たない
- 候補の説明は、プロバイダー・設定のパス・JSON の値と型で照合する。同じ `auto` や `none` でも、設定ごとに意味を書く
- Codex のスキーマでは参照先の型と、`$ref`・`allOf` の隣のプロパティ・既定値も読む。任意名・配列要素・深い子項目をたどり、循環は参照経路で止める。設定表との照合でも `<index>` は配列要素として扱う。スキーマが互換用とする旧値は新規選択の候補から外す
- 公式表の代入例 (`= []` など) をキーに含めない。テーブルで指定する方式名を文字列候補にしない。旧 `profiles` 表の子は展開せず、現行の名前付きレイヤーが別ファイルであることを記録する
- JSON の未知の数値の精度と、TOML の行末コメントを保つ。表示用の値では TOML の外側の装飾を除く。ヘッダー (`headers`・`http_headers`・`httpHeaders`) の値はヘッダー名にかかわらずマスクし、公式定義が数値・真偽値の項目だけを実際の型との一致で除外する
- キーは正規表記で書く。英数字・`_`・`-` だけの部品とテンプレート (`<id>`・`*`・`<Event>[]`) はそのまま、それ以外 (ドットや引用符を含む名前など) は JSON の文字列として引用する (例: `notice."hide_gpt-5.1-codex-max_migration_prompt"`)。カタログ・名前・候補説明のキーはテストがこの表記を確かめる。生成器の `format_key`・`split_key` と `src/catalog.rs` の `key_text`・`key_path` は同じ規則で、片方だけを変えない
- 公式の設定表・スキーマに書かれていない廃止・非推奨は、根拠の URL・効力の始まる版・確認した版を付けて `data/confirmed-status.json` に書く。資料の本文や機能フラグの段階より優先し、資料から消えたキーは前回のカタログの定義を引き継ぐ。点検のたびに見直す
- 同じファイルには、編集の制限も書ける。`access: "requirements_only"` は管理者の要件 (requirements.toml・MDM) でしか効かない設定で、参照表示にする (例: Codex の `features.daemon_updates` は config.toml の値をソースが捨てる)。`remove_choices` は資料の型にはあるが実装が受け付けない候補で、新規選択の候補から外す。外す候補が定義から消えたら生成が止まるので、確かめ直す
- 資料から消えたキーは、生成器が「注意: 公式資料から消えた項目があります」と知らせる。資料から消えただけでは廃止と判断しない。廃止と確かめたら記録し、`data/settings-catalog.json` を消えた項目を含む版 (git の履歴) に戻してから作り直す。書き出した後は、今回のカタログが次の「前回」になるため
- 設定表の見出しの外にある設定は `data/catalog-supplement.json` に書く。公開版の更新履歴や公式 SDK を使うときは、その版で効くファイルと型を確かめる。文字列の固定候補は `choices` に、資料に書かれた既定値は `default` に書く。別名は正規のキーの型・候補・適用範囲を引き継ぎ、アプリはファイルにあるときだけ表示する。資料の見出しに載ったら生成が止まるので、補足から外す
- Claude Code の一覧は、公式 SDK の型定義 (`Settings`) とも照合する。説明できないキーがあると生成が止まるので、効くファイルを確かめ、載せるなら `data/catalog-supplement.json` の `settings` に、載せないなら理由を付けて `excluded` に書く。`CLAUDE_SDK_VERSION` は点検のたびに対象の版へ上げる (SDK の 0.3.358 が Claude Code の 2.1.358 に当たる)。この仕組みにした理由は [ADR 0001](docs/adr/0001-claude-sdk-check.md) にある
- Codex のスキーマは、任意名のキーを `#[serde(flatten)]` で受ける表の値の型を書かない。`scripts/update_catalog.py` の `FLATTENED_TABLES` で補わないと、その下の設定が一覧から漏れる。補った後も、たどれない定義や中身の分からない表が残れば生成が止まるので、公開版のソースで型を確かめて足す
- Codex のモデルは Recommended models とその下の Additional models のカードの `slug` を使う。別の節にある旧モデルを混ぜず、候補外の現在値と自由入力を保つ。スキーマの明示的な `default: null` は既定値の記載なしと区別し、TOML には書かない。互換用の旧値は設定表とスキーマの候補を統合した後で除く
- 一時ディレクトリで候補を生成する場合は、生成器と同じ階層構成で `data/settings-catalog.json`、`data/confirmed-status.json`、`data/catalog-supplement.json` も複製する。前回の定義と照合した上で候補を比較する
- Codex の推論レベルは、公式モデルページの候補を `CODEX_RELEASE` と同じコミットの `codex-rs/models-manager/models.json` に照合する。対応表にないモデルがあれば生成を止め、版と資料を確かめる。自由入力と候補外の現在値は残す（[ADR 0002](docs/adr/0002-codex-reasoning-efforts.md)）。
- Claude Code の既定値が環境によって異なる場合は一つに決めず、条件を日本語の説明にも書く。過去の版の既定値と区別する。
- Codex の機能フラグの段階 (Removed・Deprecated) と旧名は、`scripts/update_catalog.py` の `CODEX_RELEASE` が指すコミットのソースから読む。点検のたびに対象の公開版のタグとコミットへ更新する。公式スキーマの `features` のキーを説明できないとき、資料の本文と段階が食い違うとき、対象の利用者を限ったフラグ (`audience` が `General` 以外) があるときは生成が止まるので、確かめてから版を上げるか `data/confirmed-status.json` に記録する
- Codex の現役の機能フラグは、スキーマで既定値が省略されていれば、公開版の `default_enabled` に直接書かれた真偽値を表示する。OS などで変わる式は評価しない
- 廃止された表の子は、生成器で最上位の廃止項目を `retired_parent` に記録し、一覧では親の行にまとめる。引用されたドットを階層と混同しない。非推奨の親は対象外とする
- 設定一覧の定義と検索用の索引はプロバイダーごとに一度だけ作る。パス・説明・候補などは `Arc<FieldInfo>` で共有し、具体名の展開や候補の追加では `Arc::make_mut` を使う。値・追加のプロバイダー候補・マスク判定はプロファイルごとに計算し、共有しない。階層は `IndexMap` で最初に現れた順を保つ
- 名前付きの表の途中の階層 (`permissions.work.network` など) は、カタログに行がなく表示用のグループになる。名称と説明は、登録済みのテンプレート (`permissions.<name>.network`) から引き、検索でも照合する。登録がなければ、ほかの項目の説明を借りずに具体名入りの合成名にする
- 一部の値だけに付いた注記 (「`friendly` と `pragmatic` はスタイルを選ばない」など) を、設定全体の廃止と扱わない
- `data/settings-catalog.json` は `make catalog` で作り直す (通信が要る)。生成器を変えたら `make catalog-test` を通す

## リリース

リリースは GitHub Actions の **Release** を **Run workflow** で動かす。まず `dry_run` で次の版を確かめる。本番は、そのコミットの `ci.yml` (push の実行) が成功していないと最初のジョブで止まる。版は JST の `yy.m.counter` (例 `26.11.100`) で、ワークフローが `Cargo.toml` と `Cargo.lock` を書き換えてタグを付けるので、版を手で変えない。

build 以降が落ちたら、同じ実行の **Re-run failed jobs** でやり直す。**Re-run all jobs** は同じ番号を採り直し、タグが既にあるので最初のジョブで止まる。

配布物は macOS (Apple Silicon) の `.tar.gz` と Windows (x64) の `.zip` で、Homebrew の tap (`owayo/homebrew-ai-config-tui`) の formula もワークフローが書き直す。dry_run では build が動かないので、`ci.yml` の build と `release.yml` の build を同じ組 (os と target) にしておき、配布物を作れることを CI の build で確かめる。

## 公開リポジトリとしての注意

public のリポジトリなので、社内の情報、個人のパス、実在のメールアドレスを書かない。README・テスト・例のプロファイル名は `Work` / `Home` のような一般の名前にする。

## 開発文書

ビルドとテストの手順を変えたら[開発ガイド](docs/development.md)も更新する。重要な設計判断は理由と見送った案を添えて `docs/adr/` に連番で記録し、`docs/adr/README.md` に番号、題名、状態、本文へのリンクを追加する。
