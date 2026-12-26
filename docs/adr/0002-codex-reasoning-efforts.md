# 0002 Codex の推論レベルを公開版のモデル別対応表から取得する

採用 (2026-12-26)

[設定リファレンス](https://learn.chatgpt.com/docs/config-file/config-reference)は推論レベルの例を挙げている。スキーマの型は空でない文字列で、候補の列挙はない。従来の生成器は例の 6 値を固定していたため、[Codex 0.180.0 のモデル別対応表](https://github.com/openai/codex/blob/cc8ab2ea5654c15673ca3095fee461c88429a0c3/codex-rs/models-manager/models.json)で GPT-6.3 Astra にある `persistent` が候補から漏れた。

生成時に、[公式モデルページ](https://learn.chatgpt.com/docs/models#recommended-models)の推奨モデルと追加モデルを掲載順にたどる。各モデルの `slug` で公開版の `supported_reasoning_levels` を引き、重複を除いて `model_reasoning_effort` と `plan_mode_reasoning_effort` の候補にする。機能フラグと同じコミットに固定し、取得元と SHA-256 を記録する。対応表にモデルや推論レベルがない場合は、候補が欠けたまま配布しないよう生成を止める。

対応表を無条件に全件使うと、旧モデル専用の値も候補になる。選択中のモデルだけで絞る案も見送った。個別の接続先や契約で利用可能な値が変わり、利用者が別の設定層でモデルを選ぶ場合もある。このツールは実行時に通信せず、候補外の値の保持と自由入力を引き続き提供する。
