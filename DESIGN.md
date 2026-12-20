# NES エミュレーター初版設計案

## 1. 目標と範囲

Android・iOS・Web の全環境で、同じ ROM とフレーム単位の操作列から同じ映像と音声を生成する。Rust なら機器の状態を一つの所有者に集約でき、ネイティブと Wasm で同じ整数演算とテストを使える。画面、音声デバイス、ファイル権限は各 OS とブラウザの API に任せる。

NTSC の家庭用 NES、iNES 1.0 の Mapper 0（NROM）、標準パッド 2 台を対象とする。固定バンクで CPU と PPU の配線を検証でき、地域別のクロック差を切り離せる。画面上の操作は 1P 用とする。PAL、追加マッパー、非公式命令、DMC、電池保存、永続セーブステート、周辺機器は対象外。DMC 使用作品では音声、IRQ、DMA によるタイミングが異なる。電源投入時の乱数、バスの残留電荷、PPU の競合やスプライト過剰検出の実機バグは再現を保証しない。

## 2. 境界と状態所有

~~~text
Android Kotlin ─ JNI ─────────┐
iOS Swift ─ C ABI (XCFramework)├─ Rust 公開 API ─ Machine
Web TypeScript ─ Worker/Wasm ─┘                  ├ CPU ─ Bus ─ RAM / Pads
      ROM・入力 →         ← RGBA・PCM             │         ├ PPU ─┐
                                                │         └ APU  │
                                                └ Clock / DMA / Cartridge
~~~

CPU バスと PPU は同じ Cartridge を参照する。Machine が全機器、クロック位相、割込線、入出力バッファを所有する。CPU の各サイクルで残りのフィールドを一時借用して Bus を組み立てる。循環参照やグローバルな可変状態を避ける。

| Rust 契約案 | 動作 |
|---|---|
| Machine::load(bytes: &[u8]) → Result<Machine, LoadError> | 検証後に ROM をコピーし、RAM をゼロ初期化してリセットする。失敗時は既存機を保持する |
| reset(&mut self) | RAM とカートリッジを保持し、CPU のリセット系列を開始。DMA、未処理出力、割込要求を消去する |
| set_pad(&mut self, port: u8, mask: u8) | 0、1 の各ポートの最新値を更新。範囲外はエラー |
| run_frame(&mut self) → Result<u64, Fault> | 次の垂直帰線開始まで進め、通算フレーム番号を返す。非対応命令では PC と命令値を返して停止 |
| rgba(&self) → &[u8] / pcm(&self) → &[i16] | 左上から行優先の 256×240 RGBA8、α=255。直前の実行区間の 48 kHz モノラル符号付き PCM |

エミュレーション用の単一スレッドがインスタンスを生成・操作・破棄する。ネイティブ境界では不透明ハンドル、固定幅整数、ポインタと長さ、数値エラーを使う。生成、各操作、出力コピー、破棄を公開し、NULL、容量、ポートを検査する。容量不足時は必要量を返し部分コピーしない。panic を境界外へ伝播させない。終了時は処理を止めて一度だけ破棄する。Wasm のビューも次の変更やメモリ拡張の前にコピーする。描画側は最新の完成画像だけを取得し、音声側はキューだけを読む。

## 3. ROM とバス

