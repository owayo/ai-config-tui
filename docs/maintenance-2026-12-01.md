# 2026 年 12 月 1 日の定期点検

Claude Code 2.1.332 と Codex 0.172.0 の公式資料を基に、設定カタログを Claude Code 248 件、Codex 1,320 件に更新した。TOML テーブルの選択と編集、再読み込み時のエラー表示、TOML 構文エラーの列番号も修正した。検証には一時ディレクトリの設定を使った。

## 公式資料と確認範囲

確認日は 2026 年 12 月 1 日（日本時間、UTC では 11 月 30 日）。手元の両 CLI は点検時の最新公開版と一致した。生成に使った 8 件の URL と SHA-256 は、[設定カタログ](../data/settings-catalog.json)の `sources` と `source_sha256` に記録した。

- Claude Code は設定表と適用範囲、モデル、出力スタイルに加え、公式索引から MCP、hooks、権限、サンドボックス、管理者設定、ステータス行、advisor などの関連ページを取得した。更新履歴は 2.1.328〜2.1.332 を確認し、以前の廃止の根拠も公開タグで確認した。[設定表](https://code.claude.com/docs/en/settings-reference)・[設定の優先順位](https://code.claude.com/docs/en/settings)・[モデル](https://code.claude.com/docs/en/model-config)・[出力スタイル](https://code.claude.com/docs/en/output-styles)・[公式索引](https://code.claude.com/docs/llms.txt)・[更新履歴](https://github.com/anthropics/claude-code/blob/v2.1.332/CHANGELOG.md)
- Codex は設定表、スキーマ、モデル、名前付きレイヤーと、Web 検索、MCP、hooks、権限、サンドボックス、自動レビューを確認した。公開版 0.170.0〜0.172.0 の変更も照合した。配信中のスキーマは、rust-v0.172.0 の `3d86e43b` にあるスキーマとバイト単位で一致した。[設定表](https://learn.chatgpt.com/docs/config-file/config-reference)・[スキーマ](https://learn.chatgpt.com/docs/config-schema.json)・[モデル](https://learn.chatgpt.com/docs/models)・[名前付きレイヤー](https://learn.chatgpt.com/docs/config-file/config-advanced#profiles)・[公式索引](https://learn.chatgpt.com/llms.txt)・[公開版のソース](https://github.com/openai/codex/tree/rust-v0.172.0)・[リリースノート](https://github.com/openai/codex/releases/tag/rust-v0.172.0)

設定表は表示済みの HTML から取り出し、JSON スキーマは生成器を呼ばずに走査した。Claude Code は索引 251 件のうち 247 件を収録した。残りの 4 件は `strictPluginOnlyCustomization` の配列に書く値で、個別のキーにはしない。以前の廃止を記録した `subagentStatusLine` を合わせて 248 件になる。Codex は設定表 339 行から代入例 1 行を除いた 338 キーと、旧 `profiles.*` を除く 1,260 のスキーマのパスを確認した。引用符付きの `":workspace_roots"` も設定表と同じ階層で収録している。両資料の重複を合わせ、以前の廃止を残して計 1,320 件になった。

Claude Code の `settings.json` と Codex の `config.toml` を編集対象とする。Claude Code の `.claude.json` や管理者用のキーは参照表示する。Codex の `requirements.toml` と名前付きレイヤーは別ファイルで、今回の編集対象外。旧 `profiles.*` の子、CLI オプションや環境変数だけで設定する項目、未公開版の仕様も対象外とした。

## 設定の変更と日本語の説明

| 項目 | 今回取り込んだ変更 |
|---|---|
| Claude Code の管理者設定 | `enforceAnthropicSignIn` と `disableDirectMcpSkills` を追加。設定表の適用範囲に従い参照表示する |
| Claude Code の通知と自動圧縮 | 2 つのプッシュ通知設定の既定値を未指定に更新し、アカウントからの引き継ぎを説明に追記。`autoCompactWindow` の上限をモデルのコンテキストウィンドウとした |
| Codex の追加 51 件 | ツールごとの承認レビュー担当、OTLP HTTP のヘッダー取得、MCP を使うステータス行、応答処理モード、実行トレースの容量制限、キー割り当てなど |
| Codex の互換性 | `features.code_mode_host_grpc` は 0.172.0 のソースで `Removed`。従来の `guardian_subagent` は既存値として保持できる。承認方針の旧値 `untrusted` は 0.172.0 の実装がエラーにする旨を説明に追記 |
| Codex の既定値 | `features.mcp_lazy_stdio_startup` は標準で有効。キャッシュ済み一覧を持つ対象サーバーを最初の呼び出しまで起動しない。既存 165 件の機能フラグにも公開版のソースで確認できた既定値を反映 |

日本語の設定説明を Claude Code で 248 件、Codex で 443 件に更新した。追加した Codex の 51 件のうち、公開資料で用途を確かめた 37 件に説明を加えた。候補説明は、ツールごとの承認担当、応答処理のタイミング、ステータス行の組み込み表示を追加した。モデルの候補、推論レベル、出力スタイルの候補集合は前回と同じだった。

Codex の同名 MCP サーバーの環境別管理は、公開版のソースで開発中（`UnderDevelopment`）だった。`/statusline` でカスタムのステータス行を選ぶには、実験的機能 `tui_extensions_statusline` を有効にする。[機能フラグの定義](https://github.com/openai/codex/blob/3d86e43b075adeba2193ec5c22ac92f55afd82e6/codex-rs/features/src/lib.rs)・[0.171.0 のリリースノート](https://github.com/openai/codex/releases/tag/rust-v0.171.0)

以前の廃止記録 5 件も確認した。Claude Code の `subagentStatusLine` は 2.1.323 で廃止。Codex の旧 `profile`・`profiles` のエラー条件は 0.172.0 でも確認した。旧 `auto_review` の 2 項目は 0.172.0 の定義に含まれない。[確認済みの状態と根拠](../data/confirmed-status.json)

## 確認した不具合と修正

| 再現条件と症状 | 修正 |
|---|---|
| Claude の設定表に `Boolean.` と続く説明があると、真偽値の候補がなくなる | 型名の直後の句読点を認識して真偽値として扱う |
| スキーマのみで定義されたプラグインの承認担当で、互換用の `guardian_subagent` を新しく選べる | スキーマを基に旧値を除く。既存値は候補外の現在値として保持できる |
| 配列と名前付きテーブルに同じ子キーがあると、両方の候補が配列要素へ混ざる | 照合時に `<index>` と任意名を区別する |
| `$ref` の隣にも子の定義があると、参照先の子から候補が落ちる | 参照先と参照元の子の定義を読み、循環は参照先のパスで判定する |
| 設定済みの `[tui.status_line_provider]` を開いて自由入力を選ぶと、テーブルを単一の TOML 値として編集しようとする。候補で `default` に切り替えると見出しのコメントも消える | 自由入力では全体編集を開く。候補で値に置き換える場合は見出しのコメントを保存する |
| 外部で設定を不正な UTF-8 や壊れた JSON に変えて `r` を押すと、ステータスが再読み込み成功を示す | 読み込みと構文のエラーをステータスに表示する。修復後の再読み込みも確認した |
| TOML の `"設定" = ]` で構文エラーが 12 列目と表示される | UTF-8 の文字数で数え、8 列目と表示する |

生成器の回帰テスト 2 件を追加し、既存のテストにも条件を足した。Rust には 5 件を追加した。一時プロファイルで、ドットを含むプラグイン名の下にある旧値の保持、候補の選択と保存、コメントと未知キーの保持、テーブルから既定値への切り替えを確認した。登録ファイルを別のインスタンスが先に保存した場合は、登録の追加が失敗し、ディスク上の内容と失敗した側の一覧が保たれることも確認した。

## 構造と性能

`astro-sight` の `symbols`、`refs`、`sequence` で、操作から一覧生成、値の反映、保存、プロファイルの登録に至る経路を追った。既存のモーダル操作と通常操作はテストから分岐を確認できるため、関数の分割は見送った。保存では、構文検査とファイルの外部変更の検知が書き換えに先立つことを確かめた。プロファイル登録も保存に成功してから一覧の状態を更新する。

一覧と詳細欄は同じ描画内で同じ設定一覧を別々に構築していた。描画中の一覧を参照し、詳細欄が選択行を参照するようにした。選択位置は表の描画後に取得するため、描画による位置補正が詳細欄にも反映される。

Claude と、描画中だけ一覧を共有する設計と、登録の書き込みに失敗した場合の検証を確認した。編集や検索の結果は各描画時に組み立て直す。

同じ更新後のカタログと依存関係を使い、点検開始時のソースに対して `src/ui.rs` の変更だけを適用した場合と比べた。測定は macOS 27.2.1（arm64）、Rust 1.100.0 の release ビルドで行った。

| 入力 | 一覧生成の中央値（変更前 → 変更後） | 画面描画の中央値（変更前 → 変更後） | 描画時間の短縮 |
|---|---:|---:|---:|
| Claude Code・追加 0 件 | 395 → 380 µs | 1,674 → 1,012 µs | 39.5% |
| Claude Code・追加 1,000 件 | 1,305 → 1,353 µs | 4,817 → 2,929 µs | 39.2% |
| Codex・追加 0 件 | 3,375 → 3,588 µs | 10,945 → 5,925 µs | 45.9% |
| Codex・追加 1,000 件 | 4,160 → 4,619 µs | 12,762 → 7,849 µs | 38.5% |

一覧生成には既存の `benchmark_settings_rows` を使った。描画は同じテストの入力を使い、計測箇所を 120 列×35 行の `TestBackend` に対する `terminal.draw(|frame| ui::draw(frame, &mut app))` に置き換えた。前後の実行順を交互にして各 3 回実行した。各回は準備 5 回・計測 25 回で、表は 75 件の中央値。

一覧生成だけの値は回によるばらつきが大きかった。たとえば Codex・追加 1,000 件の回ごとの中央値は、変更前が 3,511〜4,582 µs、変更後が 3,989〜5,736 µs。描画は全条件で中央値が約 38〜46% 短くなった。[測定の生データ](maintenance-2026-12-01-benchmark.json)

## 検証結果

`make catalog-test`（33 件）、`make ci`（Rust 単体 92 件、CLI 結合 7 件、インストール 2 件）、`make build`、Windows x64 向け clippy が通った。`astro-sight impact` に未解消の呼び出し元はなく、`astro-sight review` に API 差分や未使用シンボルは出なかった。

`make catalog` の結果は、取得済みの資料を固定して生成した内容とバイト単位で一致した。取得した 8 件のハッシュもカタログの記録と一致した。点検用の補助ツールの `--refresh` では、確認済み状態のファイルが一時ディレクトリに複製されず、生成に失敗した。固定資料から生成したファイルを `--candidate` で渡した検査では、構造の検査を通過し、項目差分もなかった。

## 依存更新と残る確認範囲

`depup --install --include-pinned` は終了コード 0。Rust 1.99.1 を 1.100.0 に、`toml_edit` 0.25.17 を 0.25.19 に更新した。マニフェストの Rust 最小版も mise に合わせた。ロックファイルでは `serde_spanned`、`toml_datetime`、`toml_writer` が更新され、`tempfile` の解決先がすでにロックにあった `getrandom` 0.4.3 に変わった。より新しい `toml_edit` 0.25.21 と `toml_parser` 1.1.7 は、2026 年 11 月 25 日公開で経過 14 日に達していない。最終差分に開始時のロック済みバージョンからの引き下げはない。再実行のドライランで、条件を満たす直接依存と mise の追加更新は 0 件だった。

一部の公式記述には差が残る。`auto_review.policy` は設定表が既定の方針を置き換えると説明し、現行タグのスキーマとソースは方針を追加すると説明する。このため画面の説明では適用方法を断定しない。ほかに、`otel.exporter` の `statsig` と `tools.web_search` の真偽値に設定表とスキーマの差がある。`computer_use.windows.always_allowed_app_ids` と `agents.max_threads` の記載にも差が残る。

開発中の機能を各契約で利用できるかは未確認。管理者設定を適用した環境での挙動と、Windows 実機での操作も今回の確認範囲外とした。
