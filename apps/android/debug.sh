set -eu
sed 's/<manifest /<manifest package="dev.nes" android:versionCode="1" android:versionName="1.0" /;s/<application /<uses-sdk android:minSdkVersion="26" android:targetSdkVersion="35"\/><application android:debuggable="true" /' src/main/AndroidManifest.xml > build/AndroidManifest.xml
cd build
aapt2 link -I "$1" --manifest AndroidManifest.xml -o raw.apk
kotlinc ../src/main/java/*.kt -cp "$1" -d app.jar
d8 --min-api 26 --lib "$1" app.jar "$KOTLIN_HOME/lib/kotlin-stdlib.jar"
mkdir -p lib
cp -R ../src/main/jniLibs/. lib/
zip -q -r raw.apk classes.dex lib/arm64-v8a lib/x86_64
zipalign -f 4 raw.apk aligned.apk
if ! test -f debug.jks; then
 keytool -genkeypair -keystore debug.jks -storepass android -alias debug -keyalg RSA -dname CN=Debug -validity 3650
fi
apksigner sign --ks debug.jks --ks-pass pass:android --out nes-debug.apk aligned.apk
apksigner verify --verbose nes-debug.apk
