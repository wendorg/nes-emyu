# iPhone での実行

apps/ios で実行。Apple Silicon、Xcode 本体、XcodeGen、Rust stable を使用。

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
bash build.sh
xcodebuild -project NES.xcodeproj -scheme NES -destination 'generic/platform=iOS Simulator' build
open NES.xcodeproj
```

Signing & Capabilities で Team と一意な Bundle Identifier を設定。iOS 16 以降の iPhone に Release で Run。配布時は Product → Archive → Distribute App。

T9 では Files から自作 ROM を開き Play。斜め矢印と B を同時に押し、スライドと離指を確認。押下中のロック、音声割込を別々に試し、解除後に停止フレームが変わらず Play で同じ場面から入力残りや二重音声なく続くことを確認。不正 ROM を開いた後も Play で元のゲームを続ける。Silent は単調時計を使用。

T7 は Files で scale.nes を選び T7 で scale.csv を選択。別インスタンスで再生した ios.csv を保存し参照 CSV と cmp で比較。Mac で同じ Swift と ABI を検査する場合は以下を実行。

```sh
bash build.sh host
q=../../fixtures/scale
target/check "$q.nes"
target/replay "$q.nes" "$q.csv" > target/ios.csv
cmp target/ios.csv "$q.csv"
```
