# 2026 年 12 月 12 日の定期点検

Claude Code 2.1.346 と Codex 0.177.3 の公開資料を確認し、設定をそれぞれ 10 件、18 件追加した。既存キーの削除と新しい廃止・非推奨の指定はない。参照専用の設定を操作できる経路と、TOML のテーブル削除時に配下のコメントを失う問題を修正した。

## 作業条件

- 日本時間 2026 年 12 月 12 日に `main` で `origin/main` を取得し、`git pull --rebase` 後も `d6da43f` のままだった。追跡先の `239f8dc` より 2 コミット進んでいた。開始時のステージ済み・未ステージ・未追跡の変更はなく、既存の無視対象は清掃から除外した。
- `depup --install --include-pinned` は終了コード 0。Rust を 1.100.0 から 1.100.1 に更新した。Cargo の直接依存 12 件は更新なし。Python は 3.15.2 のまま。Cargo.toml、Cargo.lock とアプリの版は変えていない。メジャー更新、公開後日数の警告、Biome の設定はなかった。
- 手元の両 CLI の版は npm の latest と一致した。Claude Code の stable は 2.1.332、next は 2.1.346。Codex は [0.177.3 のリリース](https://github.com/openai/codex/releases/tag/rust-v0.177.3)と、タグが指すコミット `58a34cdec07973026e933ce8ee6d436df11d22b9` を使用した。プレビュー版の変更は取り込んでいない。

## 公式資料の照合

生成器が使う 8 件の URL と取得した本文の SHA-256 は[設定カタログ](../data/settings-catalog.json)に記録した。別途取得したファイルでも全件一致し、保存済みの資料で再生成した結果は `make catalog` の出力とバイト単位で一致した。付属の点検スクリプトは `--refresh` で確認済みの状態と補足ファイルを複製しないため停止した。生成器とデータ一式を一時ディレクトリに複製し、再生成後に `--candidate` で構造検査と差分なしを確認した。検査の前後で作業中のカタログのハッシュに変化はない。

| 対象 | 前回 | 今回 | 追加 | 既存定義の変更 | 削除 |
|---|---:|---:|---:|---:|---:|
| Claude Code | 257 | 267 | 10 | 8 | 0 |
| Codex | 1,358 | 1,376 | 18 | 198 | 0 |

既存定義の変更には状態の出典 URL だけの変更を含む。これを除くと Claude Code 7 件、Codex 133 件で、後者のうち 121 件は明示された既定値 `null` の表示を含む。

### Claude Code

[公式索引](https://code.claude.com/docs/llms.txt)から[設定表](https://code.claude.com/docs/en/settings-reference)と[優先順位](https://code.claude.com/docs/en/settings)を確認した。生成器が読む見出しとは別に、索引表のリンクから 260 行を列挙した。`strictPluginOnlyCustomization` の `agents`、`hooks`、`mcp`、`skills` は配列に入れる文字列で、子キーとして数えない。残る 256 キーの収録、型・適用範囲と既定値の記載を照合した。補足 10 件と、更新履歴で廃止を確認して保持する `subagentStatusLine` を含めて 267 件となる。

- [モデル](https://code.claude.com/docs/en/model-config)の別名 9 件と[出力スタイル](https://code.claude.com/docs/en/output-styles)の組み込み 4 件を確認した。モデル ID と独自スタイルの自由入力を残した。既定のスタイルに戻すにはキーを削除できる。
- 設定表から `customHeadersHelper`（2.1.341 以降）、`sandbox.allowNewRepositories`（2.1.346 以降、macOS）、`sandbox.credentials.preset`、`precomputeCompactionEnabled` を追加した。[サンドボックス](https://code.claude.com/docs/en/sandbox-reference)の認証情報の扱い、[Desktop](https://code.claude.com/docs/en/desktop)の例外、[権限](https://code.claude.com/docs/en/permissions)・[権限モード](https://code.claude.com/docs/en/permission-modes)・[MCP](https://code.claude.com/docs/en/mcp)・[フック](https://code.claude.com/docs/en/hooks)の関連記述も照合した。
- [更新履歴](https://github.com/anthropics/claude-code/blob/v2.1.346/CHANGELOG.md)の前回以降の公開分と、[公式 Agent SDK 0.3.346](https://www.npmjs.com/package/@anthropic-ai/claude-agent-sdk/v/0.3.346) の `sdk.d.ts` にある `Settings` を照合した。管理者用の `lockedEffortLevel`（2.1.340）、`permissions.webFetchAllowRulesSkipAsk` と `sandbox.allowManagedExcludedCommandsOnly`（2.1.345）を追加した。SDK に管理者限定と明記された `disableReplyCheck`、`allowNestedModelAccessUnderForceLogin`、`downloadsMirrorUrl` も参照表示にした。[補足定義](../data/catalog-supplement.json)の SDK 配布物は npm の整合性情報と一致した。SHA-256 は `979032b723d091843355a0d6474a8526ac897cb14342855c8ed38f18adce51e8`。
- 編集対象はユーザーの `settings.json`。管理者専用、`~/.claude.json` の項目は参照表示にした。[環境変数](https://code.claude.com/docs/en/env-vars)や起動元専用の `permissions.blockReadsExemptPaths`・`workingDirectoriesAsGiven`・`workingDirectoriesExclude` は追加していない。SDK に型があっても、ユーザー設定での適用を確認できない `proxyAuthHelper`、`autoDreamEnabled`、`showMessageTimestamps`、`todoFeatureEnabled`、`daemonColdStart`、`autoUploadSessions`、`defaultView` は今回の対象外とした。

### Codex

[公式索引](https://learn.chatgpt.com/docs/llms.txt)、[設定表](https://learn.chatgpt.com/docs/config-file/config-reference)、[スキーマ](https://learn.chatgpt.com/docs/config-schema.json)を使用した。配信中の JSON は [0.177.3 のスキーマ](https://github.com/openai/codex/blob/58a34cdec07973026e933ce8ee6d436df11d22b9/codex-rs/core/config.schema.json)とバイト単位で一致した。

- 設定表の `config.toml` 節を行ごとに調べ、340 行からキー割り当ての代入例 `tui.keymap.<context>.<action> = []` を除いた 339 キーを確認した。別の走査で参照経路を追い、合成、任意名、配列要素を経た名前付きのパス 1,313 件を照合した。任意名の表記をそろえ、配列添字と区別したところ、対象とした両方の集合に未収録のキーはなかった。
- [設定の基本](https://learn.chatgpt.com/docs/config-file/config-basic)と[名前付きレイヤー](https://learn.chatgpt.com/docs/config-file/config-advanced#profiles)に従い、対象はユーザーの `config.toml`。信頼したプロジェクトの上書き、管理者の `requirements.toml` や MDM、別ファイルの `<名前>.config.toml` の合成は扱わない。プロジェクト側では `model_provider`、`notify`、`otel` などの上書きが無視される。旧 `profiles.*` の子、単純なマップの各値や配列の各要素は独立した設定として追加しない。
- [機能フラグの定義](https://github.com/openai/codex/blob/58a34cdec07973026e933ce8ee6d436df11d22b9/codex-rs/features/src/lib.rs)と旧名を照合した。開発中の 8 フラグ、安定版の 4 フラグ、`features.multi_agent_v2.expose_spawn_agent_environment_ids` を追加した。残る 5 件は [0.177.0](https://github.com/openai/codex/releases/tag/rust-v0.177.0) の端末 UI で使うチャットの上下スクロールと Vim の X・P・S の割り当て。公開版の[変更履歴](https://github.com/openai/codex/compare/rust-v0.175.0...rust-v0.177.3)に対応するリリースノートも確認した。
- `features.command_sessions_world_state` は前回の Removed から [Stable・既定 true](https://github.com/openai/codex/blob/58a34cdec07973026e933ce8ee6d436df11d22b9/codex-rs/features/src/lib.rs#L2049-L2054) に戻った。生成時の復活警告を確認し、説明を修正した。`model_catalog_in_context` と `omit_skill_descriptions` も既定が true になった。`plugins.<plugin>.mcp_servers.<server>.enabled` にはスキーマで既定値の記載がなくなった。
- [モデル一覧](https://learn.chatgpt.com/docs/models)は推奨 2 件と追加 5 件に分かれた。GPT-6.3 Astra を `model` と `review_model` の候補に加え、既存の ID を維持した。推論レベルはモデル・接続先によって異なるため、設定表の 6 例と自由入力を併用する。たとえば Luna は Max までで Ultra には対応しない。
- OpenTelemetry の 3 つの出力設定に `gateway`、`mcp_oauth_credentials_store` に `disabled` が加わった。設定表より新しいスキーマの定義を採用した。[MCP](https://learn.chatgpt.com/docs/extend/mcp)、[フック](https://learn.chatgpt.com/docs/hooks)、[サンドボックス](https://learn.chatgpt.com/docs/sandboxing)、[承認](https://learn.chatgpt.com/docs/agent-approvals-security)、[ファイル権限](https://learn.chatgpt.com/docs/permissions)、[Web 検索](https://learn.chatgpt.com/docs/web-search)、[設定例](https://learn.chatgpt.com/docs/config-file/config-sample)を照合した。
- 列挙値の差異は、互換用の `guardian_subagent` 8 パス、[実装が拒否する](https://github.com/openai/codex/blob/58a34cdec07973026e933ce8ee6d436df11d22b9/codex-rs/hooks/src/engine/discovery.rs#L661-L677) `onFailure = "block"` 3 パス、無効になった `features.guardianv2.async_classifier_mode` の旧値だった。[確認済みの状態](../data/confirmed-status.json)では管理者用の `features.daemon_updates` と既存の廃止記録も公開版で再確認した。

## 不具合の再現と修正

| 再現条件と結果 | 修正箇所と動作 |
|---|---|
| モデル一覧に小見出しが入ると先頭 2 件で読み取りを終え、4 件以上を求める検査で生成が止まる | [生成器](../scripts/update_catalog.py)で追加モデルの節を読み、後続の別の節にあるカードを除外する |
| 設定表とスキーマの両方に互換値があると、先に除いた値を表から再び候補へ加える | 候補を合わせてから旧値を除く。設定そのものと個別の候補の非推奨を分け、非推奨の設定でも有効な候補を残す |
| `default: null` と既定値の記載なしが同じ空欄になる | キーの有無を検査し、明示された `null` は表示用の文字列にする。TOML に書かないことを画面にも示す |
| 管理者用の設定値を選択して `d` を押すと削除確認が開く。詳細欄も真偽値の切り替えと候補選択を案内する | [キー操作](../src/app.rs)と[詳細欄](../src/ui.rs)で項目の編集制限を確認する。廃止・非推奨キーは引き続き削除・取り消しできる |
| 旧 `[profiles."work.example"]` を読み込むと配下の `model` が通常の追加設定として編集できる | [一覧生成](../src/fields.rs)でキーから元の定義を引き、参照専用の表から編集可能な行を生成しない |
| `[tui]` を削除すると、`max_conversation_width` の直前と行末、子テーブル内の設定の行末のコメントが失われる | [TOML 編集](../src/document.rs)で各キーの前置きと値の末尾のコメントも集め、次の項目か文書末尾に残す |

[日本語の設定説明](../data/settings-help.ja.json)は Claude Code 267 件、Codex 521 件。[候補の説明](../data/choice-help.ja.json)はそれぞれ 11 組と 27 組について出典・意味と値の型を確認した。設定パスごとに数えると 47 件と 121 件。説明を確認できなかった候補は未登録のままにした。個別アカウントのモデル利用可否、クラウド接続、管理者ポリシーの実機適用は検証していない。

## コードレビューと検証

`astro-sight` の review、symbols、metrics、refs、sequence、context、impact を使用した。変更前の 14 ファイルで関数など 345 件、最大の循環的複雑度は `handle_modal` の 61。候補の選択から編集・保存、設定一覧の階層化・検索、プロファイルの登録・解除、描画と入力の境界を追った。保存では構文検査、外部変更の再確認、ロック、バックアップと一時ファイルからの置換を確認した。秘密情報のマスク、異常な入力、未保存の変更、インストール先の引用もテストで確認した。外部エディターによる同時書き込みの完全な排他は保証しない。

分岐が集中するモーダル処理は各操作を独立してテストできており、今回の再現条件に必要な範囲で変更した。大規模な分割や速度を目的とした実装変更は行っていない。

- `make catalog-test` と `make ci` に成功。Python 41 件、Rust の単体 108 件・CLI 8 件・インストール 2 件が通った。通常のテストから除外される性能測定は別に実行した。`make build`、Ruff の検査と整形確認にも成功した。OS 別の処理に変更はなく、Windows 向けの検査は実行していない。
- [生成器のテスト](../scripts/test_update_catalog.py)は 3 件を追加し、既存の互換値・補足定義の検査も強化した。[Rust のテスト](../src/tests.rs)は 6 件を追加した。修正前の実装で 4 件の失敗を再現し、残る 2 件で新しい設定の検索・候補説明と保存を確認した。
- 一時プロファイルの疑似端末で Claude Code の空の設定を開き、ファイルが作成されないことを確認した。Codex は 60 列 × 16 行で検索、キャンセル、再選択、保存まで操作した。`mcp_oauth_credentials_store` だけが `auto` から `disabled` に変わり、引用したサーバー名、コメント、候補外のモデル ID とバックアップの内容を保った。

## 一覧生成の性能測定

変更前の `d6da43f` と変更後で、更新後の `data/`、Cargo.lock、Rust 1.100.1、リリースビルドの条件をそろえた。`mise exec -- cargo test --release --locked benchmark_settings_rows -- --ignored --nocapture` で変更前、変更後の順に 3 組を測定した。変更前は一時ディレクトリに展開したソースを `--manifest-path` で指定し、対象を `--bin ai-config-tui` に絞った。

各回とも条件ごとに 5 回の準備実行後に 25 回測定した。表は各 75 点の中央値と第 1～第 3 四分位数（両端を含む線形補間）。単位はマイクロ秒。

| 設定 | 追加件数 | 変更前の中央値 | 変更前の中央 50% | 変更後の中央値 | 変更後の中央 50% |
|---|---:|---:|---:|---:|---:|
| Claude Code | 0 | 705 | 683.0～794.0 | 708 | 614.5～814.5 |
| Claude Code | 1,000 | 2,808 | 2,260.0～6,676.0 | 3,556 | 2,695.5～7,235.5 |
| Codex | 0 | 17,958 | 10,012.0～42,302.5 | 11,365 | 5,764.5～35,155.0 |
| Codex | 1,000 | 42,059 | 14,873.5～72,375.0 | 26,317 | 9,576.5～51,507.0 |

[全 600 点の測定値と実行環境](maintenance-2026-12-12-benchmark.json)に、各回の中央値・最小値・最大値・四分位範囲と負荷を記録した。各回終了時の 1 分間のロードアベレージは 83.4～91.5（論理 CPU 8 個）。他の処理による負荷が大きく、この測定から高速化や低速化は断定できない。一覧生成で索引に項目の位置を持たせた目的は、参照専用の表を識別して子項目の編集を防ぐことにある。
