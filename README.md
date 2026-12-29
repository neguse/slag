# slag

slagは、シェーダー言語[Slang](https://shader-slang.org/)の処理系を1から作り直すプロジェクトである。
アプリケーションに組み込める1つのライブラリが、デスクトップ、WASM、iOS、Androidで同じ結果を返すことを目指す。

作っている途中である。
対応していない書き方には「未対応」という診断を出して止まる。

## 約束

- Slangで書かれたシェーダーがそのまま動く。互換は、上流のテストと言語仕様に照らして機械で確かめる。
- アプリケーションに軽く組み込める。ライブラリは、ファイル、スレッド、可変のグローバル変数、子プロセスを使わない。
- エラーを読めば、どこをどう直すかが分かる。
- 第三者のライブラリに依存しない。

## コマンドラインで使う

```sh
cargo build --release -p slag-cli
target/release/slagc shader.slang -entry main -stage compute -target metal -o shader.metal
```

`-target` には、`spirv`、`metal`、`wgsl`、`hlsl`、`glsl`、`dxil` などを書く。
オプションの名前は `slangc` と同じで、違うところは[docs/options.md](docs/options.md)に書いた。

## アプリケーションに組み込む

```sh
python3 tools/package.py --out out all
```

手元のRustに入っている環境の分を、まとめて作る。
足りない環境は、`rustup target add aarch64-linux-android` のように加える。

| 組み込む先 | 使うもの | 例 |
|---|---|---|
| iOSとmacOSのXcodeプロジェクト | `out/slag.xcframework` | [metal.swift](crates/slag-capi/examples/metal.swift) |
| CとC++ | `out/include/slag.h` と、`out` の環境ごとのフォルダーにある静的ライブラリか共有ライブラリ | [compile.c](crates/slag-capi/examples/compile.c)、[run.c](crates/slag-capi/examples/run.c) |
| ブラウザとNode.js | `out/wasm32-unknown-unknown` の `slag.js` と `slag.wasm` | 下の例 |
| Rust | クレート `slag` | [lib.rs](crates/slag/src/lib.rs)の説明 |

Android向けの共有ライブラリを作るには、環境変数 `ANDROID_NDK_HOME` でNDKの場所を渡す。

どの環境でも、ライブラリはファイルを自分で読まない。
足りないソースがあれば名前を返すので、アプリケーションが中身を渡して、もう一度呼ぶ。
JavaScriptでは、読む関数を渡せば、`compileWith` がこれを繰り返す。

```js
import { load } from "./slag.js";

const slag = await load("slag.wasm");
const session = await slag.createSession();
const request = { modules: [{ files: ["main.slang"] }], targets: [{ format: "wgsl" }] };
const result = await session.compileWith(request, async (path) => {
	const response = await fetch(path);
	return response.ok ? response.text() : null;
});
for (const message of result.messages) console.log(message.page);
if (result.status === "ok") device.createShaderModule({ code: result.source() });
```

多くのシェーダーが同じモジュールを使うなら、1つのセッションで続けてコンパイルすると速い。
セッションが、モジュールの検査の結果を覚えているからである。
`session.checks()` が返すバイト列を保存し、次の起動で `session.provideChecks()` に渡せば、最初の1本から検査を省ける。
Cでは `slag_session_checks` と `slag_provide_checks` を使う。

## エディタで使う

`slagd` は、Slangのソースを書く人を助ける言語サーバーである。
間違いの表示、説明、定義と参照の検索、補完、引数の案内、名前の変更、色分け、書式に答える。

```sh
cargo build --release -p slag-lsp
```

`target/release/slagd` ができるので、`slangd` の代わりにこのファイルを起動するようにエディタを設定する。
引数は要らず、標準入力と標準出力で言語サーバープロトコルを話す。

Visual Studio CodeのSlang拡張では、設定 `slang.slangdLocation` にこのファイルの場所を書く。
Neovim 0.11以降では、`init.lua` に次のように書く。

```lua
vim.lsp.config("slagd", {
  cmd = { "/path/to/slagd" },
  filetypes = { "shaderslang", "hlsl" },
  root_markers = { ".git" },
})
vim.lsp.enable("slagd")
```

`slang.additionalSearchPaths` や `slang.predefinedMacros` などの設定は、`slangd` と同じ名前で読む。
書式には[clang-format](https://clang.llvm.org/docs/ClangFormat.html)を使う。
`PATH` にないときは、`slang.format.clangFormatLocation` で場所を指す。

## 確かめる

1つのコマンドが、手元の機械で確かめられることを、すべて確かめる。

```sh
python3 tools/check.py
```

Rust 1.100以降、Python 3、Git、CMake、Ninja、C++のコンパイラが要る。
上流のソースと検証器は、最初の1回に取ってきて `target/upstream` に置く。
道具がなくて確かめられなかったことは、最後に一覧で出る。
それぞれの段の中身は、[docs/conformance.md](docs/conformance.md#手元ですべてを確かめる)に書いた。

## 文書

| 文書 | 内容 |
|---|---|
| [docs/scope.md](docs/scope.md) | Slangの規模と中身、slagの対象範囲とその理由、行数の見積もり、進める順序 |
| [docs/architecture.md](docs/architecture.md) | 構造、ホストとの境界、データの形、診断、予算、実装言語と依存 |
| [docs/conformance.md](docs/conformance.md) | 互換の定義、上流と食い違うときの扱い、検証する仕組み |
| [docs/options.md](docs/options.md) | `slangc` のオプションごとの扱いと、C、JavaScriptで同じことを頼む項目 |

## 用語

1つの概念に1つの語を使う。

| 用語 | 意味 |
|---|---|
| 上流 | [shader-slang/slang](https://github.com/shader-slang/slang)にある既存の処理系 |
| 仕様 | [shader-slang/spec](https://github.com/shader-slang/spec)にある言語仕様書 |
| 基準リビジョン | 互換の対象として固定した、上流と仕様のコミット |
| ホスト | slagを組み込むアプリケーション |
| セッション | ホストが作る、コンパイルの作業場所。同時に使えるのは1つのスレッドだけ |
| コアライブラリ | `float3`、`mul`、`Texture2D` などを宣言する、処理系付属のライブラリ |
| 標準モジュール | `neural` や `numerics` など、利用者が `import` して使う上流付属のモジュール |
| イメージ | コアライブラリの宣言を名前で引けるように並べた、読み取り専用のバイト列。slagのビルドのときに作る |
| 検査の結果 | 間違いのないモジュールについて、セッションが覚えておくもの。次に同じモジュールを使うプログラムの検査を省く |
| 汎用IR | ジェネリクスを残した中間表現 |
| 単相IR | ジェネリクスを具体的な型に展開した中間表現 |
| 配置 | 型のオフセットと、バインディングの番号を決めること。また、その結果 |
| 目的IR | 出力先で許される命令と型だけになった中間表現 |
| 工程 | コンパイラの中の、14に分けた仕事の1つ |
| 段階 | 開発を進める順番の区切り |
| 判定元 | テストの正しい結果を教えるもの。仕様、上流のテスト、上流のバイナリなど |
| 台帳 | 上流のテスト行と仕様の例を1件ずつ、判定結果とともに記録したファイル |

## ライセンス

上流と同じ[Apache-2.0 WITH LLVM-exception](LICENSE)である。
ほかの著作物から使った部分と、その表示は[THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)にある。
アプリケーションに組み込んで配るときは、`tools/package.py` が作るフォルダー `licenses` の中身を添える。
