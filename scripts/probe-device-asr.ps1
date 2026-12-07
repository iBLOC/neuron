#!/usr/bin/env pwsh
# 探针 —— **真机手机录音经端脑到 neuron 的 16 kHz WAV 全链路**（2026-12-08）。
# ============================================================================
#
# ## 它量的是什么
#
#   手机麦克风（真机）→ 16 kHz 单声道 PCM16 → 44 字节 RIFF 头
#   → base64 → POST /api/telencephalon/voice/transcribe
#   → **端脑（telencephalon，真机上那个嵌入式大脑）** → **neuron 的 ASR runtime**
#   → 文本 ＋ duration_secs
#
#   判据分两格：
#   1. **链路口径**：回包 duration_secs 必须等于录出来的秒数（**字节没被改**）
#      ⇒ ⇒ 端脑那一跳**没有做任何格式转换**（源码级：base64 解码后原样进 runtime）。
#   2. **内容口径**：拿主机侧**同一枚图**（sherpa/SenseVoice）转写**同一段录音**
#      ⇒ ⇒ 与设备端那行文本**逐字相同**（跨设备同引擎同权重 ⇒ 承重的是对照）。
#
#   ⚠️ **为什么用 AAudio 而不是 App 的 AudioRecord** —— App 那条路要**手势**
#   （按住说话）⇒ ⇒ 本机 adb shell input 在 MIX4 上无效果（台账明载）
#   ⇒ ⇒ 设备不许注入 ⇒ ⇒ 走**独立探针**，但**参数口径与 App 逐字同形**：
#      PcmAudioRecorder.kt = 16000 / CHANNEL_IN_MONO / ENCODING_PCM_16BIT，
#      WAV 头 = asr_engine.dart 的 pcmToWav（44 字节、逐字段同序）。
#      ⇒ ⇒ 这一刀量的是**链路 + 引擎**，**不是**「App 那一屏」。
#
# ## 怎么跑
#
#   pwsh -File scripts/probe-device-asr.ps1 -Device ee6b4832
#   pwsh -File scripts/probe-device-asr.ps1 -Device ee6b4832 -Seconds 14 -SkipBuild
#
#   · -Device     adb serial（不给 ⇒ 自动挑第一台 device 状态的机器）
#   · -Seconds    录音秒数（默认 12）
#   · -PlayWav    用扬声器回放、让麦克风采到「已知内容」的 WAV
#                 （默认取 ASR 那份 en.wav ⇒ 麦克风采到的就是那句话）
#   · -SkipBuild  复用已经编好的探针
#   · -NoHost     不跑主机侧对照（只量链路那一格）
#
# ## 退出码
#
#   0 绿（链路口径 + 内容逐字对照都成立） / 1 红（判据不成立） / 2 判不了（前提缺）。
#
# ## ⚠️ 前提
#
#   1. 设备上装的是 **DEBUGGABLE** 的 com.ibloc.shadow（否则 run-as 用不了 ⇒
#      ⇒ 探针跑不成 ⇒ ⇒ 录音权限也继承不到）。
#   2. 设备上要有 ASR 权重（files/models/asr/<model_id>/{model.onnx|model.int8.onnx,tokens.txt}）。
#   3. **端脑要已启动**（脚本会冷启 App 并从 logcat 读端口 ⇒ **端口每次冷启都变**）。

param(
  [string]$Device = "",
  [int]$Seconds = 12,
  [string]$PlayWav = "",
  [string]$TargetDir = "C:/t/neuron-device-asr",
  [string]$NdkVersion = "30.0.14904198",
  [int]$ApiLevel = 33,
  [string]$Pkg = "com.ibloc.shadow",
  [switch]$SkipBuild,
  [switch]$NoHost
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
  $Device = ($line.ToString() -split '\s+')[0]
}
Write-Host "device : $Device"

# ---- 资产 ----
if (-not $PlayWav) {
  $p = Join-Path $env:USERPROFILE ".neuron\models\asr\sensevoice-small\en.wav"
  if (Test-Path $p) { $PlayWav = $p }
}
if (-not $PlayWav -or -not (Test-Path $PlayWav)) { Fail "找不到回放用的 WAV（用 -PlayWav 指一个）" }
Write-Host "play   : $PlayWav"

# ---- 探针源码（**随仓走** ⇒ 别人不用重写）----
$src = Join-Path $PSScriptRoot 'device_asr_probe.c'
if (-not (Test-Path $src)) { Fail "探针源码不在：$src" }

