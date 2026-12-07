#!/usr/bin/env pwsh
# 探针 —— **sherpa VAD 在真机上真切语音区间**（2026-12-07）。
# ============================================================================
#
# ## 它量的是什么
#
#   `neuron/examples/sherpa_vad_smoke`（**仓里就有**）交叉编译成 arm64 Android
#   ⇒ ⇒ 推到真机 `/data/local/tmp` ⇒ ⇒ 用**真权重**（silero_vad.onnx）跑一段
#   **真语音** ⇒ ⇒ 期望：**至少一段语音区间**；再用一段**自合成的 3 s 全静音**
#   ⇒ ⇒ 期望：**零段**。
#
#   ⚠️ **为什么走「独立二进制」而不是重编那个 App** ——
#   设备上装的是 **release 包**，它那份 `libencephalon.so` 是**更早**编的
#   ⇒ ⇒ 里面**没有** `/v1/audio/vad` ⇒ ⇒ 走 App 那条路必须先重编 + 重打 + 装机
#   ⇒ ⇒ 这一刀量的是**引擎腿**（ sherpa VAD 在 ARM 上算不算得对）⇒ ⇒ 用 bench 侧
#   独立二进制（MNN 那一列同款的路）⇒ ⇒ **零安装、零卸载、零数据损失**。
#
# ## 怎么跑
#
#   pwsh -File scripts/probe-device-vad.ps1 -Device ee6b4832
#   pwsh -File scripts/probe-device-vad.ps1 -Device 192.168.31.193:38049 -SkipBuild
#
#   · `-Device`   adb serial（不给 ⇒ 自动挑第一台 `device` 状态的机器）
#   · `-Wav`      真语音（默认取 ASR 那份 en.wav ⇒ 找不到就换 zh.wav）
#   · `-Weight`   silero_vad.onnx（默认取模型库里那一枚）
#   · `-SkipBuild` 复用已经编好的二进制
#
# ## 退出码
#
#   0 绿（真语音切出区间 ＋ 静音零段） / 1 红（判据不成立） / 2 判不了（前提缺）。

param(
  [string]$Device = "",
  [string]$Wav = "",
  [string]$Weight = "",
  [string]$TargetDir = "C:/t/neuron-android-vad",
  [string]$NdkVersion = "30.0.14904198",
  [int]$ApiLevel = 24,
  [switch]$SkipBuild
)

$ErrorActionPreference = 'Continue'
$repo = Split-Path -Parent $PSScriptRoot

function Fail($msg, [int]$code = 2) {
  Write-Host "✖ $msg" -ForegroundColor Red
  exit $code
}

# ---- 设备 ----
if (-not $Device) {
  $line = (& adb devices | Select-String -Pattern 'sdevice$' | Select-Object -First 1)
  if (-not $line) { Fail "没有一台状态是 device 的机器（adb devices 自己看）" }
  $Device = ($line.ToString() -split 's+')[0]
}
Write-Host "device : $Device"

# ---- 资产 ----
if (-not $Wav) {
  foreach ($n in @('en.wav', 'zh.wav')) {
    $p = Join-Path $env:USERPROFILE ".neuron\models\asr\sensevoice-small\$n"
    if (Test-Path $p) { $Wav = $p; break }
  }
}
if (-not $Wav -or -not (Test-Path $Wav)) { Fail "找不到真语音样本（用 -Wav 指一个 wav）" }
if (-not $Weight) {
  $Weight = Join-Path $env:USERPROFILE ".neuron\models\vad\silero-vad\silero_vad.onnx"
}
if (-not (Test-Path $Weight)) { Fail "找不到 silero_vad.onnx（用 -Weight 指一个）" }
Write-Host "wav    : $Wav"
Write-Host "weight : $Weight"

# ---- 交叉编译（**最小档** ⇒ 不带 candle ⇒ 几分钟）----
$bin = Join-Path $TargetDir "aarch64-linux-android\release\examples\sherpa_vad_smoke"
if (-not $SkipBuild) {
  $ndk = Join-Path $env:LOCALAPPDATA "Android\Sdk\ndk\$NdkVersion"
  $binDir = Join-Path $ndk "toolchains\llvm\prebuilt\windows-x86_64\bin"
  $clang = Join-Path $binDir "aarch64-linux-android$ApiLevel-clang.cmd"
  $ar = (Get-ChildItem $binDir -Filter 'llvm-ar*' | Select-Object -First 1 -ExpandProperty FullName)
  if (-not (Test-Path $clang)) { Fail "NDK clang 不在：$clang" }
  if (-not $ar) { Fail "NDK llvm-ar 不在：$binDir" }
  $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = $clang
  $env:CC_aarch64_linux_android = $clang
  $env:AR_aarch64_linux_android = $ar
  $env:CARGO_TARGET_DIR = $TargetDir
  Write-Host "build  : cargo build --target aarch64-linux-android --release --example sherpa_vad_smoke --no-default-features --features sherpa"
  & cargo build --manifest-path (Join-Path $repo 'Cargo.toml') --target aarch64-linux-android --release --example sherpa_vad_smoke --no-default-features --features sherpa
  if ($LASTEXITCODE -ne 0) { Fail "交叉编译失败（EXIT=$LASTEXITCODE）" }
}
if (-not (Test-Path $bin)) { Fail "二进制不在：$bin" }

