# 2026 年 12 月 20 日の定期点検

[Claude Code 2.1.353](https://github.com/anthropics/claude-code/releases/tag/v2.1.353) と [Codex 0.179.0](https://github.com/openai/codex/releases/tag/rust-v0.179.0) の公開資料で設定一覧を更新した。確認日は日本時間で 12 月 20 日、同梱データの確認日は UTC で 12 月 19 日。

| 設定 | 更新前 | 追加 | 削除 | 更新後 |
|---|---:|---:|---:|---:|
| Claude Code | 267 | 3 | 0 | 270 |
| Codex | 1,376 | 26 | 0 | 1,402 |

## 公式資料との照合

[生成元 8 件と SHA-256](../data/settings-catalog.json) を確認した。更新前のカタログ、今回の生成器、補足、確認済みの状態と、別途取得した資料を一時ディレクトリに置いて再生成し、`make catalog` の出力とバイト単位で一致することを確認した。

### Claude Code

[設定索引](https://code.claude.com/docs/en/settings-reference)の 264 行のうち、`strictPluginOnlyCustomization` の配列内の文字列 4 件を除く 260 キーを収録した。ほかに[補足](../data/catalog-supplement.json) 9 件と廃止済みの `subagentStatusLine` を保持している。[モデル](https://code.claude.com/docs/en/model-config)の別名 9 件と[出力スタイル](https://code.claude.com/docs/en/output-styles)の標準候補 4 件は前回と同じ。

- 端末の管理者が指定する `inferenceIdpOidc`、デスクトップ用の管理者設定 `allowMobileSimulatorToolsOutsideSandbox`、`~/.claude.json` の `showNotificationPreviews` を参照表示に追加した。設定表に見出しが新設された `allowNestedModelAccessUnderForceLogin` は補足から外した。残る補足は[更新履歴](https://github.com/anthropics/claude-code/blob/v2.1.353/CHANGELOG.md)、[Desktop の管理者設定](https://code.claude.com/docs/en/desktop#managed-settings)、[公式 SDK 0.3.353](https://www.npmjs.com/package/@anthropic-ai/claude-agent-sdk/v/0.3.353) の型定義などと照合した。
- `theme` の既定値は `auto` に変わった。`feedbackDrafts` は廃止。[advisor の非推奨告知](https://code.claude.com/docs/en/advisor)は機能名から始まり、従来の生成器が読み落としていた。`advisorModel` の説明の冒頭だけを判定し、設定済みなら編集できるようにした。

### Codex

[配信スキーマ](https://learn.chatgpt.com/docs/config-schema.json)は[公開版のファイル](https://github.com/openai/codex/blob/def35dcf1e9d26e96d542cbe87d9db15d088cb6b/codex-rs/core/config.schema.json)と一致した。[設定表](https://learn.chatgpt.com/docs/config-file/config-reference)の 341 行のうち代入例 1 行を除く 340 キーと、スキーマの参照・合成・任意名・配列要素を別途たどった 1,339 パスを照合した。旧 profiles 表の子は展開していない。ドットを含む通知キーは引用して照合した。[モデル](https://learn.chatgpt.com/docs/models)は推奨 2 件と追加 5 件を維持した。

- [機能フラグ](https://github.com/openai/codex/blob/def35dcf1e9d26e96d542cbe87d9db15d088cb6b/codex-rs/features/src/lib.rs) 5 件、ゲートウェイの認証用ヘッダー 3 件、[スキル一覧の形式](https://github.com/openai/codex/blob/def35dcf1e9d26e96d542cbe87d9db15d088cb6b/codex-rs/ext/skills/src/prompt_catalog/catalog_tests.rs#L22-L52) 1 件、端末 UI 3 件を追加した。
- フックの共通定義にある `includeWorkspaceRoots` を 14 パスに追加した。入力に `workspace_roots` が加わるのは PreToolUse、PostToolUse、Stop、SubagentStop の 4 イベント。
- `features.defer_environment_context` と `features.guardianv2.async_elastic_sections` は廃止。後者は `sync_elastic_budgeting` と `sync_elastic_sections` を使う。既存の[管理者向け制限と廃止の根拠](../data/confirmed-status.json)も公開版で再確認した。

## 編集と一覧の検証

廃止された `features.apps_mcp_path_override` の子を、空のファイルでも新規設定できた。生成時に親を特定し、上記の非同期レビュー用の表も含めて計 6 件の子を親の行にまとめた。親が設定済みなら参照・削除・取り消しができる。引用されたドットを含む別名や、まだ使える非推奨の表は対象に含めない。

`make ci` で生成器 42 件、Rust 112 件、CLI 8 件、インストール 2 件が成功した。候補外の値を残したままのキャンセル、選択・保存・未設定への変更、TOML のコメント、プロファイル間での候補の分離を一時ファイルで検証した。`make check`、`make build`、`actionlint` も成功した。実アカウントでの各機能の利用可否や端末管理ポリシーの適用は検証していない。

`depup --install --include-pinned` では直接依存 12 件とツール 2 件に更新はなかった。GitHub Actions は 7 種類の参照 15 か所を同一メジャーのコミット SHA に固定した。

## 一覧生成の計測

予備測定で、空の設定から各行を組み立てる処理に、階層化と解放を合わせた時間の 2 倍以上かかっていた。プロバイダーごとに定義と日本語名の結合と索引作成を初回だけにし、出典・型の例・既定値などは同梱データへの参照を使った。警告行の分類と通常行の階層化を 1 回の走査にまとめた。設定値、マスクの状態、独自のプロバイダー候補は共有しない。

Apple M2、macOS arm64、Rust 1.100.1 で `74846ce` と `67d1ba8` に同一の更新済みデータを使用した。次のコマンドで作るテストバイナリを各 10 回、先に実行する版を毎回入れ替えて計測した。各条件で準備 5 回の後に 25 回計測した中央値を取り、その 10 回分の中央値と範囲を示す。単位は µs。[各回の測定値](maintenance-2026-12-20-benchmark.json)の base が変更前、final が変更後。

```bash
mise exec -- cargo test --release --locked --bin ai-config-tui benchmark_settings_rows -- --ignored --nocapture
```

| 対象 | 追加項目 | 変更前（範囲） | 変更後（範囲） | 短縮率 |
|---|---:|---:|---:|---:|
| Claude Code | 0 | 524（437–634） | 272.5（235–399） | 48.0% |
| Claude Code | 1,000 | 1,811（1,625–2,130） | 1,509（1,324–1,748） | 16.7% |
| Codex | 0 | 4,956.5（4,516–5,483） | 2,154.5（1,911–3,060） | 56.5% |
| Codex | 1,000 | 6,674（5,387–10,488） | 3,910（3,127–4,350） | 41.4% |

4 条件とも中央値は短縮した。Claude Code の追加 1,000 件では範囲が重なり、10 組のうち 2 組で変更後の方が遅かった。`/usr/bin/time -l` の最大常駐メモリの中央値は 16.67 MiB から 17.01 MiB に約 2% 増えた。静的定義を保持する費用があるが、範囲は重なっており増加分のすべてをこの変更に帰属できない。起動時の初回構築や端末への描画は一覧生成の計測に含めていない。