# ---- 交叉编译（NDK clang 直编 C ⇒ 不牵扯 cargo）----
$bin = Join-Path $TargetDir 'device_asr_probe'
if (-not $SkipBuild) {
  $ndk = Join-Path $env:LOCALAPPDATA "Android\Sdk\ndk\$NdkVersion"
  $pre = Join-Path $ndk "toolchains\llvm\prebuilt\windows-x86_64"
  $clang = Join-Path $pre "bin\clang.exe"
  $stub = Join-Path $pre "sysroot\usr\lib\aarch64-linux-android\$ApiLevel\libaaudio.so"
  if (-not (Test-Path $clang)) { Fail "NDK clang 不在：$clang" }
  if (-not (Test-Path $stub)) { Fail "libaaudio stub 不在：$stub" }
  New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
  Write-Host "build  : $clang --target=aarch64-linux-android$ApiLevel"
  & $clang "--target=aarch64-linux-android$ApiLevel" "--sysroot=$pre\sysroot" -O2 -Wall $src -o $bin $stub -lm
  if ($LASTEXITCODE -ne 0) { Fail "探针编译失败（EXIT=$LASTEXITCODE）" }
}
if (-not (Test-Path $bin)) { Fail "探针二进制不在：$bin" }

# ---- **前提**：App 必须 DEBUGGABLE（否则 run-as 不可用 ⇒ ⇒ 探针跑不成 ⇒
#        ⇒ 且录音权限继承不到）⇒ ⇒ **先判红，别跑到一半才发现** ----
$dbg = (& adb -s $Device shell "dumpsys package $Pkg | grep -i debuggable") -join " "
if ($dbg -notmatch 'flags=\[.*DEBUGGABLE') {
  Fail "$Pkg 在这台机器上**不是 DEBUGGABLE** ⇒ ⇒ run-as 不可用 ⇒ ⇒ 探针跑不成（这一格在这台机器上**判不了**）"
}
Write-Host "前提   : $Pkg 是 DEBUGGABLE ✔"

# ---- 冷启 App（端脑默认启动 ⇒ 端口每次都变 ⇒ 必须重读）----
Write-Host "=== 冷启端脑 ==="
& adb -s $Device logcat -c | Out-Null
& adb -s $Device shell am force-stop $Pkg | Out-Null
Start-Sleep -Seconds 2
& adb -s $Device shell am start -n "$Pkg/.MainActivity" | Out-Null
Start-Sleep -Seconds 15
$log = (& adb -s $Device logcat -d | Select-String -Pattern 'Encephalon started on port (\d+)') | Select-Object -Last 1
if (-not $log) { Fail "logcat 里没有 'Encephalon started on port'（端脑没起来？）" }
$tel = [regex]::Match($log.ToString(), 'port (\d+)').Groups[1].Value
if (-not $tel) { Fail "端脑端口解析不出来" }
Write-Host "端脑面 : $tel"

# ---- 权重（**只在设备上列** ⇒ 不外传）----
$models = (& adb -s $Device shell "run-as $Pkg ls files/models/asr/") -join " "
if (-not $models) { Fail "设备上没有任何 ASR 权重（files/models/asr/ 是空的）" }
Write-Host "设备ASR: $models"

# ---- 推探针 + 回放音频（进 App 私有目录 ⇒ **继承它的 RECORD_AUDIO**）----
& adb -s $Device push $bin /data/local/tmp/device_asr_probe | Out-Null
& adb -s $Device push $PlayWav /data/local/tmp/en_play.wav | Out-Null
& adb -s $Device shell "chmod 755 /data/local/tmp/device_asr_probe" | Out-Null
& adb -s $Device shell "run-as $Pkg sh -c 'cp /data/local/tmp/device_asr_probe files/device_asr_probe; cp /data/local/tmp/en_play.wav files/en_play.wav'" | Out-Null
$probe = (& adb -s $Device shell "run-as $Pkg ls -la files/device_asr_probe") -join " "
if ($probe -notmatch 'device_asr_probe') { Fail "探针没进 App 私有目录（run-as 失败？App 不是 DEBUGGABLE？）" }

