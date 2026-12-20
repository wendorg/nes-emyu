# 共通 QA

Rust 2021 対応の Cargo、rustc、Python 3.8 以上を使用。リポジトリのルートで実行する。

- `sh tests/run.sh` は既存の core 試験（T1〜T6）を実行し、T7 を Rust で再生して fixtures/scale.csv と比較する。
- `sh tests/run.sh android.csv ios.csv web.csv` はさらに各環境の出力を照合する。各環境では fixtures/scale.nes を新規ロードし、scale.csv の pad0 と pad1 を毎フレーム実行前に設定する。出力は contracts/README.md の形式で変換前のデータから作る。ヘッダー、行数、入力、両ハッシュを比較し、最初の不一致で失敗する。
- 参照更新時のみ `sh tests/run.sh --generate` で自作 NROM、SHA-256、CSV を再生成する。差分を確認してから通常試験を再実行する。

1〜80 フレームは 1P の A、81〜160 は 2P の B を押し、以降繰り返す。3 回目の VBlank 後から入力を読み、次の画像で x が初期値 64 から毎回 ±1 変わる。4 枚目以降は y=99 の金色の幅と位置、背景先頭の青と黒を検査する。PCM は最初の3枚が無音、4枚目以降が非無音。音階の各周波数は独立測定していない。
