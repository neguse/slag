# 台帳と実行器の使い方

ここには、互換の判定に使うデータを置く。
判定の考え方は[docs/conformance.md](../docs/conformance.md)に書いてある。

| ファイル | 内容 | 書き方 |
|---|---|---|
| `pinned.tsv` | 基準リビジョンと、その件数。取得するものの版とハッシュ | 手で書く |
| `ledger.tsv` | 台帳。テスト行と仕様の例を1件1行で持つ | `update` が書く。既知の差と理由は手で書く |
| `diagnostics.tsv` | 診断の注釈を、重さ、番号、位置に直した期待値 | `expect` が書く |
| `rules.txt` | 出力した文字列のテストの規則のうち、同じ事実を別の書き方で調べるもの | 手で書き、`rules` で確かめる |
| `reasons.md` | 台帳に書く理由の一覧 | 手で書く |

## 用意するもの

上流のソースと仕様のクローン、上流の配布バイナリの `bin` フォルダを、環境変数で渡す。
次のコマンドは、`pinned.tsv` にあるリビジョンと版を `target/upstream` に取得し、設定する値を表示する。

```sh
python3 tools/upstream/fetch.py target/upstream       # SLANG_SOURCE=... SLANG_SPEC=... SLANG_BIN=...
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
sc check --slagc target/debug/slagc                   # 合格だった行が合格のままで、説明のない失敗がないことを確かめる
sc check --ledger-only                                # 件数と理由だけを確かめる
sc summary                                            # 種類と状態ごとに数える
```

次の判定には、別に作るプログラムが要る。
なければ、その判定だけを飛ばす。

| 判定 | 渡し方 | 作り方 |
|---|---|---|
| MSLの実行 | `--metal-run`、`METAL_RUN` | [docs/conformance.md](../docs/conformance.md#gpuでの判定) |
| SPIR-Vの実行 | `--vulkan-run`、`VULKAN_RUN`。ドライバーは `--vulkan-driver`、`VULKAN_DRIVER` | [docs/conformance.md](../docs/conformance.md#gpuでの判定) |
| DXILの実行 | `--direct3d-run`、`DIRECT3D_RUN`。ドライバーは `--direct3d-adapter`、`DIRECT3D_ADAPTER` | [docs/conformance.md](../docs/conformance.md#gpuでの判定) |
| デバッグ情報 | `--spirv-debug`、`SPIRV_DEBUG` | `python3 tools/upstream/debugger.py --source "$SLANG_SOURCE" --out target/upstream/debugger` |

`debugger.py` は、上流のソースにあるSPIR-Vのデバッガから、テストの指示どおりに動くプログラムを作る。
クローンには `fetch.py` が取得するサブモジュールが要る。

## 文字列の規則を書き直す

考え方は[出力した文字列の判定](../docs/conformance.md#出力した文字列の判定)に書いてある。

```sh
sc compare --slagc target/debug/slagc tests/spirv     # 不合格の規則を、上流とslagの出力の近い行と並べる
sc rules --slagc target/debug/slagc tests/spirv       # 書き直した規則を、両方の出力で確かめる
```

`compare` に `--texts フォルダの絶対パス` を付けると、両方の出力の全文も残す。
書き直した規則で合格した行は、`compare` に出ない。

`rules.txt` には、テストのパスとハッシュの行に続けて、置き換える行の番号と新しい規則を書く。

```text
tests/spirv/example.slang 0123456789ab
  12 CHECK: OpFAdd %float
  14-16 CHECK-DAG: OpDecorate %{{.*}} Binding 0
```

- ハッシュは、台帳にあるそのテストのものである。
- 番号は、元のテストの中の行である。`14-16` は、3行の規則をまとめて置き換える。
- 同じ番号の行をいくつも書くと、その場所にすべての規則を順に置く。
- 規則の始めの名前は、置き換える規則と同じにする。

`rules` は、次のどれかがあると失敗する。

- 何も置き換えない規則、または、ハッシュの合わないテスト
- 上流かslagの出力で成り立たない規則
- 出力の行の3分の1より多くに当てはまるか、空の出力でも成り立つ、何も調べていない規則
- 元の規則のままで、slagが合格するテスト

既知の差にした行は、`update` で動かし直しても、合格するまで既知の差のままである。

`slagc` が守る約束は、`crates/slag-conformance/src/subject.rs` と `job.rs` の先頭に書いてある。
