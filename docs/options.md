# コマンドラインのオプション

`slagc` は、`slangc` のオプションの表にあるものをすべて知っている。
ビルドの手順で `slangc` を `slagc` に置き換えるとき、コマンドラインを書き換えなくて済むようにするためである。

それぞれのオプションは、次の3つのどれかになる。

| 扱い | 決め方 |
|---|---|
| 従う | 出力や診断が変わるもの。ライブラリの設定にし、`slagc` はその値を入れるだけにする |
| 効果がない | 上流の内部や、上流が呼び出す外部のツールだけに効くもの。受け取って何もしない |
| 断る | 受け取ると、起きていないことを利用者が起きたと思うもの。診断を出して終了コード77で止まる |

`slagc -h` は、同じ内容を英語で表示する。
この文書と `slagc -h` の内容が食い違わないことは、テストで確かめる。

終了コードは、次のどれかになる。

| 終了コード | 意味 |
|---|---|
| 0 | 頼まれたことをすべて終えた |
| 1 | コマンドラインが間違っている。または、`-run` や `-run-main` で動かしたプログラムが途中で止まった |
| 2 | プログラムに間違いがある。または、結果をファイルに書けない |
| 77 | まだ対応していないものを、プログラムかコマンドラインが使っている |
| 101 | slagに不具合がある |

## 従うオプション

