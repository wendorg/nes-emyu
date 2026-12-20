# Android

apps/android で実行。JDK 17、Android SDK 35、NDK r27c を用意し ANDROID_NDK_HOME と HOST_TAG (Mac は darwin-x86_64) を設定する。

```sh
rustup target add aarch64-linux-android x86_64-linux-android
sh native.sh
gradle assembleDebug # Gradle 8.9, ANDROID_HOME 設定済み
```

Gradle の代わりに Kotlin 2.0.21 の KOTLIN_HOME を設定し、その bin と build-tools/35.0.0 を PATH に追加して以下でも生成可能。build/debug.jks はローカル検証専用。

```sh
mkdir -p build
sh debug.sh "$ANDROID_HOME/platforms/android-35/android.jar"
adb install -r build/nes-debug.apk
```

T8 は「ROM を選択」で自作 ROM を開き「再開」。右と A の同時押し、回転後の 16:15、ホームへ10秒退避中の無音、戻った時の停止と入力解除、再開後の継続を確認する。無効 ROM の選択後も再開可能。

## T7

```sh
mkdir -p build
cp ../../fixtures/scale.nes build/input.nes
cp ../../fixtures/scale.csv build/input.csv
cargo build --release
kotlinc src/main/java/Core.kt tests/Replay.kt -include-runtime -d build/test.jar
java -Djava.library.path=target/release -jar build/test.jar
cmp build/input.csv build/output.csv
```

端末では debug APK で以下を実行。「T7 OK」の表示後に出力を取得する。

```sh
adb shell am force-stop dev.nes
adb shell run-as dev.nes mkdir -p files
adb shell -T run-as dev.nes sh -c "'cat > files/input.nes'" < build/input.nes
adb shell -T run-as dev.nes sh -c "'cat > files/input.csv'" < build/input.csv
adb shell am start -n dev.nes/.Player --ez t7 true
# T7 OK 後
adb exec-out run-as dev.nes cat files/output.csv > build/android.csv
cmp build/input.csv build/android.csv
```
