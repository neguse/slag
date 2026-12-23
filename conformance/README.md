# 台帳と実行器の使い方

ここには、互換の判定に使うデータを置く。
判定の考え方は[docs/conformance.md](../docs/conformance.md)に書いてある。

| ファイル | 内容 | 書き方 |
|---|---|---|
| `pinned.tsv` | 基準リビジョンと、その件数 | 手で書く |
| `ledger.tsv` | 台帳。テスト行と仕様の例を1件1行で持つ | `update` が書く。既知の差と理由は手で書く |
| `diagnostics.tsv` | 診断の注釈を、重さ、番号、位置に直した期待値 | `expect` が書く |
| `reasons.md` | 台帳に書く理由の一覧 | 手で書く |

## 用意するもの

上流のソースと仕様のクローン、上流の配布バイナリの `bin` フォルダを、環境変数で渡す。

```sh
export SLANG_SOURCE=... SLANG_SPEC=... SLANG_BIN=...
```

テストは、上流のソースから `target/conformance` へ写したものの中で動かす。
上流の答えもそこに保存し、2回目からは上流を起動しない。

## 毎日の使い方

`SLAGC` を設定するか `--slagc` を付けると `slagc` を、付けないと上流のバイナリを判定する。

```sh
alias sc='cargo run -q -p slag-conformance --'
sc run --slagc target/debug/slagc tests/bugs          # パスで選んで動かし、失敗の理由を見る
sc run --slagc target/debug/slagc --kind console --sample 100
sc run --slagc target/debug/slagc tests/bugs/gh-10328.slang --index 0 --verbose
sc update --slagc target/debug/slagc --kind console   # 結果を台帳に書く
sc check --slagc target/debug/slagc                   # 合格だった行が合格のままかを確かめる
sc check --ledger-only                                # 件数と理由だけを確かめる
sc summary                                            # 種類と状態ごとに数える
```

`slagc` が守る約束は、`crates/slag-conformance/src/subject.rs` と `job.rs` の先頭に書いてある。
