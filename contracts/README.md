# nes-core 0.1.0 / ABI 1

DESIGN.md §2–4 準拠。初期と reset 後は不透明黒と PCM 空、reset は通算番号と入力を保持。
スタブのみ各画素 [pad0,pad1,y,255]、PCM 800 標本 (50 標本ごと +1024 と -1024 を交互)。
実装版の PCM 長は可変。変更・Wasm メモリ拡張前にホストへコピーする。

CPU 周期 0 を偶数として Bus → Apu → Ppu0 → Ppu1 → Ppu2 を反復。
Access はダミーを含む 1 操作。読出結果は同周期に返す。DMA は偶数読出、奇数書込。
各操作後の NMI 上昇を Lines に保持し受理時に消去。IRQ は現在値。
VBlank 開始直後に次の Phase を保存する。

試験組は自作 iNES の name.nes と UTF-8 の name.csv。
ヘッダー frame,pad0,pad1,rgba_sha256,pcm_sha256 の後に 1 始まり連番、
実行前マスク各 0–255 (十進)、実行後 RGBA 行順と PCM i16le の SHA-256 小文字16進。
ROM 全体の SHA-256 を name.sha256 に記録。T7 は600行のデータを使う。
