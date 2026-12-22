# 2026 年 12 月 23 日の定期点検

## 設定一覧

[Claude Code 2.1.355](https://github.com/anthropics/claude-code/releases/tag/v2.1.355) と [Codex 0.179.0](https://github.com/openai/codex/releases/tag/rust-v0.179.0) を確認した。日本時間の 12 月 23 日、同梱データの確認日は UTC の 12 月 22 日。[生成元 8 件](../data/settings-catalog.json) を別途取得し、前回の一覧と補足・状態を使った再生成結果が `make catalog` とバイト単位で一致した。

- Claude Code は 270 項目から 271 項目に増えた。[設定索引](https://code.claude.com/docs/en/settings-reference)の 265 行から、`strictPluginOnlyCustomization` の配列内の文字列 4 件を除いた 261 キー、補足 9 件、廃止済みの 1 件を収録した。別名や補足は[更新履歴](https://github.com/anthropics/claude-code/blob/v2.1.355/CHANGELOG.md)、[Desktop](https://code.claude.com/docs/en/desktop#managed-settings)、[公式 SDK 0.3.355](https://www.npmjs.com/package/@anthropic-ai/claude-agent-sdk/v/0.3.355) の型定義とも照合した。
- 新しい [`sandbox.filesystem.ask`](https://code.claude.com/docs/en/settings-reference#sandbox-filesystem-ask) はパスとオブジェクトを混在させられる。管理者以外の権限ルールの制限、代替モデルと既定モデルの説明を更新した。[モデルの別名](https://code.claude.com/docs/en/model-config#model-aliases)は 9 件のまま。モデル ID の自由入力と候補ごとの説明は維持した。
- Codex は 1,402 項目を維持した。[設定表](https://learn.chatgpt.com/docs/config-file/config-reference)の 341 行は代入例と引用が必要なキーを正規化して照合した。[スキーマ](https://learn.chatgpt.com/docs/config-schema.json)は[公開版](https://github.com/openai/codex/blob/def35dcf1e9d26e96d542cbe87d9db15d088cb6b/codex-rs/core/config.schema.json)と一致し、旧 profiles 表の子を除いて別途たどった 1,339 パスに漏れはなかった。機能フラグの参照コミットと[確認済みの状態](../data/confirmed-status.json)の根拠は引き続き有効だった。

## 編集と表示

追加設定の `httpHeaders` 内にある Cookie が通常の一覧に表示されていた。ヘッダー名の判定にキャメルケースを加え、親が持つ値も伏せる。編集画面と保存差分には従来どおり値が出る。

一時プロファイルで混在配列を検索・編集・保存し、構文エラーからの復帰、無変更時の保持、削除と取り消し、既存の兄弟キーを確認した。TOML はインラインテーブルのコメント、ドットを含むサーバー名、プロファイル間の値・マスク・候補の分離を検証した。疑似端末でも修正前の表示漏れと修正後のマスク・解除を確認した。実アカウントや管理者ポリシーによる機能の利用可否は検証していない。

## 一覧生成の計測

Apple M2、macOS 27.3、Rust 1.100.1。変更前の `e9920f5` のソースと変更後の `9bf423b` を、同じカタログと serde_json 1.0.157 で比較した。処理の内訳を調べるため、変更前の一時コピーで時刻を記録した。追加 0 件の Codex では定義の複製が 598 µs、値の探索が 48 µs、階層構築が 1,741 µs だった。下表は計測用の処理を取り除いた結果。

パス・説明・候補を共有し、具体名と独自候補を加える行だけ複製する。表示順と同階層の索引は既存の依存に含まれる `indexmap` にまとめた。TOML は値とテーブル種別を一度の探索で調べる。値を含む一覧全体のキャッシュは、編集・取り消し・プロファイル切り替え時に古い値を表示するリスクがあるため見送った。

`mise exec -- cargo test --release --locked --bin ai-config-tui benchmark_settings_rows -- --ignored --nocapture` で作ったテストバイナリを `/usr/bin/time -l` で実行。各版 10 回、ペアごとに実行順を反転した。各条件で準備 5 回、計測 25 回。各回の中央値の中央値と、括弧内にその範囲を示す。[測定値](maintenance-2026-12-23-benchmark.json)の一覧生成時間は µs、最大常駐メモリはバイト単位。

| 条件 | 変更前 | 変更後 | 減少率 |
|---|---:|---:|---:|
| Claude Code 追加 0 件 | 442.5 (347–542) | 202.5 (159–224) | 54.2% |
| Claude Code 追加 1,000 件 | 1,957 (1,743–2,461) | 1,578 (1,444–1,822) | 19.4% |
| Codex 追加 0 件 | 2,893.5 (2,390–3,256) | 1,683.5 (1,403–1,973) | 41.8% |
| Codex 追加 1,000 件 | 4,774.5 (4,399–5,170) | 3,237.5 (2,938–3,772) | 32.2% |
| 最大常駐メモリ (MiB) | 17.27 (16.59–20.23) | 13.06 (12.45–13.47) | 24.4% |

## 待機時の計測

`make release` 相当のバイナリを一時ホームの疑似端末 (150 列 × 40 行) で起動した。Codex にモデル名だけを設定し、初期描画を 1.6 秒待ってから 3 秒間入力せず、`ps -o time=` の差と端末に出たバイト数を各版 5 回測った。従来は 200 ミリ秒ごとに再描画し、CPU 時間は中央値 90 ミリ秒 (90〜100)、出力は中央値 375 バイト (350〜375) だった。イベント待ちに変えた後は全回で CPU 時間の増分が計測分解能 (10 ミリ秒) 未満、出力は 0 バイトだった。端末サイズの変更、貼り付けによる検索、終了も各回で検証した。

## 検証結果

`make ci` でカタログ生成器 42 件、Rust 単体 115 件、CLI 8 件、インストール 2 件が成功した。通常は除外する性能計測も別途実行した。`make build`、`make release`、`actionlint` が成功した。疑似端末で Claude Code の設定の保存と、Codex の候補変更時のコメント保持を確認した。