# ---- 跑探针（**设备上**录音 + **设备上**直接打端脑那一条路由）----
Write-Host "=== 真机录音 → 端脑 → neuron ==="
#   ⚠️ **不经 sh -c** —— adb shell 会把单引号吃掉 ⇒ ⇒ 参数丢失
#   （症状：探针跑起来了但 play: read failed ＋ ERR open files/mic.wav）。
$out = (& adb -s $Device shell "run-as $Pkg files/device_asr_probe --port $tel --play-src files/en_play.wav --out files/mic.wav --seconds $Seconds") -join "`n"
Write-Host $out

if ($out -notmatch 'capture: frames=(\d+) rate=(\d+) dur=([0-9.]+)') {
  Fail "探针输出解析不出来（形状变了？）"
}
$frames = [int]$Matches[1]
$rate = [int]$Matches[2]
$dur = [double]$Matches[3]
$resp = [regex]::Match($out, '"text":"(.*?)"').Groups[1].Value
$rspDur = [regex]::Match($out, '"duration_secs":([0-9.]+)').Groups[1].Value
if (-not $resp) { Fail "端脑没回文本（HTTP 不 200？）" }

Write-Host "录到的  : $frames 帧 @ $($rate) Hz = $dur s"
Write-Host "端脑回包: '$resp'  duration_secs=$rspDur"

# ---- 判据 1：**字节没被改**（duration 守恒）----
if ([math]::Abs([double]$rspDur - $dur) -gt 0.05) {
  Write-Host "✖ 链路口径不成立：端脑回 duration_secs=$rspDur，录的是 $dur s ⇒ 字节被改了？" -ForegroundColor Red
  exit 1
}
if ($rate -ne 16000) {
  Write-Host "✖ 采样率不是 16000（$rate）" -ForegroundColor Red
  exit 1
}
Write-Host "✔ 链路口径：duration 守恒（$dur s）＋ 采样率 16000 Hz"

if ($NoHost) { exit 0 }

# ---- 判据 2：**跨设备逐字对照**（主机同一枚图 vs 设备同一枚图）----
#   拉回录音（**base64 走 ⇒ 不经 PowerShell 的文本重定向** ⇒ 不改字节）
$raw = (& adb -s $Device shell "run-as $Pkg base64 files/mic.wav") -join ""
$raw = $raw -replace "`r|`n", ""
$local = Join-Path $TargetDir 'mic.wav'
[IO.File]::WriteAllBytes($local, [Convert]::FromBase64String($raw))
Write-Host "拉回   : $local ($((Get-Item $local).Length) B)"

$modelDir = Join-Path $env:USERPROFILE ".neuron\models\asr\sensevoice-small"
if (-not (Test-Path (Join-Path $modelDir 'model.onnx'))) { Fail "主机上找不到 ASR 模型：$modelDir" }
$env:NEURON_ASR_MODEL_PATH = $modelDir
$env:NEURON_ASR_BENCH_WAVS = $local
$env:NEURON_ASR_ONNX_FILE = 'model.onnx'
$env:NEURON_ASR_BENCH_PROFILE = 'quick'
$env:CARGO_TARGET_DIR = 'C:/t/neuron-sherpa-asr'
Write-Host "=== 主机侧同一枚图转写同一段录音 ==="
& cargo bench --manifest-path (Join-Path $repo 'Cargo.toml') --bench asr_speed --no-default-features --features "tract,sherpa" --offline
$report = Get-Content (Join-Path $repo 'target\asr-speed-compare.md') -ErrorAction SilentlyContinue
#   ⚠️ **要取带 `sherpa` 的那一行** —— 报告里 mic.wav 有两行
#   （一行是数据、一行是 `SKIPPED (an engine failed)`）⇒ ⇒ 取错行 ⇒ 抓到空串。
$row = ($report | Select-String -Pattern '^\| mic\.wav \| .*\| sherpa \|') | Select-Object -First 1
if (-not $row) { Fail "主机侧 bench 报告里没有 mic.wav 的 sherpa 那一行" }
$hostText = [regex]::Match($row.ToString(), '`([^`]*)`').Groups[1].Value
if (-not $hostText) { Fail "主机侧文本解析不出来（报告形状变了？）" }
Write-Host "主机   : '$hostText'"
Write-Host "设备   : '$resp'"

if ($hostText.Trim() -ne $resp.Trim()) {
  Write-Host "✖ 内容口径不成立：主机与设备不逐字相同" -ForegroundColor Red
  exit 1
}
Write-Host "✔ 内容口径：主机与设备**逐字相同**" -ForegroundColor Green
exit 0
