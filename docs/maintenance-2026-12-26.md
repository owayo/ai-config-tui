# 2026 年 12 月 26 日の定期点検

Claude Code の条件付き既定値 3 件と出典 1 件を修正し、Codex の推論レベル 2 件に `persistent` を追加した。設定キーの追加・削除、型・適用範囲・廃止区分の変更はない。TOML の項目編集、未設定の再選択、名前付き設定の検索、狭い画面での詳細表示も修正した。

| 対象 | 定義数 | 定義変更 | 廃止・無効 | 非推奨 | 専用の日本語名と説明 |
|---|---:|---:|---:|---:|---:|
| Claude Code | 281 | 4 | 6 | 5 | 281 |
| Codex | 1,461 | 2 | 71 | 14 | 612 |

## 対象版と取得結果

確認日は日本時間・UTC ともに 2026 年 12 月 26 日。手元の CLI、npm の配布版、GitHub の正式リリースは [Claude Code 2.1.358](https://github.com/anthropics/claude-code/releases/tag/v2.1.358) と [Codex 0.180.0](https://github.com/openai/codex/releases/tag/rust-v0.180.0) で一致した。前回と同じ [Claude Agent SDK 0.3.358](https://registry.npmjs.org/@anthropic-ai/claude-agent-sdk/-/claude-agent-sdk-0.3.358.tgz) と [Codex の公開コミット](https://github.com/openai/codex/commit/cc8ab2ea5654c15673ca3095fee461c88429a0c3) を使った。開発中の版は含めていない。

[カタログ](../data/settings-catalog.json) の `sources` と `source_sha256` を、生成器とは別に取得した本文 10 件と照合した。従来の 9 件は URL もハッシュも前回と同じで、公開版のモデル別対応表を 1 件加えた。前回のカタログと今回の[補足](../data/catalog-supplement.json)・[状態の根拠](../data/confirmed-status.json)を一時ディレクトリに置き、保存した資料から `--source-dir` で生成した結果は `make catalog` とバイト単位で一致した。

設定リファレンスとモデルは HTML と Markdown の本文を確認した。[旧スキーマ URL](https://developers.openai.com/codex/config-schema.json) は[現行 URL](https://learn.chatgpt.com/docs/config-schema.json) に転送され、[公開タグのスキーマ](https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/config.schema.json)ともハッシュが一致した。Codex の `/docs/mcp.md` は 404 だったため、[索引](https://learn.chatgpt.com/docs/llms.txt)から [MCP の本文](https://learn.chatgpt.com/docs/extend/mcp.md)を取得した。

## Claude Code

[索引](https://code.claude.com/docs/llms.txt)から[設定リファレンス](https://code.claude.com/docs/en/settings-reference)と[設定ファイルの優先順位](https://code.claude.com/docs/en/settings)を確認した。生成器の見出し抽出とは別に一覧表の 265 行を読み、261 キーを突き合わせた。`strictPluginOnlyCustomization` の `agents`・`skills`・`mcp`・`hooks` は配列で選ぶ値なので子キーに数えない。本文・関連資料・[更新履歴](https://github.com/anthropics/claude-code/blob/v2.1.358/CHANGELOG.md)・SDK で確認した補足 17 件と別名 3 件を加えた。

- [`defaultShell`](https://code.claude.com/docs/en/settings-reference#defaultshell) は通常 `bash`、Bash が使えない Windows では `powershell`。[`theme`](https://code.claude.com/docs/en/settings-reference#theme) は初回設定完了まで `auto`、完了後に指定がなければ `dark`。[`workflowSizeGuideline`](https://code.claude.com/docs/en/settings-reference#workflowsizeguideline) は通常 `medium`、2.1.271 以降の Pro でサインイン時は `small` となる。[生成器](../scripts/update_catalog.py)が先頭の値だけを表示していた。現在は先頭文の複数の既定値を検出し、詳細に条件を示す。後の文で説明する過去の値は含めない。
- `subagentStatusLine` の旧リンク先には対応する見出しがない。SDK の `Settings` でコマンドの型と非推奨の注記を確認し、出典を差し替えた。2.1.326 から再び動くため非推奨を維持した。補足への移動でカタログ内の位置も変わった。
- [モデル](https://code.claude.com/docs/en/model-config)の別名 9 件と[組み込み出力スタイル](https://code.claude.com/docs/en/output-styles) 4 件は変更なし。[権限](https://code.claude.com/docs/en/permissions)、[モード](https://code.claude.com/docs/en/permission-modes)、[サンドボックス](https://code.claude.com/docs/en/sandboxing)、[MCP](https://code.claude.com/docs/en/mcp)、[フック](https://code.claude.com/docs/en/hooks)、[環境変数](https://code.claude.com/docs/en/env-vars)、[デスクトップ版](https://code.claude.com/docs/en/desktop)も参照した。

編集対象は `settings.json`。`~/.claude.json` 向け 13 件と管理者専用 58 件は参照用とした。環境変数・起動引数専用の指定はキーにしない。SDK の `"$schema"`、`permissions.workingDirectoriesAsGiven` など対象外 11 件の名前・理由は[補足の claude.excluded](../data/catalog-supplement.json)に記録している。

## Codex

[設定表](https://learn.chatgpt.com/docs/config-file/config-reference)の 341 行のうち `tui.keymap.<context>.<action> = []` は代入例で、独立したキーは 340 件。別の検査で公開タグのスキーマをスタックでたどり、宣言されたプロパティ 1,414 パスを照合した。参照とその隣の定義、合成型、配列、任意名、既定値、列挙値を調べ、同じ経路での再参照で止めた。任意名の表 5 種は公開版の型で補い、自由な文字列のマップには子の行を増やしていない。

| 設定表とスキーマに共通 | 表だけ | スキーマだけ | 廃止履歴から保持 | 合計 |
|---:|---:|---:|---:|---:|
| 299 | 41 | 1,115 | 6 | 1,461 |

- [推奨モデルと追加モデル](https://learn.chatgpt.com/docs/models) 7 件の識別子を[公開版の対応表](https://github.com/openai/codex/blob/cc8ab2ea5654c15673ca3095fee461c88429a0c3/codex-rs/models-manager/models.json)と照合した。固定 6 値の列挙から漏れていた [`persistent`](https://learn.chatgpt.com/docs/long-running-work) を通常時と計画モードの両方に追加した。この 7 件では GPT-6.3 Astra だけが対応する。[接続先の制限](https://github.com/openai/codex/blob/cc8ab2ea5654c15673ca3095fee461c88429a0c3/codex-rs/model-provider/src/capabilities.rs)もあり、契約による可否は実行時に判定しない。候補外の現在値と自由入力を維持した。生成時の照合と停止条件は [ADR 0002](adr/0002-codex-reasoning-efforts.md) に記した。
- スキーマの列挙値と候補の差 12 件は、互換用 `guardian_subagent` を含む承認先 8 件、[実装が拒否する](https://github.com/openai/codex/blob/cc8ab2ea5654c15673ca3095fee461c88429a0c3/codex-rs/hooks/src/engine/discovery.rs#L699-L715) `SessionEnd`・`PreModelRequest`・`PostModelRequest` の `onFailure = "block"` 3 件、廃止済み `features.guardianv2.async_classifier_mode` 1 件だった。新規候補には戻していない。`tui.alternate_screen` の `auto` の説明には公開スキーマの SSH 接続時の条件を採用した。
- [基本設定](https://learn.chatgpt.com/docs/config-file/config-basic)・[詳細設定](https://learn.chatgpt.com/docs/config-file/config-advanced)・[設定例](https://learn.chatgpt.com/docs/config-file/config-sample)と[権限](https://learn.chatgpt.com/docs/permissions)・[承認と隔離](https://learn.chatgpt.com/docs/agent-approvals-security)・[Web 検索](https://learn.chatgpt.com/docs/web-search)・[フック](https://learn.chatgpt.com/docs/hooks)を確認した。対象は利用者の `config.toml`。プロジェクトの信頼状態や複数階層を合成した実効値は計算しない。[旧 profiles 表](https://learn.chatgpt.com/docs/config-file/config-advanced#profiles)は親にまとめ、現行の `<名前>.config.toml` は編集対象外。`features.daemon_updates` は管理者の `requirements.toml` または MDM でのみ有効なので参照用とした。

## 日本語説明と編集の検証

[設定の説明](../data/settings-help.ja.json)にゲートウェイの認証情報の保存方式・送信方法など 6 件を追加した。Codex の 849 件には専用の説明がない。名前を組み立てても、未確認の子に親の説明を転用しない。[候補の説明](../data/choice-help.ja.json)は既存 43 グループの出典を確認し、16 グループを追加した。プロバイダー・パス・型付きの値で照合すると Claude Code が 76 組、Codex が 146 組。廃止と真偽値だけの候補を除くと、一部でも説明がない項目はそれぞれ 21 件、78 件ある。根拠を確認できない候補は「説明未登録」のままとした。

| 再現条件と原因 | 修正と検証 |
|---|---|
| BOM 付き・末尾改行なしの TOML の値を 1 件変更すると、再出力時に BOM が消え、末尾に改行が加わった | [項目編集の render](../src/document.rs) で元の先頭と末尾を保つ。CRLF・コメント・削除・取り消し・バックアップを検査した。全体編集は入力内容を使う |
| 存在しない `web_search` で「未設定」を確定すると、削除処理が文書を作り直した | [選択確定処理](../src/app.rs)で、キーがなければ変更しない。未設定ファイルも作らない |
| `model_providers.'one.two'.gateway_oauth.credentials_store` の日本語名を検索すると、設定済みの行より先に参照用テンプレートを選んだ | [検索確定処理](../src/app.rs)で同じ定義と検索条件に合う設定済みの行を選ぶ。引用された名前とコメントを保ち、指定した文字列だけを変更した |
| 60 列 16 行では説明、80 列 24 行でも長い出典が詳細欄に収まらず、続きを読めなかった | [詳細表示](../src/ui.rs)を共通化し、`i` で全画面表示、上下キーでスクロールできるようにした。値のマスク、出典の重複防止、閉じた後の選択を検査した |

一時ホームと一時登録先を用いた疑似端末でも上記の 2 サイズで起動した。Claude Code 側は候補をキャンセルして未作成のまま終了し、Codex 側は変更・取り消し・再変更・保存を実行した。保存後のファイルとバックアップをバイト単位で照合した。利用者の設定と登録情報は検証に使っていない。

## コードレビューと検査

開始時の `main` は `42a6c91` で追跡先と一致し、未コミットの変更はなかった。`depup --install --include-pinned` は終了コード 0。更新 1 件、スキップ 14 件で、`indexmap` を 2.14.2 から 2.15.0 に更新した。Rust 1.100.1 と Python 3.15.3 は据え置いた。

`astro-sight` の構造・参照・呼び出し順・差分の分析で、CLI、登録と切り替え、一覧と検索、入力、編集、保存、カタログ生成を追った。外部変更の検出、一時ファイルへの書き出しと置換、バックアップ、秘密情報のマスク、端末の境界、インストール先の引用を重点的に確認した。キー入力を扱う `handle_modal` は分岐が多いが、分岐数を理由に再編する変更は見送った。詳細を 2 か所で表示するため、マスクと出典を含む行の構築を `detail_lines` にまとめた。一覧の生成アルゴリズムやキャッシュの変更は行っていない。

- [生成器のテスト](../scripts/test_update_catalog.py)を 2 件、[Rust のテスト](../src/tests.rs)を 5 件追加した。旧モデルの除外、対応表の欠落・空欄・型違い、条件付き既定値、候補外の現在値の保持、項目単位の保存、検索・表示を検査した。既存テストでは未設定と `false`・空文字・空配列・`null` の区別、参照専用行の保護、廃止・非推奨行の表示と削除・取り消しも確認した。
- `make catalog-test`、`make ci`、`make build`、Ruff の検査と整形確認、Windows x64 MSVC 向け Clippy が成功した。通常のテストは生成器 48 件、Rust 単体 130 件、CLI 8 件、インストール 2 件の計 188 件。通常除外の計測は別に実行した。
- Windows 実機での動作、実アカウントごとのモデルや実験的機能の利用可否、管理ポリシー適用後の実効値は未検証。

## 一覧の生成時間

Apple M2、macOS 27.3.1、Rust 1.100.1 で更新後のカタログを固定し、次のコマンドを 5 回実行した。毎回各条件で 5 回準備し、25 回を計測した。[生データとカタログの SHA-256](maintenance-2026-12-26-benchmark.json) を保存した。表は各条件 125 回の集計で、単位は µs。端末の負荷が高く、今回の値から速度の改善や低下は判定していない。

```sh
mise exec -- cargo test --release --locked benchmark_settings_rows -- --ignored --nocapture
```

| 対象 | 追加項目数 | 中央値 | 第 1〜第 3 四分位数 | 最小〜最大 |
|---|---:|---:|---:|---:|
| Claude | 0 | 191 | 157〜198 | 150〜948 |
| Claude | 1,000 | 1,387 | 1,229〜1,542 | 1,050〜4,164 |
| Codex | 0 | 1,533 | 1,416〜1,664 | 1,148〜3,429 |
| Codex | 1,000 | 2,811 | 2,646〜3,253 | 2,306〜5,891 |
