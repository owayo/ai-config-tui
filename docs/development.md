# 開発

[README](../README.md)

## 準備と検査

<!-- standard:dev:start -->
[mise](https://mise.jdx.dev/) が必要です。ツールの版は `mise.toml` で固定しています。

```bash
make setup   # ツールチェーン (mise) と依存を取得する
make ci      # CI と同じ検査 (書き換えない)
```

| コマンド | 説明 |
|---|---|
| `make setup` | ツールチェーン (mise) と依存を取得する |
| `make build` | デバッグ版をビルドする |
| `make release` | リリース版をビルドする |
| `make run` | デバッグ版を実行する (引数は ARGS="...") |
| `make test` | テストを実行する |
| `make lint` | clippy を警告ゼロで通す |
| `make fmt` | コードを整形する (書き換える) |
| `make fmt-check` | 整形済みかを確かめる (書き換えない) |
| `make check` | 整形と静的検査 (書き換えない) |
| `make ci` | CI と同じ検査 (書き換えない) |
| `make install` | リリース版を INSTALL_PATH (既定 /usr/local/bin) に入れる |
| `make uninstall` | INSTALL_PATH から取り除く |
| `make clean` | ビルド成果物を消す |

`make` でターゲットの一覧を表示します。リリースは GitHub Actions で行います (**Actions → Release → Run workflow**)。
<!-- standard:dev:end -->

## 公式設定の一覧の更新

同梱の一覧は `make catalog` で公式資料から作り直します。curl と通信が要ります (Python は `mise.toml` で固定しています)。通常の起動とビルドでは同梱のデータを使います。

```bash
make catalog        # 公式資料から設定の一覧を作り直す (通信が要る)
make catalog-test   # カタログ生成器のテストを実行する (通信は要らない)
```

カタログ生成器のテストは `make test` と `make ci` にも含まれます。

Codex の機能フラグの段階は、`scripts/update_catalog.py` の `CODEX_RELEASE` が指す公開版 (タグとコミット) のソースから読みます。公式の設定表・スキーマの外で確かめた廃止・非推奨は、根拠の URL と確認した版を付けて `data/confirmed-status.json` に記録します。

Codex の推論レベルは、公式ページの推奨モデル・追加モデルと、同じ公開版の `codex-rs/models-manager/models.json` を照合して作ります。モデルを照合できない場合、公開版と資料の更新時期を確認します。保存済みの資料から再現する場合は、`--source-dir` の直下にこのファイルを `codex-model-catalog` という名前で置きます。ほかの取得名と URL は [同梱カタログ](../data/settings-catalog.json) の `sources` で確認できます。[ADR 0002](adr/0002-codex-reasoning-efforts.md) に判断の理由があります。

Claude Code には、設定リファレンスに載らず、公式 SDK の型定義だけにある設定があります。生成器は `CLAUDE_SDK_VERSION` が指す SDK の型定義を一覧と照合し、説明できないキーがあれば止まります。見つかったキーは `data/catalog-supplement.json` に、一覧に加えるなら `settings`、加えないなら理由を付けて `excluded` に書きます。

## 設定一覧の性能計測

設定一覧の生成時間は、次のコマンドで計測できます。通常のテストでは実行しません。

```bash
mise exec -- cargo test --release --locked benchmark_settings_rows -- --ignored --nocapture
```

Claude Code・Codex それぞれについて、未設定のファイルと追加 1,000 項目のファイルを使います。5 回の準備実行後に 25 回計測し、各回の時間と中央値・最小値・最大値を表示します。

## データファイル

| ファイル | 中身 |
|---|---|
| [data/settings-catalog.json](../data/settings-catalog.json) | 公式資料から取得したキー・型・選択肢・適用範囲と、取得元の SHA-256。`make catalog` が書き出す |
| [data/settings-help.ja.json](../data/settings-help.ja.json) | 日本語の設定名と説明 |
| [data/choice-help.ja.json](../data/choice-help.ja.json) | 候補ごとの説明。プロバイダー・設定のパス・JSON の値と型で照合する |
| [data/confirmed-status.json](../data/confirmed-status.json) | 公式の設定表・スキーマの外で確かめた廃止・非推奨と、その根拠。`make catalog` が読む |
| [data/catalog-supplement.json](../data/catalog-supplement.json) | 公式表の見出しにない設定・別名の定義と出典、一覧に加えないキーとその理由。`make catalog` が読む |

## 定期点検の記録

- [2026-11-12](maintenance-2026-11-12.md)
- [2026-11-18](maintenance-2026-11-18.md)
- [2026-12-01](maintenance-2026-12-01.md)
- [2026-12-09](maintenance-2026-12-09.md)
- [2026-12-12](maintenance-2026-12-12.md)
- [2026-12-20](maintenance-2026-12-20.md)
- [2026-12-23](maintenance-2026-12-23.md)
- [2026-12-25](maintenance-2026-12-25.md)
- [2026-12-26](maintenance-2026-12-26.md)
