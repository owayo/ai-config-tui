# 2026 年 12 月 9 日の定期点検

Claude Code 2.1.337 と Codex 0.175.0 の公式資料を基に、設定カタログを Claude Code 257 件、Codex 1,358 件に更新した。値の中の秘密情報が平文で表示される不具合と、CRLF のファイルで改行が書き換わる不具合を含む 6 件を直した。よく使う設定の名前と説明が、点検で管理している日本語の説明にならない不具合も直した。検証には一時ディレクトリの設定を使った。

## 公式資料と確認範囲

確認日は 2026 年 12 月 9 日（日本時間）。Claude Code の npm の配布タグは stable が 2.1.332、latest が 2.1.337、next が 2.1.340 だった。手元の CLI は 2.1.340。Codex の最新の公開版は 0.175.0（`rust-v0.175.0`、コミット `e238de1b`、12 月 9 日公開）で、手元の CLI と一致した。生成に使った 8 件の URL と SHA-256 は、[設定カタログ](../data/settings-catalog.json)の `sources` と `source_sha256` に記録した。

Claude Code は、[設定表](https://code.claude.com/docs/en/settings-reference)の 252 キーを生成器とは別の手順で列挙して照合した。型・既定値・適用範囲は全件一致し、食い違いは `desktopMcpServersListScope` の自由入力の判定だけだった。[公式索引](https://code.claude.com/docs/llms.txt)の 220 ページにある settings.json の例 289 個も走査し、設定表の見出しの外にある正式なキーを 4 件見つけた。更新履歴は 2.1.333〜2.1.340 を確認した（[v2.1.337 の更新履歴](https://github.com/anthropics/claude-code/blob/v2.1.337/CHANGELOG.md)）。この範囲に、キーの改名・非推奨化・削除はなかった。

Codex は、[設定表](https://learn.chatgpt.com/docs/config-file/config-reference)の 338 キーと、[スキーマ](https://learn.chatgpt.com/docs/config-schema.json)の名前付きのパス 1,294 件がすべてカタログにあることを、生成器とは別のスクリプトで確かめた。配信中のスキーマは、0.175.0 のソースのスキーマとバイト単位で一致した。設定表は 11 月 30 日から変わっておらず、0.173.0〜0.175.0 で増えたキーはスキーマにだけ載っている。[0.173.0](https://github.com/openai/codex/releases/tag/rust-v0.173.0)〜[0.175.0](https://github.com/openai/codex/releases/tag/rust-v0.175.0) のリリースノートと、両版の間の変更も照合した。

Claude Code の `settings.json` と Codex の `config.toml` を編集対象とする。Codex の `requirements.toml` と名前付きレイヤー、旧 `profiles.*` の子、CLI オプションや環境変数だけで設定する項目は対象外とした。Claude Code の next だけにある変更（2.1.339〜2.1.340）も、latest に入るまで取り込まない。

## 設定の変更と日本語の説明

| 項目 | 今回取り込んだ変更 |
|---|---|
| Claude Code の追加 5 件 | 管理者用の `allowedAdminConsoleOrgUUIDs`（2.1.336）・`attributionProjectPolicy`（2.1.305）・`disableWindowsBashCommandSplit`（2.1.319）・`desktopMcpServersListScope`（Desktop 6.28899.2）と、どの設定ファイルでも使える `attributionProject`（2.1.305） |
| Claude Code の見出しの外の 4 件 | 本文で認められた別名 `additionalMarketplaces`・`allowedMarketplaces`（2.1.232 以降）・`permissions.disableAutoMode` と、Desktop のページだけにある管理者用の `disableSshSavedPasswords`。[補足ファイル](../data/catalog-supplement.json)に記録した |
| Codex の追加 38 件 | 機能フラグ 20 件、14 イベントのフックの `onFailure`、`mcp_servers.<id>.http_headers_helper_env_vars`、`model_providers.<id>.usage_url`、`tui.default_cloud_environments`、`tui.max_conversation_width` |
| Codex の廃止 | `features.hosted_search_policy` と `tools.client_search_provider` は 0.173.0 で削除された（[#62808](https://github.com/openai/codex/pull/62808)）。起動時に未認識の設定として警告が出て、`--strict-config` ではエラーになる。`realtime.voice` は 0.174.0 から読み込むだけで使われない（[#63810](https://github.com/openai/codex/pull/63810)）。機能フラグの `command_sessions_world_state` と `skill_search` は 0.174.0 で Removed になった |
| Codex の既定値 | `mcp_connection_sharing`（0.173.0）、`mcp_shared_repl_cwd`・`concurrent_reasoning_summaries`・`gcp_setup_wizard`・`gateway_setup_wizard`・`tui.collapse_turn_details`（0.174.0）が true になった。設定表の `gateway_setup_wizard` と `tui.collapse_turn_details` は false のまま |
| Codex の編集の制限 | `features.daemon_updates` は config.toml の値をソースが捨てるため（[lib.rs](https://github.com/openai/codex/blob/e238de1bcd1053af0d24da373a37391f5dd4df63/codex-rs/features/src/lib.rs#L1091-L1093)）、参照表示にした。フックの `onFailure` は `SessionEnd`・`PreModelRequest`・`PostModelRequest` で `block` を受け付けないため（[discovery.rs](https://github.com/openai/codex/blob/e238de1bcd1053af0d24da373a37391f5dd4df63/codex-rs/hooks/src/engine/discovery.rs#L661-L677)）、新しく選ぶ候補から外した |

廃止・参照表示・候補の除外は、根拠のパーマリンクと確認した版を付けて[確認済みの状態](../data/confirmed-status.json)に記録した。以前の廃止の記録 5 件も、Claude Code 2.1.337・Codex 0.175.0 で変わっていないことを確かめ、根拠のリンクを今の版に合わせた。

日本語の設定説明は、Claude Code を 257 件、Codex を 501 件にした。Codex は、追加したキー、既定値が変わったフラグ、廃止したキーに加え、管理者の要件で指定する 11 個の機能フラグにも説明を付けた。既存の説明は、資料の変更に合わせて Claude Code で 8 件、Codex で 6 件を書き直した。たとえば `effortLevel` は、ユーザー設定で効かないモデルが Opus 5.5・Sonnet 5.5・Haiku 5.5・Fable 5.2 以降と明記されたことに合わせた。

候補の説明は、両方のプロバイダーの全グループを今日の資料と照らし、確認日を 12 月 9 日に更新した。`model` の `default` は資料の記述の変更に合わせて直し、`web_search` の `cached` は資料に書かれていない推測を除いた。説明がなかった `approvals_reviewer` の 6 キーには、スキーマの値の説明を基に追加した。モデルの候補、推論レベル、出力スタイルの候補集合は前回と同じだった。

## 確認した不具合と修正

コード全体のレビューで、再現テストで確かめた不具合を直した。

| 再現条件と症状 | 修正 |
|---|---|
| Claude Code の HTTP フックの `headers.Authorization` など、一覧で子の行に分けない値（子の定義がないオブジェクト、配列、テーブルの配列）の中の秘密情報が、`h` を押さなくても表示される | 値の中のキー名でも、秘密情報かどうかを判定する |
| 改行がすべて CRLF の config.toml で 1 項目を変えると、触っていない行も含めて改行が LF になる。全体編集で行末に追記すると、入力が CR の後ろに入って構文エラーになる | 書き出しで CRLF に戻す。全体編集はそのファイルを LF で開く。改行が混在するファイルは変えずに開く |
| JSON の構文エラーの列が、日本語を含む行でバイト数で表示される（`{"設定": ]}` が 11 列目） | TOML と同じく文字数で数える |
| 全体編集で横にスクロールすると、全角文字の続く行でカーソルが文字に重なる。65,535 列を超える行では位置が止まる | 表示する列の範囲を行ごとに切り出す |
| 複数行の貼り付けが、行数と後ろの行数の積に比例して遅くなる（8 万行で 2.9 秒） | 追加する行をまとめて差し込む |
| よく使う設定（`effortLevel` や `approval_policy` など 22 件）の名前と説明が、初期のプリセットの文言のまま表示される。前回の点検で `approval_policy` に足した `untrusted` の注記も表示されていなかった | 名前と説明は日本語の説明ファイルから引き、プリセットには型と入力の例だけを持たせる |

生成器では、候補と状態の判定の誤りを直し、資料から消えた項目を知らせるようにした。

- 型の行が `string` だけで、値の箇条がすべての値を挙げる項目を、自由入力と判定していた。値の箇条で列挙した型は固定の候補にする。
- 資料から消えた項目を、何も知らせずに一覧から落としていた。生成時に消えた項目を知らせ、廃止を確かめる手順を示す。
- 資料で廃止とされた項目に、確かめた非推奨の記録を当てても、編集できないまま残っていた。非推奨にしたときは適用範囲による参照表示に戻す。
- 確認済みの記録がある機能フラグは、段階の照合と一緒に既定値の反映も飛ばしていた。照合を省くのは廃止・非推奨の記録だけにする。

回帰テストは、生成器に 5 件を加え、既存のテストにも条件を足した。Rust には 11 件（単体 10 件、CLI の結合 1 件）を加えた。入力欄の行をまたぐ操作や、別名の表示と保存などを確かめる。行のカバレッジは 88.7% から 90.1% に上がり、最も低かった入力欄（`editor.rs`）は 69.5% から 95.6% になった。

## 構造と性能

`astro-sight` の `metrics`・`symbols`・`sequence` で、操作から一覧の作成、値の反映、保存に至る経路を追った。複雑度が最も高い `handle_modal`（61）は、モーダルの種類ごとに分かれた振り分けで、各分岐をテストが操作している（`handle_key` の呼び出し 41 か所）。分割は見送った。保存は、構文の検査と外部変更の検知が書き換えより先に行われることを確かめた。プリセットとの文言の重複は保守の妨げになっていたので、上の不具合と一緒に解消した。

一覧の作成は、既存の `benchmark_settings_rows` で、今回のカタログと依存のまま、点検開始時のソースと今回のソースを比べた。今回の変更は不具合の修正で、性能の改善を狙ったものではない。値の中の秘密情報を確かめる処理が増えたので、遅くなっていないかを確かめた。

計測は macOS 27.2.1（arm64、8 コア）、Rust 1.100.0 の release ビルドで行った。前後を交互に 3 回ずつ実行し、各回は準備 5 回・計測 25 回とした。計測中のロードアベレージは 250 前後で、ほかのプロセスとの競合で値が大きく揺れた。たとえば変更前の Codex・追加 0 件は、回ごとの中央値が 53,814・13,080・11,874 µs だった。

| 入力 | 中央値（変更前 → 変更後） | 最小値（変更前 → 変更後） |
|---|---:|---:|
| Claude Code・追加 0 件 | 848 → 715 µs | 583 → 518 µs |
| Claude Code・追加 1,000 件 | 4,177 → 4,359 µs | 1,721 → 1,889 µs |
| Codex・追加 0 件 | 18,551 → 15,025 µs | 5,410 → 5,216 µs |
| Codex・追加 1,000 件 | 19,191 → 25,038 µs | 6,621 → 6,727 µs |

中央値の差（-19%〜+31%）は、回ごとの揺れの範囲に収まる。競合の影響を受けにくい最小値の差は -11%〜+10% だった。追加 1,000 件の条件でわずかに増えたのは、値を持つ行ごとに値の中を確かめるためと考えられる。この負荷の下では、変更による差を揺れと区別できなかった。[測定の生データ](maintenance-2026-12-09-benchmark.json)

複数行の貼り付けは、行ごとの差し込みをまとめて差し込む形に変え、計算量が行数の 2 乗から 1 乗になった。レビューでの計測（debug ビルド）では、8 万行の貼り付けが 2.93 秒から 55 ms になった。

## 検証結果

`make catalog-test`（38 件）、`make ci`（Rust の単体 102 件、CLI の結合 8 件、インストール 2 件）、`make build`、Windows x64 向けの clippy が通った。`astro-sight impact` に未解消の呼び出し元はなく、`astro-sight review` に未使用のシンボルは出なかった。

点検の最後に `make catalog` を実行し直すと、資料は朝の取得から変わっておらず、カタログはバイト単位で一致した。日本語の説明と候補の説明は、公式資料に照らして書いた後、noslop で点検した。

## 依存更新

`depup --install --include-pinned` は終了コード 0。`anyhow` を 1.0.105、`clap` を 4.6.10、`toml_edit` を 0.25.21 に上げた。ロックファイルでは `clap_builder`・`clap_derive`・`syn`・`toml_parser` も上がり、どれも公開から 14 日以上たっていた。mise の Rust 1.100.0 と Python 3.15.2 は最新のままだった。

## 残る確認範囲

一部の公式資料には、互いの記述に差が残る。

- Codex の `approvals_reviewer` の既定値は、スキーマとリリースノートでは「対象の OpenAI のセッションは `auto_review`」、0.175.0 のソースと設定表では `user` だった。ソースの変更（[#66480](https://github.com/openai/codex/pull/66480)）はリリースノートに載っていない。カタログと説明には既定値を書いていない。
- Codex の設定表は、`gateway_setup_wizard` と `tui.collapse_turn_details` の既定値を false と書いている。MCP フックの `additionalContextLimit` の上限（10,000）と、0.173.0 以降に増えたキーも設定表にない。
- Claude Code 2.1.334 で `modelPricing` に加わった単価の項目は、設定表に反映されていない。カタログでは自由入力のオブジェクトなので影響しない。

次の点は確かめていない。

- Claude Code の next だけにある変更（2.1.340 の管理者用設定 `lockedEffortLevel`、accept edits モードでの `mv` の確認）。`lockedEffortLevel` は設定表に型と値がないため収録していない。
- Codex の async のコマンドフックに `onFailure = "block"` を書いたとき。ハンドラーごとに候補を変えられないので、説明で示した。
- 管理者の要件で指定する残り 11 個の機能フラグを config.toml に書いたときの挙動。ソースが値を捨てるのは `daemon_updates` だけだったので、ほかは説明だけにした。
- Codex を実際に動かしての確認（判定は公開版のソース・テスト・PR による）、管理者設定を適用した環境での挙動、Windows 実機での操作。

レビューで見つけたが、不具合と断定しなかった点は直していない。旧 `[profiles.<名前>]` の子の行が編集できる追加設定として表示されること、保存の確認画面が描画のたびに差分を作り直すこと（10,000 キーの JSON で 1 回 145 ms）などがある。
