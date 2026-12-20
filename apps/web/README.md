# NROM Web

apps/web で Rust stable、TypeScript 5.9.3 の tsc、wasm-bindgen CLI を使用する。

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.105 --locked
npm install -g typescript@5.9.3
sh build.sh
```

dist/ を HTTPS の静的ホストに配置する。例として Caddy のサイト設定を示す。ドメインと配置先は環境に合わせる。

```
nes.example.org {
    root * /srv/nes/dist
    header *.wasm Content-Type application/wasm
    file_server
}
```

## T7

ROM 選択後「T7 CSV 照合」で contracts/README.md の参照 CSV を選ぶ。
独立した Machine で 600 回実行し、変換前の出力を照合する。「結果 CSV」で実測値を保存できる。
Node 24 ではビルド後に次も実行できる。Worker のメッセージ入口を直接呼び、破損 ROM への切替失敗後の続行も検査する。

```sh
node check.mjs ../../fixtures/scale /tmp/web.csv
```

## T10 手順

HTTPS 上の Chrome、Firefox、Safari でそれぞれ実施する。

1. ROM 選択を取り消し、破損ファイル、正常な .nes の順で選ぶ。エラー後も選択できることを確認する。
2. 開始を押して音と映像を確認する。矢印と X(A)、Z(B)、右 Shift(Select)、Enter(Start) も使える。
3. タッチで方向と A を押し、方向を滑らせる。pointercancel 時に該当接点だけ解除されることを確認する。
4. 別タブで 10 秒待って戻り、停止を確認する。再開後に早送りや残音がないことを確認する。音声割込でも繰り返す。
5. 再読込で ROM 選択前に戻ること、ネットワークに ROM が出ないことを確認する。
