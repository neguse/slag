# 台帳の理由

台帳の状態の後ろにある括弧の中は、この表の番号である。
既知の差、対象外、未判定の行には、必ず理由を付ける。
不合格と判定元の故障の行には、原因が分かっているときだけ付ける。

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

## 未判定

| 番号 | 理由 |
|---|---|
| not-run | まだ一度も動かしていない。 |
| no-slagc | `slagc` がまだない。 |
| no-expectation | 上流のバイナリが注釈どおりの診断を出さないので、番号と位置に直した期待値を作れない。仕様の例では、上流の答えがないので期待値がない。 |
| golden-wording | 期待値が上流の文言や綴りをそのまま固定している。slagの出力に合わせた期待値がまだない。 |
| gpu-run | GPUで実行する仕組みがまだない。 |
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