「C」の列は、[slag.h](../crates/slag-capi/include/slag.h)で同じことを頼む項目である。
JavaScriptでは、同じ項目を `searchPaths` のように書く。
Rustでは、`Request` と `CodeTarget` に対応する項目がある。
「なし」のものは、ホストが自分でするか、必要としない。
理由は[コマンドラインにだけあるもの](#コマンドラインにだけあるもの)に書いた。

### 入力と言語

| オプション | 効果 | C |
|---|---|---|
| `-D<name>[=<value>]` | マクロを定義する | `defines` |
| `-I<path>` | `#include` と `import` のファイルを探す場所を足す | `search_paths` |
| `-lang <language>` | この後のファイルの言語を決める。`slang`、`hlsl`、`glsl` のどれかである。`mono-ir` は、`-mono-ir` が書いたテキストを表す | `slag_module_desc.language` |
| `-std <version>` | 版を書いていないソースの、言語の版を決める | `language_version` |
| `-module-name <name>` | Slangのファイルをまとめたモジュールの名前を決める | `slag_module_desc.name` |
| `-allow-glsl` | すべてのファイルをGLSLとして読む。`-lang glsl` の古い書き方である | `slag_module_desc.language` |
| `-experimental-feature` | まだ変わりうるモジュールと書き方を許す | `allows_experimental_modules` |
| `-unscoped-enum` | `class` のない `enum` の値を、`enum` の名前なしで使えるようにする | `has_unscoped_enums` |
| `-disable-short-circuit` | `&&` と `\|\|` の両辺を必ず計算する | `evaluates_both_operands` |
| `-zero-initialize` | 初期値のない変数を0から始める。型が最初の値を決めていれば、その値から始める | `zeroes_variables` |
| `-Gec` | HLSLのソースで、グローバルなパラメータへの代入を許す | `allows_assigned_parameters` |
| `-fhlsl-methods-mutating-by-default` | HLSLのメソッドが、自分の構造体を変えられるようにする | `has_mutating_methods` |
| `-enable-effect-annotations` | 変数の後ろの `<string name = "x";>` を読み飛ばす | `skips_annotations` |
| `-enable-experimental-dynamic-dispatch` | `dyn` を使えるインターフェースと型を、言語の版で制限しない | `allows_any_dyn` |
| `--` | この後ろをすべてファイルとして読む。`-` は標準入力を表す | なし |

`-zero-initialize` は、関数の中の変数、`static` 変数、コンストラクターが値を設定しないフィールドに効く。
`groupshared` の変数、インターフェース型の変数、テクスチャのように0がない型の変数は、値のないまま始まる。

`-Gec` で代入できるのは、数値、テクスチャ、サンプラー、`StructuredBuffer`、`ByteAddressBuffer` のパラメータと、定数バッファのメンバーである。
シェーダーは自分の写しを変え、写しは実行のたびにホストが渡した値から始まる。
`const`、特殊化定数、リソースを含む構造体、`ParameterBlock`、`tbuffer` には代入できない。

ファイルを1つも書かないと、何もコンパイルせずに終了コード0で終わる。
これは上流と同じだが、`slagc` は警告S0903も出す。

### エントリポイントと出力先

| オプション | 効果 | C |
|---|---|---|
| `-entry <name>` | この関数をコンパイルする。ないときは、`[shader]` の付いた関数をすべてコンパイルする | `entries` |
| `-stage <stage>` | 直前の `-entry` のステージを決める | `slag_entry_desc.stage` |
| `-specialize <type>` | 直前の `-entry` のジェネリック引数を決める | `slag_entry_desc.arguments` |
| `-conformance <type>:<interface>[=<number>]` | ホストだけが値を作る型を、インターフェースの候補に足す | `conformances` |
| `-target <target>` | 出力の種類を決める | `slag_target_desc.format` |
| `-profile <profile>[+<capability>...]` | 出力先の版と機能を決める。ないときは、どの版と機能も使ってよい | `version_major`、`version_minor`、`capabilities` |
| `-capability <capability>[+<capability>...]` | 出力先の機能を足す | `capabilities` |
| `-restrictive-capability-check` | プロファイルが別の出力先のものでも、足りない機能を誤りにする | `restricts_capabilities` |
| `-ignore-capabilities` | コアライブラリとソースが求める機能を調べない。出力先のコンパイラが受け付けないコードになるときは、これを付けても誤りになる | `ignores_capabilities` |
| `-whole-program` | すべてのエントリポイントを1つの出力にする。`export` した関数も、[ほかのコードから呼べる形](architecture.md#ほかのコードが呼ぶ関数)で入れる。DXILではライブラリになる | `library` |
| `-o <path>` | 出力するファイルを決める。`-` は標準出力を表す。エントリポイントがなくてファイルが空になるときは、警告する | なし |
| `-no-codegen`、`-skip-codegen` | 検査と配置だけを行い、コードを出力しない | `only_reflection` |
| `-E`、`-output-preprocessor` | プリプロセッサを通した字句だけを出力する | `SLAG_PREPROCESSED` |

`-target` が複数あるとき、`-o` のファイルは、名前の拡張子が表す出力先のものになる。
`-target` がないときも、拡張子が出力先を決める。
1つの出力先に `-o` を複数書けるのは、`-entry` と同じ数のときだけである。
このとき、ファイルは `-entry` と同じ順で対応する。

`-profile` と `-fp-mode precise` は、`-target` が複数あるときは、それぞれの `-target` の後ろに書く。

`-target hlsl` に `sm_5_0` か `sm_5_1` を付けると、WindowsのSDKにあるコンパイラ `fxc` のためのコードを書く。
付けないときと、6.0以降では、`dxc` のためのコードを書く。

`-E` は、ファイルごとに1行を標準出力に書き、`-o` に従わない。
これは上流と同じである。

### 配置とバインディング

| オプション | 効果 | C |
|---|---|---|
| `-matrix-layout-column-major` | 行列を列ごとに置く。コマンドラインの既定である | `matrix_order` |
| `-matrix-layout-row-major` | 行列を行ごとに置く。ライブラリの既定である | `matrix_order` |
| `-bitfield-packing-rules <rules>` | ビットフィールドの詰め方を決める | `bit_packing` |
| `-msvc-style-bitfield-packing` | `-bitfield-packing-rules legacy-msb-first-msvc` の古い書き方である | `bit_packing` |
| `-preserve-params` | 使われないパラメータも出力で宣言する | `keeps_parameters` |
| `-fvk-b-shift`、`-fvk-t-shift`、`-fvk-s-shift`、`-fvk-u-shift` | レジスタから決まるバインディングの番号をずらす | `shifts` |
| `-fvk-bind-globals <n> <set>` | グローバルな値をまとめたバッファの場所を決める | `globals_binding`、`globals_set` |
| `-fvk-use-scalar-layout`、`-force-glsl-scalar-layout` | バッファを隙間なく配置する | `constant_rules`、`storage_rules` |
| `-fvk-use-dx-layout` | 定数バッファをDirect3Dの規則で、ほかのバッファを隙間なく配置する | `constant_rules`、`storage_rules` |
| `-fvk-use-c-layout` | バッファをC言語の規則で配置する | `constant_rules`、`storage_rules` |
| `-fvk-use-gl-layout` | 生のバッファをstd430で配置する | `storage_rules` |
| `-bindless-space-index <set>` | バインドレスの記述子を置く集合を決める | `bindless_set` |
| `-spirv-resource-heap-stride`、`-spirv-sampler-heap-stride` | 記述子ヒープの間隔をバイト数で決める | `resource_heap_stride`、`sampler_heap_stride` |
| `-spirv-unified-descriptor-heap-stride` | 画像とバッファの記述子を、大きいほうの間隔で並べる | `has_unified_heap_stride` |
| `-no-hlsl-binding` | ソースに `register` がないパラメータには、HLSLでも書かない | `only_named_registers` |

番号をずらすオプションと `-fvk-bind-globals` は、どの出力先でも効く。
Metalでは、バッファは `-fvk-b-shift`、テクスチャは `-fvk-t-shift`、サンプラーは `-fvk-s-shift` の数だけ動く。

GLSLのソースでは、行と列の呼び方が逆になる。
Slangの行列の1行が、GLSLの行列の1列に当たるからである。
GLSLの仕様と同じ位置に行列を置くには、`-matrix-layout-row-major` を付ける。

`-preserve-params` は、DXILでは何も変えない。
DXILには、使われないパラメータを書く場所がないからである。
Metalのサブパス入力と、`__DynamicResource` も、使われなければ残らない。
どちらも、使う場所がなければコードに書けないからである。
配置とリフレクションには、このオプションがなくても使われないパラメータが残る。

### 出力の形

| オプション | 効果 | C |
|---|---|---|
| `-line-directive-mode <mode>` | `#line` の書き方を決める | `lines`、`line_files` |
| `-fvk-invert-y` | SPIR-VとGLSLで、位置の `y` の符号を反転する | `turns_y` |
| `-fvk-use-dx-position-w` | SPIR-VとGLSLのフラグメントシェーダーで、位置の `w` をDirect3Dと同じ値にする | `inverts_w` |
| `-fvk-use-entrypoint-name` | SPIR-Vのエントリポイントを `main` に変えず、ソースの名前にする | `entry_name` |
| `-fspv-reflect` | SPIR-Vに、パラメータの元の型とセマンティクスを書く | `tells_types` |
| `-default-image-format-unknown` | ソースに形式のない画像の形式を、テクセルの型から決めない | `leaves_formats_open` |
| `-fp-mode`、`-floating-point-mode` | `precise` は、次のコンパイラに計算の書き換えを禁じる | `exact_arithmetic` |
| `-denorm-mode-fp16`、`-denorm-mode-fp32`、`-denorm-mode-fp64` | 非正規化数の扱いを決める | `denormals_16`、`denormals_32`、`denormals_64` |
| `-no-mangle` | パラメータと定数バッファのメンバーを、言語が許す限りソースの名前で出力する | `keeps_names`、`has_named_blocks` |
| `-no-hlsl-pack-constant-buffer-elements` | HLSLの定数バッファのメンバーを、構造体に包まずに書く | `spreads_buffers` |

`#line` があるのは、HLSL、GLSL、MSLである。
WGSLにはこの命令がないので、`-line-directive-mode` は何も変えない。
`source-map` を指定すると `#line` を書かない。
slagはソースマップを書かない。

`-no-mangle` を付けると、変数名のない `cbuffer X { … }` を `X` という名前の変数としても使える。
メンバーは、`X` を付けても付けなくても使える。
`-Gec` も付けたHLSLでは、`X` はバッファの中身の写しになり、まとめて代入できる。
これは上流と同じである。
C言語のインターフェースでは、`keeps_names` が出力の名前だけを決め、`has_named_blocks` がこの書き方を許す。

`-fvk-invert-y` は、フラグメントシェーダーより前のすべてのステージで符号を反転する。
複数のステージをつなぐときは、最後のステージだけに指定する。
これは上流と同じである。

非正規化数の扱いを書く場所があるのは、SPIR-Vと、DXILの32ビットの値だけである。
テキストの出力先には書く場所がないので、次のコンパイラに指定する必要がある。
インタプリタは指定に従う。

### デバッグ情報と名前

| オプション | 効果 | C |
|---|---|---|
| `-g<level>` | ソースについて出力に書く量を決める | `lines` |
| `-debug-info-include-source` | `-g1` のSPIR-Vにも、ソースの本文を入れる | `has_sources` |
| `-separate-debug-info` | SPIR-Vのデバッグ情報を別のファイルに書く | `separates_debug`、`slag_result_description` |
| `-separate-debug-info-output <path>` | そのファイルの名前を決める | なし |
| `-obfuscate` | ソースの名前とデバッグ情報を出力に残さない | `hides_names` |

`-gdwarf` や `-gpdb` などの形式の指定は、何も変えない。
SPIR-VとDXILのデバッグ情報には、それぞれ決まった形式がある。

`-obfuscate` の出力には、`-g` を付けてもデバッグ情報が入らない。
上流は元の名前との対応を別のファイルに書くが、slagは書かない。
元の名前は、リフレクションから分かる。
診断には、`-obfuscate` やエントリポイントの改名で付け替えた名前ではなく、ソースの名前が出る。

### 診断と報告

| オプション | 効果 | C |
|---|---|---|
| `-warnings-as-errors <id>` | 警告を誤りとして扱う。`all` はすべての警告を表す | `all_warnings_are_errors`、`errors` |
| `-warnings-disable <id>`、`-Wno-<id>` | 警告を表示しない | `hidden` |
| `-notes-disable <id>` | 補足を表示しない | `hidden` |
| `-W<id>` | 既定では表示しない警告を表示する | `shown` |
| `-Wall`、`-Wextra` | 何も変えない。この2つの組の警告は、いつも表示する | なし |
| `-Wpedantic` | 正しいことも多い書き方についての警告を表示する | `shows_pedantic_warnings` |
| `-disable-non-essential-validations` | 値のない変数、値を返さずに終わる関数、大きすぎるシフトの警告を出さない | `only_essential_checks` |
| `-validate-uniformity` | すべてのスレッドで同じであるべき値が、違いうるところを警告する | `checks_uniformity` |
| `-report-checkpoint-intermediates` | 逆方向の微分が、行きから帰りまで残しておく値を報告する | `reports_kept_values` |
| `-report-dynamic-dispatch-sites` | 実行時に型を選ぶ呼び出しを報告する | `reports_choices` |
| `-diagnostic-format <format>` | 診断を、既定の形か、Visual Studioが読める形で書く | `slag_message` |
| `-diagnostic-color <when>` | 診断に色を付けるかどうかを決める | なし |
| `-enable-machine-readable-diagnostics` | 診断を、タブで区切った行で書く | `slag_message.rows` |
| `-dump-warning-diagnostics` | すべての警告の番号と名前を表示する | なし |

`-disable-non-essential-validations` で消えるのは警告だけである。
出力が正しくならない誤りは、このオプションがあっても報告する。

### ファイルと問い合わせ

| オプション | 効果 | C |
|---|---|---|
| `-reflection-json <path>` | リフレクションを上流と同じ形のJSONで書く | `slag_result_json` |
| `-depfile <path>` | 読んだファイルを `make` の規則で書く | `slag_result_source` |
| `-output-includes` | 読んだファイルを、読んだ順に字下げして表示する | `slag_result_source` |
| `-source-embed-style <style>` | 出力をC言語の配列として書く | なし |
| `-source-embed-name <name>` | その配列の名前を決める | なし |
| `-source-embed-language <language>` | その配列の言語を決める | なし |
| `-validate-with-downstream-compiler` | 出力を、次に読むコンパイラに確かめさせる | なし |
| `-<compiler>-path <path>` | そのコンパイラの場所を決める | なし |
| `-get-<compiler>-path` | そのコンパイラが見つかった場所を表示する | なし |
| `-v`、`-version` | slagの版を表示する | `slag_version` |
| `-h`、`-help`、`--help` | オプションの一覧を表示する | なし |

`-validate-with-downstream-compiler` は、`spirv-val`、`glslang`、`dxc`、`fxc`、`dxv`、`metal`、`tint` のうち、出力先に合うものを呼び出す。
見つからないときは診断を出し、出力が正しいとは言わない。

### slagcだけにあるもの

| オプション | 効果 | C |
|---|---|---|
| `-run-main` | エントリポイントをインタプリタで1回実行する | `slag_run` |
| `-run <path>` | ファイルに書いた仕事をインタプリタで実行する | `slag_run` |
| `-mono-ir <path>` | 1つだけ指定した出力先のために展開したプログラムを、[単相IRのテキスト](architecture.md#単相irのテキスト)でファイルに書く。`-` は標準出力を表す | なし |

`-run` で実行する関数は、仕事の `entry` の行に書く。
`-entry` は要らない。
ただし、ファイルが2つ以上のモジュールに分かれるときは、関数があるファイルの後ろに、`-entry` で同じ関数を書く。

`-target` を一緒に指定すると、インタプリタはその出力先の[代わりに実行する](architecture.md#インタプリタ)。
まずその出力先のコードを作り、断られたら、同じ診断を出して実行しない。
受け取られたら、利用者の `__target_switch` はその出力先の場合を選び、バッファのバイトは、その出力先のコードが読む場所に並び、スレッドの組は、その出力先のコードが決めた分け方で分ける。
ウェーブの中の番号(`WaveGetLaneIndex()`)は、[2×2の組](architecture.md#計算シェーダーの4つずつの組)に分けるグループでは組の順に、ほかではグループの中の番号の順に付く。
ライブラリの関数はインタプリタの書き方で計算するので、値がその出力先のコードと同じになることは約束しない。
受け取られたプログラムがそれでも止まるのは、インタプリタ自身が実行できないときだけである。
ホストは、その出力先のコードに渡すのと同じバイト列を渡す。
資源は名前で渡す。
MetalとSPIR-Vの [`DescriptorHandle`](architecture.md#インタプリタ)の後ろだけは、場所がコードと違うことがある。
HLSLのコードはシェーダーモデルを名乗らず、Direct3Dの組の分け方は6.6から変わるので、`-target hlsl` では `-profile` も指定する。
指定しなければ、6.6より前とみなして組を分ける。
複数のエントリポイントを1つのDXILに入れると、シェーダーモデルはその全体で決まるので、その代わりに実行するときは `-whole-program` も指定する。
指定しなければ、エントリポイントごとに決まるシェーダーモデルで組を分ける。
DXILとWGSLには `printf` がないので、`-target dxil` と `-target wgsl` では、`printf` を呼ぶプログラムは断られる。
見たい値はバッファに書くか、`-target` を付けずに実行する。
Cでは、`stands_for` に出力先を入れる。

`-mono-ir` が書いたファイルを `.mono-ir` で終わる名前にして入力にすると、`slagc` はそこから続きのコンパイルをする。
出力先、プロファイル、機能、配置の規則は、書いたときと同じものを指定する。
`-entry` と `-stage` は、書かないか、書いたときと同じものを指定する。
ソースの読み方を変えるオプションと、インタプリタのオプションは、一緒に使うと断る。
テキストにはソースの位置がないので、`-g` を付けても行の情報は出ない。

### コマンドラインにだけあるもの

次のことは、ライブラリの設定にしない。

- ファイルの読み書き。ライブラリはファイルを開かず、ホストが内容を渡して結果を受け取る。
- 外部のコンパイラの呼び出し。ライブラリは子プロセスを作らない。
- 診断の見た目。ライブラリは診断を文字列ではなくデータとして返す。
- C言語の配列としての出力。ホストはバイト列をそのまま受け取る。

## 効果のないオプション

次のオプションは、受け取るが何も変えない。

| オプション | 理由 |
|---|---|
| `-O<level>` | 出力を小さく速くするのは、次に読むコンパイラとドライバーの仕事である。slagは、いつも同じ出力を作る |
| `-minimum-slang-optimization` | コードの作り方が1つしかない |
| `-loop-inversion` | ループの形は、次のコンパイラが決める |
| `-emit-spirv-directly`、`-emit-spirv-via-glsl` | SPIR-Vは、いつも直接書く |
| `-disable-dynamic-dispatch`、`-disable-specialization` | 実行時に型を選ぶ必要があるところだけで選ぶ |
| `-spirv-core-grammar <path>` | 命令の表を自分で持っていて、知らない命令は診断にする |
| `-incomplete-library` | 完全なプログラムだけを出力する。本体のない関数を呼ぶと、このオプションがあってもE45001を報告する |
| `-X<compiler> <option>` | ほかのコンパイラを使わずに出力を作る |
| `-default-downstream-compiler <language> <compiler>` | ほかのコンパイラを使わずに出力を作る。言語とコンパイラの名前は確かめる |
| `-report-downstream-time` | ほかのコンパイラを使わない |
| `-report-perf-benchmark`、`-report-detailed-perf-benchmark` | 上流の工程ごとの時間を表示するものである |
| `-skip-spirv-validation` | `-validate-with-downstream-compiler` がなければ、出力を外部のツールで確かめない |
| `-disable-source-map` | ソースマップを書かない |
| `-validate-ir`、`-validate-ir-detailed`、`-verify-debug-serial-ir` | 上流の内部表現の検査である。slagは、コードを書く直前の中間表現をいつも検査する |
| `-verbose-paths` | 診断は、上流と同じように、見つけたときの経路でファイルを示す |
| `-enable-experimental-rich-diagnostics` | 診断には、いつもソースの行を付ける |
| `-help-style <style>` | ヘルプの形は1つである |
| `-file-system <type>` | ファイルを読む方法が違っても、同じファイルが見つかる |
| `-enable-experimental-passes` | 実験中の工程はない |
| `-emit-ir`、`-embed-downstream-ir`、`-ir-compression <type>`、`-archive-type <type>` | slagが書かない `.slang-module` の中身を決めるものである |
| `-emit-cpu-via-cpp`、`-emit-cpu-via-llvm` | CPU向けのコードを書かない |
| `-llvm-target-triple <triple>`、`-llvm-cpu <name>`、`-llvm-features <list>` | CPU向けのコードを書かない |
| `-parameter-blocks-use-register-spaces` | 出力先にレジスタ空間があれば、パラメータブロックはいつも自分の空間を持つ |

`-Xdxc` と `-Xspirv-opt` は、上流ではそれぞれDXILとSPIR-Vの出力を変える。
この組み合わせのときだけ、オプションが届かないことを警告S0902で知らせる。

## 断るオプション

次のオプションがあると、`slagc` はS0001を報告して止まる。

| オプション | 理由 |
|---|---|
| `-r <path>`、`-get-module-info <path>`、`-get-supported-module-versions` | `.slang-module` を読み書きしない。代わりにソースのファイルを並べる |
| `-load-core-module <path>`、`-save-core-module <path>`、`-save-core-module-bin-source <path>`、`-save-glsl-module-bin-source <path>`、`-compile-core-module`、`-doc` | コアライブラリは処理系に付属していて、取り替えられない |
| `-pass-through <compiler>` | 入力をそのまま別のコンパイラに渡すものである。そのコンパイラを直接呼び出す |
| `-dump-ast`、`-dump-ir`、`-dump-ir-ids`、`-dump-ir-before <passes>`、`-dump-ir-after <passes>`、`-dump-intermediates`、`-dump-intermediate-prefix <prefix>`、`-dump-module <path>` | 上流の内部の形を表示するもので、slagには同じ形がない。slagの形は `-mono-ir` で書ける |
| `-trace-coverage`、`-trace-function-coverage`、`-trace-branch-coverage`、`-trace-coverage-boolean`、`-trace-coverage-binding <index> <space>`、`-trace-coverage-bindless-index <index>`、`-trace-coverage-reserved-space <space>`、`-trace-coverage-counter-width <bits>`、`-coverage-manifest-output <path>` | カバレッジを計測しない |
| `-heterogeneous` | CPUとGPUにまたがるプログラムを書かない。上流でもヘルプにあるだけで、使うとE00017になる |
| `-track-liveness` | 変数が使われる範囲を、出力に書かない |
| `-dump-repro <path>`、`-dump-repro-on-error`、`-extract-repro <path>`、`-load-repro <path>`、`-load-repro-directory <path>`、`-repro-file-system <path>`、`-repro-fallback-directory <path>` | コンパイルを記録しない。コマンドラインとソースを残せば、同じ出力が得られる |

入力のファイルや `-o` に `.slang-module` か `.slang-lib` を書いたときも、同じように止まる。
上流がモジュールをまとめて書く `.zip` と `.dir` も、`-o` に書けない。
`-target` に、[対象にしない出力先](scope.md#対象にしないもの)を書いたときも同じである。
`wgsl-spirv` と `wgsl-spirv-asm` は、WGSLをTintがSPIR-Vに変えたものなので、これも断る。
SPIR-Vが要るときは、直接書く `spirv` を使う。
