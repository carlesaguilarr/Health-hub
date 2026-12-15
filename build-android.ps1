param(
    [switch]$Install,
    [switch]$Release
)

$ErrorActionPreference = "Stop"

$sdk = "$env:LOCALAPPDATA\Android\Sdk"
$ndk = "$sdk\ndk\27.0.12077973"
$jbr = "C:\Program Files\Android\Android Studio\jbr"

$env:ANDROID_HOME = $sdk
$env:ANDROID_NDK_HOME = $ndk
$env:ANDROID_NDK_ROOT = $ndk
if (Test-Path $jbr) {
    $env:JAVA_HOME = $jbr
} elseif (-not $env:JAVA_HOME -or -not (Test-Path "$env:JAVA_HOME\bin\javac.exe")) {
    $localJdk = Get-ChildItem "$env:LOCALAPPDATA\Android\jdk-17\*" -Directory -ErrorAction SilentlyContinue |
        Where-Object { Test-Path (Join-Path $_.FullName "bin\javac.exe") } |
        Select-Object -First 1 -ExpandProperty FullName
    $scoopJdk = "$env:USERPROFILE\scoop\apps\temurin17-jdk\current"
    if ($localJdk) {
        $env:JAVA_HOME = $localJdk
    } elseif (Test-Path "$scoopJdk\bin\javac.exe") {
        $env:JAVA_HOME = $scoopJdk
    }
}
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\scoop\apps\mingw\current\bin;$sdk\platform-tools;$env:JAVA_HOME\bin;$env:PATH"

$jniLibs = Join-Path $PSScriptRoot "android\app\src\main\jniLibs"
$cargoProfile = if ($Release) { "--release" } else { "" }

Write-Host "==> Building Rust native libraries (arm64-v8a, x86_64) via cargo-ndk..."
if ($Release) {
    cargo ndk -t arm64-v8a -t x86_64 -o $jniLibs build --lib --release
} else {
    cargo ndk -t arm64-v8a -t x86_64 -o $jniLibs build --lib
}

Push-Location (Join-Path $PSScriptRoot "android")
try {
    $gradlew = Join-Path (Get-Location) "gradlew.bat"
    if (-not (Test-Path $gradlew)) {
        $cachedGradle = Get-ChildItem "$env:USERPROFILE\.gradle\wrapper\dists\gradle-8.12-all" -Recurse -Filter "gradle.bat" |
            Select-Object -First 1 -ExpandProperty FullName
        & $cachedGradle wrapper
    }
    $task = if ($Release) { "assembleRelease" } else { "assembleDebug" }
    Write-Host "==> Running Gradle $task..."
    & .\gradlew.bat $task
} finally {
    Pop-Location
}

$apk = if ($Release) {
    $signed = Join-Path $PSScriptRoot "android\app\build\outputs\apk\release\app-release.apk"
    if (Test-Path $signed) { $signed } else { Join-Path $PSScriptRoot "android\app\build\outputs\apk\release\app-release-unsigned.apk" }
} else {
    Join-Path $PSScriptRoot "android\app\build\outputs\apk\debug\app-debug.apk"
}
if (Test-Path $apk) {
    Write-Host "==> APK built at: $apk"
    if ($Install) {
        Write-Host "==> Installing and launching on connected device/emulator..."
        $serial = adb devices |
            Select-String -Pattern '^([^\s]+)\tdevice$' |
            ForEach-Object { $_.Matches[0].Groups[1].Value } |
            Select-Object -First 1
        if ($serial) {
            Write-Host "==> Targeting device: $serial"
            adb -s $serial install -r $apk
            adb -s $serial shell am start -n com.example.androidapp/.MainActivity
        } else {
            adb install -r $apk
            adb shell am start -n com.example.androidapp/.MainActivity
        }
    }
}