[NESdev の iNES](https://www.nesdev.org/wiki/INES) と [NROM](https://www.nesdev.org/wiki/NROM) に基づく限定プロファイルを採用する。

1. 読み込み上限を 40,976 バイトとし、超過を検出したら中止する。16 バイトのヘッダーと先頭 4 バイト 4E 45 53 1A を確認する。
2. バイト 6、7 を f6、f7 とする。(f7 & 0x0C) == 8 は NES 2.0 として拒否する。その他の形式識別ビット、特殊機種、trainer、battery、4 画面、PAL 指定、非ゼロの予約領域も拒否する。地域情報がない場合は NTSC と仮定する。
3. (f6 >> 4) | (f7 & 0xF0) が 0、バイト 4 が 1 または 2、バイト 5 が 1 の場合だけ許可する。CHR-RAM と追加 PRG-RAM は扱わず、バイト 8 は 0 に限定する。
4. 検査付き演算で 16 + PRG 枚数 × 16,384 + 8,192 と実長の一致を確認後、PRG、CHR 順に切り出す。ヘッダー破損、非対応形式、長さ不一致を区別して UI に返す。

### CPU アドレス空間

[CPU メモリマップ](https://www.nesdev.org/wiki/CPU_memory_map) に従い、読み書きで異なる機能を振り分ける。

| 16進アドレス | 接続先 |
|---|---|
| 0000–1FFF | 2 KiB RAM、下位 11 ビットで反復 |
| 2000–3FFF | PPU レジスタ 2000–2007 を 8 バイトごとに反復 |
| 4000–4013、4015 | APU。4010–4013 と 4015 の DMC 有効ビットは無視 |
| 4014 書込 | OAM DMA の転送元ページ |
| 4016 | 書込で両パッドのストローブ、読出で 1P |
| 4017 | 書込で APU フレームカウンタ、読出で 2P |
| 4018–7FFF | 未接続。未定義読出は直前の CPU データバス値で近似 |
| 8000–FFFF | PRG-ROM。16 KiB は上下に反復、32 KiB は連続。書込無視 |

[標準パッド](https://www.nesdev.org/wiki/Standard_controller) はビット 0 から A、B、Select、Start、上、下、左、右。ストローブが 1 の間は現在の A を返し、下降時に両ポートをラッチする。各ポートの読出ごとに D0 へ順に出し、9 回目以降は 1 を返す。

## 4. 時間と割込

- NTSC の CPU 約 1.789773 MHz を基準に、公式命令をバスアクセス単位で進める。十進補正は無効。ページ跨ぎ、分岐、ダミーアクセスを含める。リセットは FFFC、NMI は FFFA、IRQ/BRK は FFFE からリトルエンディアンでベクタを読む。
- CPU 1 周期につきバス操作、APU 1 周期、PPU 3 ドットの順で進める。フレーム境界で残ったドットと命令途中の状態を次回に持ち越す。PPU の VBlank と NMI 許可の論理積の立ち上がりを保持する。命令の割込判定時に NMI を優先し、IRQ はレベルが有効で I=0 のとき受理する。
- [OAM DMA](https://www.nesdev.org/wiki/DMA) は 4014 書込後の次の読出で CPU を止める。停止 1 周期と位相調整 0〜1 周期の後、指定ページの 256 バイトを CPU バス読出と 2004 書込の交互動作で転送する。計 513 または 514 周期。PPU、APU、割込検出は継続する。
- [PPU タイミング](https://www.nesdev.org/wiki/PPU_frame_timing) と [レジスタ](https://www.nesdev.org/wiki/PPU_registers) に従い、341 ドット×262 走査線、描画有効の奇数フレームは 1 ドット短縮する。0〜239 行を描画し、241 行目ドット 1 で VBlank 設定と画像確定、261 行目ドット 1 で解除する。2002 読出でも解除し書込ラッチを戻す。
- PPU の 0000–1FFF は CHR-ROM、2000–2FFF は 2 KiB のネームテーブル RAM。f6 の bit 0 が 0 なら AABB、1 なら ABAB。3000–3EFF は 1000 下を参照し、3F00–3FFF は 32 バイトのパレットを反復する。3F10/14/18/1C は 3F00/04/08/0C と共有する。スクロール、背景、各行先頭 8 スプライトの優先順位、スプライト 0 ヒットをドット単位で処理する。
- [APU](https://www.nesdev.org/wiki/NES_APU) は矩形波 2、三角波、ノイズを各分周比で進める。映像と独立した 4/5 ステップ系列で包絡、長さ、スイープ、線形カウンタを更新する。4 ステップのフレーム IRQ は 4015 読出または 4017 の禁止指定で解除する。固定小数点で混合し、毎 CPU 周期に位相へ 48,000 を加算、1,789,773 以上で同値を引き 1 標本を出す。

## 5. 環境ごとの実装と配布

音声キューの目標を 40 ms、上限を 80 ms とし、消費に応じて実行する。欠落時は無音を補い回数を記録する。デバイスの周波数が異なる場合はホストで変換する。無音モードは単調時計で駆動する。表示更新が遅れた場合もコアの処理は飛ばさない。

| 環境と選定理由 | ビルド・配布 | 表示・音声・ROM 選択 |
|---|---|---|
| Android。Kotlin から OS のライフサイクルとファイル選択を扱い JNI 呼出をフレーム単位に集約 | NDK と cargo-ndk で arm64-v8a 実機、x86_64 エミュレーター向け .so を生成し [jniLibs](https://developer.android.com/ndk/guides/middleware-vendors) に配置。Gradle で検証用 APK、配布用署名 AAB | SurfaceView と OpenGL ES テクスチャ、AudioTrack、ACTION_OPEN_DOCUMENT と ContentResolver |
| iOS。Swift で画面と音声セッションを管理し C ABI で Rust の型を隠す | Cargo で端末 arm64 と Simulator 用 staticlib を別々に生成し、C ヘッダーと module map を添えて [xcodebuild -create-xcframework](https://developer.apple.com/documentation/xcode/creating-a-multiplatform-binary-framework-bundle) で統合。Xcode Archive から署名済み IPA または TestFlight | MetalKit、AVAudioEngine、UIDocumentPicker で選択しアクセス権の有効期間内にコピー |
| Web。Wasm を Worker 内で実行し UI イベントを妨げない | wasm32-unknown-unknown と wasm-bindgen で .wasm と JS を生成。TypeScript、HTML、Worklet と静的配信。HTTPS と application/wasm を設定 | Canvas 2D、ユーザー操作で AudioContext を開始し [AudioWorklet](https://developer.mozilla.org/en-US/docs/Web/API/AudioWorklet) に PCM を転送。file 入力で選んだ File をローカルで読む |

映像は縦横比 256:240 を保ち最近傍で拡大する。方向キーと A/B、Start、Select を安全領域内に配置する。Android の MotionEvent、iOS の複数 UITouch、Web の Pointer Events で接点 ID ごとに押下を管理し、移動、離指、キャンセル時に全接点の論理和を再計算する。

Android の onPause、iOS の非アクティブ化、Web の visibilitychange でフレーム境界に停止し、入力と音声キューを消去する。音声割込も同様に扱う。復帰時はデバイスと時計基準を再設定し、再開操作で保持中の Machine を続行する。中断中の時間は追走しない。プロセス終了やページ再読込後は再選択から始める。ROM は同梱・送信しない。

## 6. Orca 構成案と統合順

親 1 名が契約と統合を管理し、同時稼働は最大 4 ワーカーとする。次表のパスは将来の実装用である。

| 段階 | 担当と専有パス | 依存と完了条件 |
|---|---|---|
| 準備 | 親。ルート Cargo.toml、Cargo.lock、core/src/lib.rs、core/src/machine.rs、contracts/、ci/ | API、バス信号、位相、エラー番号、C ヘッダー、試験 ROM と期待値の形式を確定し、固定画像・音・入力反映を返すスタブを配る |
| 第1波 1 | CPU・バス・DMA、core/src/cpu/、core/src/bus/ | 模擬機器で T2、T3 |
| 第1波 2 | PPU、core/src/ppu/ | 模擬 CHR と割込線で T4 |
| 第1波 3 | APU、core/src/apu/ | 模擬クロックで T5 |
| 第1波 4 | ROM・入力、core/src/cart/、core/src/pads/ | バイト列と操作列で T1、T6 |
| 第2波 1 | Android と JNI、apps/android/ | 共通 API と NDK に依存。T7、T8 |
| 第2波 2 | iOS と C ABI、apps/ios/ | 共通 API と C ヘッダーに依存。T7、T9 |
| 第2波 3 | Web と Wasm、apps/web/ | 共通 API と出力形式に依存。T7、T10 |
| 第2波 4 | 共通 QA、tests/、fixtures/ | 契約に沿う自作 ROM、操作列、比較器を用意し T1〜T7 を再現 |

各担当は別 worktree で作業し、共有ファイル変更は親に依頼する。親が ROM・入力、PPU、APU、CPU・バスの順で取り込み、実機器を Machine に接続する。第1波の完了条件は統合コアで T1〜T6 が通ること。契約版が固定されスタブの出力サイズと寿命が検証済みなら、空き枠で第2波の UI と比較器を先行できる。第2波の完了にはスタブを外し、同じコア版で全試験と配布ビルドを通す。

失敗時は親が ROM 識別値、操作列、初回不一致フレーム、実測と期待値、環境を添えて担当へ差し戻す。共通トレースも異なれば第1波、ホストだけなら第2波、契約不整合なら親が修正する。該当試験と依存先の回帰試験を再実行し、未実施項目は保留にする。

## 7. 受入試験計画

以下は実装後の合格条件であり、実測結果は含まない。

| ID | 操作と期待結果 |
|---|---|
| T1 | PRG 1/2 枚と CHR 1 枚の正常系を読む。16 KiB では 8000 と C000 が同値、32 KiB では別の既知値。15 バイトのヘッダー、誤署名、末尾 1 バイト不足・余剰、Mapper 1、trainer、NES 2.0、PAL を個別に拒否し既存機を維持 |
| T2 | リセットベクタを 8000 に設定し LDA #1、ADC #2（C=0）、STA $02 を実行。計 7 周期で 0802 が 3。2008 書込が 2000 と同じ効果を持つ |
| T3 | OAMADDR=0、ページ 02 に 00〜FF を置き両位相で DMA。全 256 回の書込値、停止 513/514 周期、PPU 1539/1542 ドット進行を確認。途中の NMI が復帰時に IRQ より先に処理される |
| T4 | 完全な 2 フレームを計測し、描画無効で各 89342、有効で偶数 89342、奇数 89341 ドット。241 行ドット 1 の NMI、2002 連続読出の bit 7 が 1→0、AABB/ABAB の別名参照を確認 |
| T5 | 位相 0 から 1,789,773 CPU 周期で 48,000 標本。各音源単独で非無音、全停止後は無音。4 ステップで IRQ 許可時に 4015 の bit 6 が読出後に消え、5 ステップでは発生しない |
| T6 | 1P に A と右、2P に B を設定し 4016 に 1→0 を書く。交互に各 9 回読み D0 が順に 100000011 と 010000001。途中の入力変更は次のラッチで反映 |
| T7 | 自作 ROM で背景、移動スプライト、音階を出し、600 フレームの固定操作列を再生。各フレームの RGBA と変換前 PCM（i16 リトルエンディアン）の SHA-256 を参照 Rust 実行と全環境で照合。既知の座標・色・発音開始も独立に照合 |
| T8 | Android arm64 実機に APK を導入し文書選択から起動。右と A の同時押しで移動とジャンプ、回転後の表示比、ホームへ 10 秒退避中の無音、復帰時の入力解除と次フレーム継続を確認 |
| T9 | iPhone 実機で署名ビルドを起動し Files から選択。斜め移動と B の同時操作、画面ロックと音声割込後に二重再生や押しっぱなしがなく同じ場面から再開できることを確認 |
| T10 | HTTPS 上の Chrome、Firefox、Safari で選択取消、破損 ROM、正常 ROM の順に試す。操作後に音が出て、タッチ端末で同時押しと pointercancel が機能し、別タブで 10 秒後に戻っても早送りや古い音声がないことを確認 |

端末名、OS、ブラウザ版、ビルド識別子、音声欠落回数を記録する。シミュレーターだけで実機試験を合格扱いにしない。