# ---- 静音负控（**自合成** ⇒ 不引外部文件 ⇒ 「没量」与「量到 0」分得开）----
$sil = Join-Path $TargetDir 'vad_silence_3s.wav'
if (-not (Test-Path $sil)) {
  $sr = 16000; $n = $sr * 3; $data = $n * 2
  $ms = [System.IO.MemoryStream]::new()
  $bw = [System.IO.BinaryWriter]::new($ms)
  $bw.Write([System.Text.Encoding]::ASCII.GetBytes('RIFF')); $bw.Write([int](36 + $data))
  $bw.Write([System.Text.Encoding]::ASCII.GetBytes('WAVE')); $bw.Write([System.Text.Encoding]::ASCII.GetBytes('fmt ')); $bw.Write([int]16)
  $bw.Write([int16]1); $bw.Write([int16]1); $bw.Write([int]$sr); $bw.Write([int]($sr * 2)); $bw.Write([int16]2); $bw.Write([int16]16)
  $bw.Write([System.Text.Encoding]::ASCII.GetBytes('data')); $bw.Write([int]$data)
  $bw.Write((New-Object byte[] $data)); $bw.Flush()
  [System.IO.File]::WriteAllBytes($sil, $ms.ToArray())
}

# ---- 推 ----
$pre = Join-Path $TargetDir 'sherpa-onnx-prebuilt\jniLibs\arm64-v8a'
$remote = '/data/local/tmp/vad'
& adb -s $Device shell mkdir -p "$remote/model" | Out-Null
& adb -s $Device push $bin "$remote/sherpa_vad_smoke" | Out-Null
& adb -s $Device push (Join-Path $pre 'libsherpa-onnx-c-api.so') "$remote/" | Out-Null
& adb -s $Device push (Join-Path $pre 'libonnxruntime.so') "$remote/" | Out-Null
& adb -s $Device push $Weight "$remote/model/silero_vad.onnx" | Out-Null
& adb -s $Device push $Wav "$remote/speech.wav" | Out-Null
& adb -s $Device push $sil "$remote/silence.wav" | Out-Null
& adb -s $Device shell chmod 755 "$remote/sherpa_vad_smoke" | Out-Null

# ---- 跑 ----
$run = "cd $remote && LD_LIBRARY_PATH=$remote NEURON_VAD_MODEL_PATH=$remote/model ./sherpa_vad_smoke"
# ⚠️ **设备那边求 `$?`** ⇒ ⇒ PowerShell 的 `$?` 要**转义**（不然打成 `True`）
$pos = (& adb -s $Device shell "$run $remote/speech.wav; echo EXIT=`$?") -join "`n"
$neg = (& adb -s $Device shell "$run $remote/silence.wav; echo EXIT=`$?") -join "`n"
Write-Host "=== 真语音 ==="
Write-Host $pos
Write-Host "=== 静音（负控）==="
Write-Host $neg

# ---- 判读（**两格都要成立**）----
$posRatio = [regex]::Match($pos, 'ratio ([0-9.]+)').Groups[1].Value
$posSegs = [regex]::Match($pos, 'segments\s+:\s+(\d+)').Groups[1].Value
$negSegs = [regex]::Match($neg, 'segments\s+:\s+(\d+)').Groups[1].Value
if (-not $posRatio -or -not $posSegs -or -not $negSegs) { Fail "读数解析不出来（设备上的输出形状变了？）" }
if ([double]$posRatio -le 0 -or [int]$posSegs -lt 1) {
  Write-Host "✖ 真语音那一格不成立（ratio=$posRatio segs=$posSegs）" -ForegroundColor Red
  exit 1
}
if ([int]$negSegs -ne 0) {
  Write-Host "✖ 静音负控不成立（零段才是对 ⇒ 现在切出 $negSegs 段）" -ForegroundColor Red
  exit 1
}
Write-Host "✔ 真机读数：ratio=$posRatio segments=$posSegs ＋ 静音负控 0 段" -ForegroundColor Green
exit 0
