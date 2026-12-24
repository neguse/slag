# 台帳の理由

台帳の状態の後ろにある括弧の中は、この表の番号である。
既知の差、対象外、未判定の行には、必ず理由を付ける。
不合格と判定元の故障の行には、原因が分かっているときだけ付ける。

## 既知の差

上流の出力の文字列か診断を調べるテストで、slagの答えが上流と違うことを受け入れたものである。

| 番号 | 理由 |
|---|---|
| order | 宣言、修飾、命令、ブロックの順だけが違う。中身は同じである。 |
| folded | 上流が式のまま出す計算を、slagはコンパイルするときに済ませるか、同じ値の別の式にまとめる。 |
| temporaries | 途中の値を入れる変数の数と置き場所が違う。slagは1度しか使わない値を式の中に書き、読み書きの順が変わる値だけを変数に入れる。 |
| matrix-storage | slagはメモリの中の行列を、ベクトルの配列として宣言する。行列の並びの指定は、この配列の形で表す。 |
| resource-selection | どのリソースを使うかを実行時に選ぶコードの組み立て方が違う。slagは番号を先に決めてから1度だけアクセスするか、リソースごとに分岐する。 |
| static-resources | slagは、静的な変数に入れたリソースや値を関数の引数として渡さず、使う場所で元のリソースを直接使う。 |
| resource-parameters | slagは、リソースを受け取る関数をリソースごとに作り分けるか展開する。リソースの配列の配列は1つの配列にまとめる。 |
| version-limit | slagは、指定されたバージョン、プロファイル、ケイパビリティを上限として扱い、足りなければ止まる。上流は警告を出して引き上げる。出力に書くバージョンと拡張も、使う機能に足りるものだけにする。 |
| byte-buffers | バイトアドレスバッファーの読み書きの書き方が違う。slagは、Metalではバイト単位の位置から型のあるポインターを作り、SPIR-Vでは32ビットの語の配列として読み書きする。 |
| pointer-fields | Metalのポインターのメンバーを、slagはポインターの型で宣言する。上流は整数で宣言して、使うたびに変換する。 |
| pointer-steps | ポインターと整数の間の変換を、slagは必要な場所でだけ書く。 |
| pointer-conversions | slagは、同じ型のポインターへの変換を書かず、整数を通さずにポインターの型だけを変える。 |
| handle-comparison | リソースのハンドルの大小を、slagは64ビットの整数として比べる。 |
| conditions | slagは、分岐のない式で書ける条件を分岐にしない。分岐の数と入れ子が違う。 |
| fall-through | 次の `case` へ続く `switch` を、slagは続く先のコードを写すか、1つの式にまとめて表す。 |
| jump-threading | 定数で飛び先が決まる `switch` を、slagは残すことがある。結果は同じである。 |
| initializer-functions | slagは、初期値を計算する関数を作らず、初期化する場所に計算を書く。 |
| initial-values | slagは、グローバル変数の宣言に初期値を書く。上流は入口の先頭で代入する。 |
| aggregate-initializers | slagは、構造体や配列の全体を1つの式で作る。上流は要素を1つずつ代入する。 |
| array-copies | slagは、配列をコピーしないで元の場所を直接読むか、全体を1度にコピーする。WGSLで配列を包む構造体も作らない。 |
| loads | メモリを読み書きする細かさが違う。slagは使う部分だけを読むか、まとめて読み、アドレスの計算を1つの命令にまとめる。 |
| shared-arguments | `groupshared` の変数やバッファーの要素を `inout` や `out` の引数に渡すと、slagは関数を呼び出しの場所に展開して、渡されたものを直接読み書きする。上流は、置き場所ごとに別の関数を作る。 |
| parameters-by-value | Metalの関数の構造体の引数を、slagは値で渡す。上流は読み取り専用の参照で渡す。 |
| array-results | HLSLで配列を返す関数を、slagは配列を返すまま書く。上流は `out` の引数に変える。 |
| called-functions | 関数を展開するかどうかの判断が違う。片方では、呼び出しがなくなっている。 |
| called-entry-points | ほかの関数から呼ばれる入口を、slagは1つの関数のまま出す。上流は、入口用と呼び出し用の2つに分ける。 |
| entry-results | slagは、入口の結果が1つの値だけなら、結果の構造体を作らない。 |
| entry-parameters | 入口の `uniform` のパラメーターの渡し方が違う。上流の出力は、対象の言語では正しくないか、値を渡す場所が決まらない。 |
| unused-parameter | slagは、使われない引数を関数から取り除く。 |
| empty-return | slagは、値を返さない関数の最後に `return` を書かない。 |
| payload-structures | レイのペイロードや交点の属性を包む構造体の作り方と、足りないメンバーの補い方が違う。 |
| interface-values | インターフェース型の値の詰め方と、取り出す関数の名前が違う。 |
| interface-names | 入出力のブロックを分けた変数の名前が違う。 |
| no-mangle | slagは `-no-mangle` を無視し、いつも名前に番号を付ける。上流でも、番号を外した名前が予約語や別の宣言とぶつかることがある。 |
| autodiff-names | 自動微分が作る関数と構造体の名前が違う。 |
| derivative-structure | 自動微分が作る関数の分け方が違う。導関数の値は、計算の結果を比べるテストで確かめる。 |
| float-fold | 浮動小数点数の `x - x` と `x / x` を、slagは0や1にまとめない。無限大、非数、0では、その値にならないからである。 |
| hidden-functions | テストが、上流の標準モジュールの中だけで使う関数を呼ぶか、そうした関数の名前が出力にあることを確かめている。 |
| missing-types | 出力先の言語に、その型がない。上流は、その言語のコンパイラが受け付けない型を書く。 |
| no-half | 指定されたシェーダーモデルに16ビットの浮動小数点数がないので、slagは止まる。 |
| infinite-numbers | 無限大と非数の作り方が違う。上流のMetalの出力は0での割り算を定数で書き、最適化で値が変わることがある。 |
| remainders | 浮動小数点数の剰余の式が違う。値は同じである。 |
| comparisons | 非数を含む比較で、slagは順序のある比較と順序のない比較を、式の意味に合わせて選ぶ。 |
| bools | 真偽値のベクトルと行列の演算で、slagは対象の言語にある演算子や関数を直接使う。 |
| matrix-helpers | 行列の演算と変形を、slagは小さな関数か、対象の言語にある関数で書く。上流は行ごとの式を書き並べる。 |
| matrix-spellings | 行列の並びを明示した型と、同じ並びになる既定の型から、slagは同じ構造体を2つ作ることがある。 |
| bit-fields | slagは、ビットフィールドの読み書きを使う場所に展開し、残らない入れ物の宣言を出さない。 |
| narrow-numbers | 幅の狭い整数の計算と添字を、slagは元の幅のまま使う。上流は32ビットに広げてから使う。 |
| kept-values | 逆向きの微分のために残しておく値の選び方が違う。slagは、計算し直せる値も残すことがある。 |
| spec-constant-op | 特殊化定数の計算を、slagは普通の命令で書く。値はドライバーがパイプラインを作るときに決まる。 |
| vector-times-scalar | slagは、ベクトルとスカラーの積を、同じ数を並べたベクトルとの `OpFMul` で書き、`OpVectorTimesScalar` を使わない。値は同じになる。 |
| integer-dot | 整数の内積を、slagは積と和で書く。内積の命令は、対象のバージョンにあるとは限らない。 |
| glsl-functions | GLSLの関数の一部を、slagは同じ値になる別の命令で書く。 |
| projected-sampling | 射影するサンプリングと一部の問い合わせの関数が、slagでは同じ値になる別の書き方になる。 |
| texel-offsets | WGSLで、ずらした位置のテクセルを読むときの、座標の変数の分け方が違う。 |
| texel-writes | 画素の一部の成分だけを書くとき、slagは成分ごとの選択ではなく、値の全体を作って書く。 |
| image-format | SPIR-Vで、サンプラーで読む画像の形式を、slagは `Unknown` にする。上流はテクセルの型から推測し、実際の形式と違うことがある。 |
| counter-blocks | GLSLのアトミックカウンターのブロックの、メンバーの名前と添字の書き方が違う。 |
| atomic-steps | 1を足すアトミック操作を、slagは `OpAtomicIAdd` で書く。 |
| compare-exchange | WGSLの比較と交換で、slagは結果の構造体を直接使う。 |
| packed-vectors | Metalで `packed_` の付く型を、slagは置き方のために必要なときだけ使う。 |
| packoffset | slagは、レイアウトと同じになる `packoffset` を書かない。 |
| vulkan-option | Vulkanのための束縛のオプションを、slagはHLSLの出力に使わない。 |
| tbuffer | Metalの `tbuffer` を、slagは定数のバッファーとして宣言する。上流が書く `texture_buffer` は、構造体を要素にできない。 |
| storage-class | slagは、SPIR-V 1.3以上の `StorageBuffer` を使う。上流は古い書き方の `BufferBlock` を使う。 |
| restrict | slagは、重ならないと分かっていないポインターに `Restrict` を付けない。 |
| coherent-members | slagは、`globallycoherent` をメンバーではなくバッファーの全体に付ける。 |
| push-constants | 入口のパラメーターに付けた `[vk::push_constant]` を、どちらも警告して無視する。残ったバッファーを、slagはほかの `uniform` と同じ決まりで置く。上流はプッシュ定数の決まりのまま置くので、Vulkanがユニフォームバッファーに認めない置き方になる。 |
| exports | slagは、入口からも、残る関数からも呼ばれない `export` の関数を、入口のあるシェーダーに書かない。 |
| heap-pointers | ディスクリプターヒープからリソースを取り出す命令と、型のないポインターの作り方が違う。 |
| locations | WGSLの入出力の `@location` を、slagはリフレクションと同じ順で割り当てる。 |
| nested-semantics | 入れ子の構造体に付いたセマンティクスで、slagはHLSLと同じように外側のものから順に番号を振る。 |
| built-in-types | `SV_Position` の出力は4成分でなければならない。上流は足りない成分に0を入れるので、wが0になって何も描けないか、下流のコンパイラが拒む型を書く。 |
| stage-inputs | 対象の言語にない入力か、その段階で使えないリソースや命令の使い方なので、slagは止まる。上流は、下流のコンパイラが拒む出力を書く。 |
| stage-rules | 入口に、その段階で必要な属性がないか、段階の指定が食い違うので、slagは止まる。 |
| attribute-name | `EvaluateAttributeCentroid` は、HLSLの正しい名前である。上流の `EvaluateAttributeAtCentroid` は、HLSLにない。 |
| shader-attribute | slagは、`[shader("…")]` をどのシェーダーモデルでも書く。DXCは、ライブラリでなくても受け取る。 |
| ray-names | レイトレーシングの組み込み変数で、slagは標準の拡張の名前を使う。ベンダーの古い名前や、転置した別名は使わない。 |
| group-index | Metalのグループ内の番号を、slagは組み込みの値から直接受け取る。上流は、位置から計算する。 |
| vulkan-memory | Vulkanのメモリモデルの指定が違う。上流の出力は、読むだけの操作に書く順序を付けるなど、Vulkanが禁じる組み合わせになる。 |
| fences | Metalのアトミック操作は緩い順序しか受け付けないので、slagは前後に柵を置いて順序を守る。グループの同期を頼まれていない柵では、ほかのスレッドを待たない。 |
| texture-fences | WGSLで、slagは頼まれた柵だけを書く。上流は、同期を頼まれていなくても `workgroupBarrier` を足す。 |
| discard-demote | slagは、`discard` をHLSLと同じ意味の `OpDemoteToHelperInvocation` で書く。`OpKill` は計算をその場で終えるので、周りの画素の微分が決まらなくなる。 |
| wgsl-depth | WGSLで深度の比較をするとき、slagはテクスチャの種類を使い方から決めるので、止まらない。 |
| wgsl-half-derivatives | WGSLで16ビットの値の微分を、slagは32ビットに変換して計算するので、止まらない。 |
| more-supported | 上流が対応していないと言って止まる書き方を、slagはコンパイルできる。 |
| empty-arrays | 要素のない配列への書き込みを、slagは範囲の外への書き込みとして残す。 |
| undefined-resources | 1度も代入していないリソースを使うプログラムである。どちらも警告する。slagは、ほかに候補があればそれを使い、なければ使う命令を消す。 |
| metal-handles | Metalで、バッファーの中に入れたリソースのハンドルを読む機能が、まだない。 |
| nvapi | slagは、NVAPIを使うHLSLを出さない。標準のHLSLにない機能なら止まる。 |
| own-dxil | 上流のDXILは、HLSLを通して外部のコンパイラが作る。slagは直接作るので、名前、属性、関数の分け方が違う。 |
| downstream | 外部のコンパイラの答えか、外部のコンパイラに渡すオプションを確かめている。slagは外部のコンパイラを呼ばない。 |
| pass-through | ソースを読まずに、そのまま出力するオプションを確かめている。 |
| generator | 出力に書いてある、作ったプログラムの名前が違う。 |
| library-lines | slagは、標準モジュールの中の行番号を出力に書かない。標準モジュールのソースは、利用者の手元にない。 |
| wgsl-lines | WGSLには `#line` がないので、slagは行番号を書かない。 |
| asm-names | 標準モジュールの中のSPIR-Vの命令に付けた名前を、slagは出力に残さない。 |
| debug-values | slagは、デバッグ情報で変数を、実行中に取る値の列として表す。メモリに置かないので `DebugDeclare` は出ず、定数のままの変数、使われない変数、リソースの変数は現れない。 |
| debug-inlined | slagは、展開した関数の呼び出し元を、デバッグ情報に書かない。行番号は元の関数の行を指す。 |
| debug-scopes | slagは、ブロックごとの変数の範囲を、デバッグ情報に書かない。変数の範囲は、関数の全体になる。 |
| debug-types | slagは、デバッグ情報の型をメモリの中の形で書く。ポインターは64ビットのアドレス、行列は配列になり、中身のない型は現れない。 |
| debug-files | slagは、読み込んだファイルの本文だけをデバッグ情報に入れ、`#line` が名前を挙げただけのファイルは開かない。マクロが作った名前の場所は、マクロを使った場所になる。 |
| debug-units | slagは、一緒にコンパイルするモジュールを、デバッグ情報で1つのコンパイル単位にまとめる。関数ごとのファイルは `DebugFunction` が正しく指す。 |
| debug-command-line | slagは、コマンドラインをデバッグ情報に書かない。書くと、フォルダーの名前で出力が変わる。 |
| dispatch-notes | 実行時に型を選ぶ場所の知らせが違う。slagは、その場所で選ぶ型をすべて挙げる。 |
| message-frame | slagは、診断の枠をどこでもASCIIの文字で書く。色を付けても、罫線の文字は使わない。 |
| follow-up-errors | 最初の間違いから続いて起きる間違いを、slagは重ねて知らせない。 |
| suggestions | 綴りの近い名前を勧める条件が違う。slagは、長さによらず勧める。 |
| repeated | 1つの間違いを、上流は使う場所や調べる工程ごとに重ねて知らせる。slagは1度だけ知らせる。 |
| later-checks | 間違いが残っている間に、どこまで続けて調べるかが違う。片方だけが出すエラーは、先のエラーを直すと、もう片方でも出る。 |
| better-place | 同じ番号の診断を、slagは利用者が直す場所で示す。上流は、間違いに気づいた別の場所を指す。 |
| literal-place | 文字列の値が合わないとき、slagはその文字列を示す。上流は、文字列の次の字句を指す。 |
| other-cause | 同じ書き方を、上流は別の間違いとして知らせるか、内部エラーで止まる。slagは、直すところを言う番号で知らせる。 |
| more-checks | 上流が見逃す間違いを、slagは知らせる。上流は、壊れた出力を書くか、入口から使わないものを調べない。 |
| accepts-valid | 仕様か、上流のほかの挙動が認める書き方を、上流はこの場所でだけ拒否する。slagは受理する。`docs/conformance.md` の表に、1つずつ書いてある。 |
| nested-derivative | メソッドを2回微分した関数の引数が違う。`docs/conformance.md` の表に書いてある。 |
| operator-candidates | 演算子の候補は標準モジュールの中の宣言なので、slagは数も中身も挙げず、その型で使えない理由を1文で書く。 |
| outdated-test | テストが、仕様と上流のバイナリの両方に反することを確かめている。上流も、失敗すると分かっているテストに挙げている。 |
| inner-syntax | 上流が標準モジュールを書くための構文か、上流の内部を表示するオプションを使っている。 |

