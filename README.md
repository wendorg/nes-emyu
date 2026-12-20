# NES エミュレーター

Rust の共通コアで NTSC の NROM を実行する。試用には同梱の自作 ROM [scale.nes](fixtures/scale.nes) を使える。対応範囲と受入条件は [DESIGN.md](DESIGN.md) を参照。

## 起動

各リンク先に必要なツールとビルド手順がある。生成物はローカルで作成する。

- [Web](apps/web/README.md) — apps/web で `sh build.sh` を実行。dist を HTTPS で配信し、.wasm に application/wasm を設定する。ブラウザで ROM を選んで開始。矢印で方向、X で A、Z で B を入力する。
- [Android](apps/android/README.md) — apps/android で `sh native.sh` と `gradle assembleDebug` を実行し、生成した APK を端末にインストールする。手動ビルドの場合は `adb install -r build/nes-debug.apk` を使う。端末にコピーしたファイルを「ROM を選択」で開き「再開」を押す。
- [iPhone](apps/ios/README.md) — apps/ios で `bash build.sh` を実行。NES.xcodeproj を Xcode で開き、Team と Bundle Identifier を設定して iOS 16 以上の端末で Run。Files から ROM を選び Play を押す。

## 統合受入記録

対象は f7bff07。**最終受入は保留**。Rust とホスト上の出力に差異はなかった。

| 試験 | 結果と残件 |
| --- | --- |
| T1〜T6 | release で ROM、CPU・バス、DMA、PPU、APU、入力を含む単体試験 19 件と文書試験 2 件が全件成功。cart の ppu_read に未使用警告あり。 |
| T7 | Rust 参照を再実行し、保存済みの Kotlin/JNI、Swift/C ABI、Node/Wasm のホスト CSV と照合。各 600 フレームの入力、RGBA と変換前 PCM の SHA-256 が全件一致。背景色、スプライト位置・色、4 枚目の発音開始も合格。各環境の担当が端末・ブラウザで再取得して照合するまで実環境は保留。 |
| T8・Android 担当 | debug APK の ZIP 整合性と arm64-v8a、x86_64 の共有ライブラリを確認。署名済み配布 AAB は未確認。arm64 実機で同時押し、回転、10 秒退避と復帰を確認する。scale.nes の移動は 1P A と 2P B に対応するため、右移動とジャンプには別の対応 ROM が必要。 |
| T9・iOS 担当 | 検証 Mac の選択先は Command Line Tools。Xcode での Archive、署名 IPA または TestFlight、iPhone での斜め入力と B、ロック・音声割込後の復帰は未確認。 |
| T10・Web 担当 | dist に HTML、JS、Worker、Worklet、Wasm があることを確認。HTTPS 上の Chrome、Firefox、Safari で選択取消、破損後の正常読込、発音、同時タッチ、pointercancel、10 秒のタブ退避と復帰は未確認。 |

## 再試験

Rust、Cargo、Python 3.8 以上を用意し、ルートで実行する。各アプリの README に従って同じ版から CSV を取得し、下記のパスを実際の保存先に置き換える。

```sh
sh tests/run.sh android.csv ios.csv web.csv
```

引数を省くとコアと Rust 参照だけを検査する。比較形式と独立検査の範囲は [共通 QA](tests/README.md) を参照。

## Mapper 4（試験対応）

iNES の PRG 32 KiB、CHR 32 KiB、フラグ 0x40 / 0x41 に対応。IRQ は描画走査線単位の近似で、PRG RAM は未対応です。