## 対象外

| 番号 | 理由 |
|---|---|
| upstream-ignored | 上流が `TEST_IGNORE_FILE` か `.disabled` で止めていて、上流でも動かない。 |
| out-202c | 言語バージョン202cの機能を調べている。 |
| out-compare | GPUで描いた画像や、GPUの実行結果を別の処理系と比べている。 |
| out-coverage | カバレッジを計測するコードの挿入を調べている。 |
| out-cpp | CやC++のソース、または実行ファイルや共有ライブラリの出力を調べている。 |
| out-cuda | CUDA、PTX、PyTorchの出力を調べている。 |
| out-developer | 上流が開発用のビルドでだけモジュールに入れる、自分のテストのための関数を呼んでいる。配布されているバイナリでもコンパイルできない。 |
| out-dxbc | FXCが作るDXBCを調べている。 |
| out-host | 上流のC++のAPI、ツール、または実行ファイルを調べている。 |
| out-ir | 上流の中間表現や構文木の表示を調べている。 |
| out-llvm | LLVMの中間表現の出力を調べている。 |
| out-metallib | Appleのツールが作るMetalのバイナリを調べている。 |
| out-module | 上流の `.slang-module` や、先にコンパイルしたライブラリを読み書きする機能を調べている。 |
| out-nvapi | NVAPIを使う出力を調べている。 |
| out-pass-through | Slangとして読まずに、外部のコンパイラへそのまま渡す機能を調べている。 |
| out-performance | 実行時間を測っている。 |
| out-tint | WGSLをTintがSPIR-Vに変えたものを調べている。 |

## 未判定

| 番号 | 理由 |
|---|---|
| not-run | まだ一度も動かしていない。 |
| no-slagc | `slagc` がまだない。 |
| no-expectation | 上流のバイナリが注釈どおりの診断を出さないので、番号と位置に直した期待値を作れない。仕様の例では、上流の答えがないので期待値がない。 |
| golden-wording | 期待値が上流の文言や綴りをそのまま固定している。slagの出力に合わせた期待値がまだない。 |
| gpu-run | GPUで実行していない。`--metal-run` を付けると実行する。 |
| gpu-input | `TEST_INPUT` の値を、Metalのバッファやテクスチャとして渡せない。 |
| gpu-other-api | 上流はこの行をMetalで実行せず、Metalでの結果は期待値と違う。メモリの配置や使える機能が、期待値を作ったAPIと違う。 |
| graphics-pipeline | 描画、レイトレーシング、メッシュシェーダーのパイプラインで動かす必要があり、計算シェーダーとしては動かせない。 |
| cpu-feature | 上流のCPUデバイスにない機能を使うので、上流のハーネスもCPUでは飛ばす。CPU用のコンパイルか実行が失敗することは確かめた。 |
| cpu-input | `TEST_INPUT` の値を、上流がCPU用に作ったカーネルへ渡せない。 |
| bad-input | `TEST_INPUT` の書き方に対応していない。 |
| tool-spvdb | SPIR-Vのデバッガーが必要である。 |
| tool-dxc | DXCが必要である。 |
| tool-fxc | FXCが必要である。 |
| tool-glslang | `glslang` コマンドが必要である。 |
| tool-metal | Appleの `metal` コマンドが必要である。 |
| tool-nvrtc | NVRTCが必要である。 |
| tool-spirv-dis | `spirv-dis` が必要である。 |
| tool-spirv-opt | `spirv-opt` を組み込んだ `slang-glslang` が必要である。 |
| tool-tint | Tintが必要である。 |

## 不合格と判定元の故障

| 番号 | 理由 |
|---|---|
| upstream-listed | 上流が自分の一覧で、失敗すると分かっているテストに挙げている。 |
| newer-than-binary | 上流のバイナリより後のコミットが、このテストか、テストが調べる機能を足している。 |
| native-prelude | 上流がC++のコンパイラ向けに用意した関数が、64ビットの値を32ビットとして数える。LLVMを使う経路では別の実装が選ばれるので、この誤りは出ない。 |
| native-compiler | テストに使うC++のコンパイラが、上流の期待値にない警告を出す。 |
| broken-test | テストのソースに誤りがあり、上流でもコンパイルできない。 |
| module-not-shipped | 上流が配布物に入れていないモジュールを `import` する。 |
