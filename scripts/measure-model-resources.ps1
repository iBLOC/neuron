# =====================================================================
# 实测资源档测量脚本（磁盘／内存／显存）—— 「同类真机」数字的**唯一产出口**
# =====================================================================
#
# ⚠️ **为什么要有这个脚本**（2026-12-17 那一刀）
#
# 用户要的是「**所有模型的推荐磁盘/内存/显存开销**」⇒ ⇒ 而这三个数字**只认
# 同类真机实测** ⇒ ⇒ 「同类」要能被**复现**⇒ ⇒ 就得有一份**逐字口径**的
# 脚本 ⇒ ⇒ 别人在自己的真机上跑同一份脚本 ⇒ ⇒ 产出的记录能直接进
# `models/resources/resource-profiles.json` ⇒ ⇒ 「手机 arm64 档」从此不是一句
# 「以后再说」，而是**跑一次就有**。
#
# ⚠️ **本脚本不产生任何估算** —— 测不到的那一格**不写**（不是 0）⇒ ⇒ 与
# `src/models/resources.rs` 的三条纪律一一对应。
#
# ⚠️⚠️⚠️ **为什么每一枚模型都要一个全新的进程**（这是本脚本最要紧的一条）
#
# Windows 的 `PeakWorkingSet64` 是**进程一生**的高水位 ⇒ ⇒ 它**只涨不跌**
# ⇒ ⇒ 同一个进程里先加载 A 再加载 B ⇒ ⇒ B 那一格读到的峰值**含着 A 的
# 内存** ⇒ ⇒ 那不是「B 的开销」，那是「A+B 的开销」⇒ ⇒ 数字会随测量顺序
# 变化 ⇒ ⇒ **不可比、不可信**。
#
# ⇒ ⇒ `-Mode batch` **每枚模型起一个自己的 neuron_server** ⇒ ⇒ 每一次读数
# 都是「一个只装了那一枚模型的进程」的峰值 ⇒ ⇒ 可比。
#
# 用法（Windows 桌面档）：
#
#   # ① 只测磁盘（不需要起服务）
#   powershell -File scripts/measure-model-resources.ps1 -Mode disk -Engine llm -ModelId qwen3-0.6b
#
#   # ② 测加载后的内存峰值（服务已在跑，给出它的进程号）
#   powershell -File scripts/measure-model-resources.ps1 -Mode load -Engine llm -ModelId qwen3-0.6b -ServerPid 12345 -WarmupUrl http://127.0.0.1:8083/v1/chat/completions -Backend candle -Accel cpu
#
#   # ③ 批量（推荐）：按规格文件逐条测，每条**自起一个进程**
#   powershell -File scripts/measure-model-resources.ps1 -Mode batch -Spec models/resources/measure-spec.json -ServerExe target/release/examples/neuron_server.exe -Out out.json
#
# ⚠️ **口径**：
#   · 磁盘＝模型目录**递归**文件字节之和 ⇒ ⇒ 「模型落盘后真实占多少字节」。
#   · 内存＝**进程**的 PeakWorkingSet64（Windows 口径：常驻集峰值，含映射页）
#     ⇒ ⇒ 「这个后端把这一枚模型跑起来要占多少常驻内存」。
#   · 显存＝`nvidia-smi --query-compute-apps` 报给该进程的 used_gpu_memory
#     采样峰值 ⇒ ⇒ **GPU 档才有**；CPU 档这一格**不写**。
#
# ⚠️ **不写什么**：估算值、模型卡标称值、参数量的经验换算 ⇒ ⇒ 一律不写。
#
[CmdletBinding()]
param(
    [ValidateSet("disk", "load", "batch")]
    [string]$Mode = "disk",

    # 模型库根（neuron 的第一个根）
    [string]$ModelRoot = (Join-Path $env:USERPROFILE ".neuron\models"),

    # 能力族（llm/tts/asr/...）
    [string]$Engine = "",
    # 模型 id（不带引擎前缀）
    [string]$ModelId = "",

    # 一次扫全盘（-Mode disk）
    [switch]$ScanAll,

    # -Mode batch：规格文件（JSON 数组）
    [string]$Spec = "",

    # -Mode batch：被测服务（每枚模型起一个自己的）
    [string]$ServerExe = "",
    [int]$ServerPort = 8083,
    [int]$ServerStartupTimeoutSec = 180,

    # -Mode load
    [int]$ServerPid = 0,
    [string]$WarmupUrl = "",
    [string]$WarmupBodyFile = "",
    [int]$SampleIntervalMs = 200,
    [int]$TimeoutSec = 900,

    # 档位与口径（写进记录里）
    [string]$Tier = "desktop-windows-x64",
    [string]$Backend = "",
    [string]$Quantization = "",
    [string]$Accel = "cpu",

    # 落盘
    [string]$Out = ""
)

$ErrorActionPreference = "Stop"

# ⚠️ **落盘的小工具** —— 两个坑：
#   ❶ Set-Content 在路径过长时抛的是 PathTooLongEx（而且带 BOM ⇒ JSON.parse 会炸）
#   ❷ 相对路径要按**仓根**解析（不是进程的 CWD）—— 谁从哪儿调它，输出都落一处
function Write-JsonFile {
    param([string]$Path, [string]$Json)
    $full = if ([System.IO.Path]::IsPathRooted($Path)) {
        $Path
    } else {
        Join-Path (Split-Path -Parent $PSScriptRoot) $Path
    }
    $dir = Split-Path -Parent $full
    if ($dir -and -not (Test-Path -LiteralPath $dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
    [System.IO.File]::WriteAllText($full, $Json, (New-Object System.Text.UTF8Encoding($false)))
    Write-Host ("写出: " + $full)
    return $full
}

# ⚠️ **找一个没人占的端口** —— 端口上有残留服务 ⇒ ⇒ 自己起的服务绑不上
# ⇒ ⇒ warmup 被**别人**接走 ⇒ ⇒ 采样器采的是**自己那个死掉的进程**
# ⇒ ⇒ ⇒ 数字是**别的进程的**（实测踩过：采到 310 MB / 225 MiB 的假读数）
# ⇒ ⇒ ⇒ 所以每枚模型都**独占一个当场确认空闲的端口**。
function Get-FreePort {
    param([int]$Start, [int]$Count)
    for ($i = 0; $i -lt $Count; $i++) {
        $p = $Start + $i
        $busy = $false
        try {
            $conns = Get-NetTCPConnection -LocalPort $p -State Listen -ErrorAction SilentlyContinue
            if ($conns) { $busy = $true }
        } catch { $busy = $false }
        if (-not $busy) { return $p }
    }
    return $Start
}

function Get-ModelDirBytes {
    param([string]$Dir)
    if (-not (Test-Path -LiteralPath $Dir)) { return $null }
    $sum = 0L
    Get-ChildItem -LiteralPath $Dir -Recurse -File -Force -ErrorAction SilentlyContinue |
        ForEach-Object { $sum += $_.Length }
    return $sum
}

function Get-DeviceFacts {
    $cs  = Get-CimInstance Win32_ComputerSystem
    $os  = Get-CimInstance Win32_OperatingSystem
    $cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
    $gpu = $null
    try {
        $gpu = (nvidia-smi --query-gpu=name,memory.total --format=csv,noheader 2>$null | Select-Object -First 1)
    } catch { $gpu = $null }
    [ordered]@{
        device_class  = "desktop-pc"
        device        = "$($cpu.Name.Trim()) / $([math]::Round($cs.TotalPhysicalMemory/1GB,1)) GiB RAM"
        os            = "$($os.Caption) $($os.Version) $($os.OSArchitecture)"
        ram           = "$([math]::Round($cs.TotalPhysicalMemory/1GB,2)) GiB ($($cs.TotalPhysicalMemory) B)"
        vram          = if ($gpu) { $gpu.Trim() } else { "no nvidia-smi" }
        cpu           = $cpu.Name.Trim()
        logical_cpus  = $cs.NumberOfLogicalProcessors
    }
}

# ------------------------------------------------------------------ 采样器
#
# ⚠️ **采样器起在后台 job 里**（每 200 ms 采一次）⇒ ⇒ 峰值**抓得住**
# （加载那一下的瞬时高水位不会漏）⇒ ⇒ 且采的是**该进程**的
# PeakWorkingSet64 ⇒ ⇒ 在「一个进程只装一枚模型」的前提下 = 那枚模型的
# 常驻内存峰值。
function Start-Sampler {
    param([int]$TargetPid, [int]$Interval, [string]$SnapPath)
    # ⚠️ **先把上一轮的陈文件删掉** —— 否则「采样器一个样本都没抓到」这一档
    # 会读到**上一轮**的峰值 ⇒ ⇒ 数字会串档。
    Remove-Item -LiteralPath $SnapPath -ErrorAction SilentlyContinue
    Start-Job -ScriptBlock {
        param($p, $interval, $snap)
        $pRss = 0L
        $pVram = 0
        $n = 0
        while ($true) {
            $n++
            try {
                $proc = Get-Process -Id $p -ErrorAction Stop
                if ($proc.PeakWorkingSet64 -gt $pRss) { $pRss = $proc.PeakWorkingSet64 }
            } catch { }
            # ⚠️⚠️ **显存怎么采**（2026-12-17 真机读数打出来的坑）——
            # **Windows（WDDM）下 nvidia-smi 的 per-process 显存查询每一行都是
            # [N/A]**（实测：本机 28 行全是 [N/A]）⇒ ⇒ 那条路在 Windows 上
            # **恒读成 0** ⇒ ⇒ ⇒ 改用 **Windows 的 GPU 性能计数器**：
            #   GPU Process Memory(pid_<pid>_...)\Dedicated Usage（单位＝字节）
            # ⇒ ⇒ Linux 那边 nvidia-smi 能报出来 ⇒ ⇒ 两条腿都留着。
            # ⚠️ **单位统一成字节**（nvidia-smi 那条是 MiB ⇒ ⇒ ×1MB 换算）。
            $m = 0L
            try {
                $raw = nvidia-smi --query-compute-apps=pid,used_gpu_memory --format=csv,noheader,nounits 2>$null
                if ($raw) {
                    foreach ($line in $raw) {
                        $parts = $line -split "," | ForEach-Object { $_.Trim() }
                        if ($parts.Count -ge 2 -and [int]$parts[0] -eq $p) { $m += [long]$parts[1] * 1MB }
                    }
                }
            } catch { }
            if ($m -le 0) {
                try {
                    $c = Get-Counter "\GPU Process Memory(*)\Dedicated Usage" -ErrorAction Stop
                    foreach ($s2 in $c.CounterSamples) {
                        if ($s2.InstanceName -like ("pid_" + $p + "_*")) { $m += [long]$s2.CookedValue }
                    }
                } catch { }
            }
            if ($m -gt $pVram) { $pVram = $m }
            # ⚠️⚠️ **快照要写得快**（2026-12-17 真机读数打出来的坑）——
            # Set-Content 每次都要开文件＋写 BOM＋落盘 ⇒ ⇒ 单轮开销几百毫秒
            # ⇒ ⇒ 采样间隔被拉长到远大于设定值 ⇒ ⇒ ⇒ **加载得快的模型**
            # （embedding 档 0.4–2.5 s）**峰值整个漏掉**（实测：批量量出
            # 36 MB，而直连 POST 量出 837 MB ⇒ ⇒ 差 23 倍 ⇒ ⇒ 那是假的）
            # ⇒ ⇒ ⇒ 改用一次系统调用写完 ⇒ ⇒ ⇒ 采样才跟得上加载。
            [System.IO.File]::WriteAllText($snap, (@{ rss=$pRss; vram=$pVram; samples=$n } | ConvertTo-Json -Compress))
            Start-Sleep -Milliseconds $interval
        }
    } -ArgumentList $TargetPid, $Interval, $SnapPath
}

function Stop-Sampler {
    param($Job, [string]$SnapPath, [int]$TargetPid = 0)
    # ⚠️ **先停 job，再读文件** —— job 每次写的是**累计峰值** ⇒ ⇒
    # ⇒ ⇒ 最后一次写就是全程峰值 ⇒ ⇒ 读完再停会漏掉最后几个样本。
    Stop-Job -Job $Job -ErrorAction SilentlyContinue
    Remove-Job -Job $Job -Force -ErrorAction SilentlyContinue
    $peakRss = 0L
    # ⚠️⚠️ **显存必须用 long**（2026-12-17 真机读数打出来的坑）—— 2.7 GB 的
    # 显存峰值**超过 Int32 上限**（2,147,483,647）⇒ ⇒ 用 [int] 装 ⇒ ⇒ 直接报
    # "Cannot convert value to type System.Int32" ⇒ ⇒ 那一条实测整个崩掉
    # ⇒ ⇒ ⇒ 磁盘／内存／显存三样统一 long。
    $peakVram = 0L
    $samples = 0
    if (Test-Path -LiteralPath $SnapPath) {
        $s = Get-Content -LiteralPath $SnapPath -Raw -Encoding UTF8 | ConvertFrom-Json
        $peakRss = [long]$s.rss
        $peakVram = [long]$s.vram
        $samples = [int]$s.samples
    }
    # ⚠️⚠️ **内存峰值直接问进程**（2026-12-17 真机读数打出来的坑）——
    # PeakWorkingSet64 本来就是**进程一生**的高水位 ⇒ ⇒ ⇒ 它是权威值
    # ⇒ ⇒ ⇒ 采样器只是备份 ⇒ ⇒ ⇒ 采样器漏掉的那一拍在这里补回来
    # ⇒ ⇒ ⇒ （实测：采样器被杀得太早 ⇒ ⇒ 量出 36 MB，而真实是 837 MB）
    if ($TargetPid -gt 0) {
        try {
            $proc = Get-Process -Id $TargetPid -ErrorAction Stop
            if ([long]$proc.PeakWorkingSet64 -gt $peakRss) { $peakRss = [long]$proc.PeakWorkingSet64 }
        } catch { }
    }
    Remove-Item -LiteralPath $SnapPath -ErrorAction SilentlyContinue
    return @{ rss = $peakRss; vram = $peakVram; samples = $samples }
}

# ⚠️⚠️ **等采样器真的跑起来**（2026-12-17 真机读数打出来的坑）
#
# Start-Job 要**另起一个 PowerShell 进程** ⇒ ⇒ 起手约 1–2 秒 ⇒ ⇒
# ⇒ ⇒ 而「模型没注册 ⇒ 404」那一档，warmup 0.005 秒就回来了 ⇒ ⇒
# ⇒ ⇒ 采样器的**第一个样本还没落盘** ⇒ ⇒ 读回来的峰值就是 0 ⇒ ⇒
# ⇒ ⇒ **0 会被误读成「这一档不占内存」** ⇒ ⇒ 那是最坏的一种错（假的）。
# ⇒ ⇒ 所以：**先等采样器落第一个样本，再开跑**。
function Wait-SamplerReady {
    param([string]$SnapPath, [int]$TimeoutSec)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        if (Test-Path -LiteralPath $SnapPath) { return $true }
        Start-Sleep -Milliseconds 100
    }
    return $false
}

# ⚠️⚠️ **等采样器在「加载之后」再落几拍**（2026-12-17 真机读数打出来的坑）
#
# 采样器是 200 ms 一轮的后台 job ⇒ ⇒ 它的**最后一拍**未必赶得上「模型加载
# 完」那一瞬 ⇒ ⇒ ⇒ warmup 一返回就 Stop-Job ⇒ ⇒ ⇒ 读回来的峰值是加载
# **之前**的 ⇒ ⇒ ⇒ embedding 那一族（0.4–2.5 s 就加载完）**峰值整个漏掉**
# （实测：批量量出 36 MB，而直连 POST 量出 837 MB ⇒ ⇒ 差 23 倍）
# ⇒ ⇒ ⇒ ⇒ 那就等它再落几拍再收 ⇒ ⇒ ⇒ 显存那一格也同样受益。
function Wait-SamplerTick {
    param([string]$SnapPath, [int]$AfterSamples, [int]$TimeoutSec)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        if (Test-Path -LiteralPath $SnapPath) {
            try {
                $s = Get-Content -LiteralPath $SnapPath -Raw -Encoding UTF8 | ConvertFrom-Json
                if ([int]$s.samples -ge $AfterSamples) { return $true }
            } catch { }
        }
        Start-Sleep -Milliseconds 100
    }
    return $false
}

# ------------------------------------------------------------------ disk
if ($Mode -eq "disk") {
    $results = @()
    if ($ScanAll) {
        if (-not (Test-Path -LiteralPath $ModelRoot)) { throw "模型库根不存在: $ModelRoot" }
        Get-ChildItem -LiteralPath $ModelRoot -Directory | ForEach-Object {
            $eng = $_.Name
            Get-ChildItem -LiteralPath $_.FullName -Directory | ForEach-Object {
                $bytes = Get-ModelDirBytes -Dir $_.FullName
                $results += [ordered]@{
                    engine     = $eng
                    model_id   = $_.Name
                    path       = $_.FullName
                    disk_bytes = $bytes
                    file_count = @(Get-ChildItem -LiteralPath $_.FullName -Recurse -File -Force -ErrorAction SilentlyContinue).Count
                }
            }
        }
    } else {
        if (-not $Engine -or -not $ModelId) { throw "-Mode disk 需要 -Engine 与 -ModelId（或者 -ScanAll）" }
        $dir = Join-Path (Join-Path $ModelRoot $Engine) $ModelId
        $bytes = Get-ModelDirBytes -Dir $dir
        $results += [ordered]@{
            engine     = $Engine
            model_id   = $ModelId
            path       = $dir
            disk_bytes = $bytes
            file_count = @(Get-ChildItem -LiteralPath $dir -Recurse -File -Force -ErrorAction SilentlyContinue).Count
        }
    }
    $json = $results | ConvertTo-Json -Depth 6
    if ($Out) { Write-JsonFile -Path $Out -Json $json }
    $json
    exit 0
}

# ------------------------------------------------------------------ load
if ($Mode -eq "load") {
    if (-not $ServerPid) { throw "-Mode load 需要 -ServerPid（neuron_server 的进程号）" }
    if (-not $Engine -or -not $ModelId) { throw "-Mode load 需要 -Engine 与 -ModelId" }

    $dir  = Join-Path (Join-Path $ModelRoot $Engine) $ModelId
    $disk = Get-ModelDirBytes -Dir $dir
    $snap = Join-Path $env:TEMP "neuron_measure_$ServerPid.json"
    $sampler = Start-Sampler -TargetPid $ServerPid -Interval $SampleIntervalMs -SnapPath $snap
    if (-not (Wait-SamplerReady -SnapPath $snap -TimeoutSec 60)) {
        Write-Warning "采样器 60 秒内没落第一个样本 ⇒ ⇒ 这一档测不出峰值（不许记 0）"
        Stop-Job -Job $sampler -ErrorAction SilentlyContinue
        Remove-Job -Job $sampler -Force -ErrorAction SilentlyContinue
        exit 4
    }

    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $warmupOk = $true
    try {
        if ($WarmupUrl) {
            $body = "{}"
            if ($WarmupBodyFile -and (Test-Path -LiteralPath $WarmupBodyFile)) {
                $body = Get-Content -LiteralPath $WarmupBodyFile -Raw -Encoding UTF8
            }
            $headers = @{}
            if ($env:NEURON_ADMIN_TOKEN) { $headers["X-Admin-Token"] = $env:NEURON_ADMIN_TOKEN }
            # ⚠️ **重试**（2026-12-17 真机读数打出来的坑）—— 服务起来
            # （/health 200）与**模型注册完成**不是同一时刻 ⇒ ⇒ 启动扫描还在跑
            # ⇒ ⇒ 第一个请求会吃到 404 ⇒ ⇒ 一次就判「没加载」会把**能测的
            # 档位**误杀（实测就误杀过一轮）⇒ ⇒ ⇒ 重试几轮再判。
            # ⚠️ **重试不是「放宽纪律」** —— 重试仍不成 ⇒ ⇒ 照样不记 ⇒ ⇒
            # 「没加载」永远是「不记」。
            # ⚠️ **耐心要够**（2026-12-17 实测打出来的坑）—— 服务起来
            # （/health 200）与**模型注册完成**不是同一时刻 ⇒ ⇒ 启动扫描要
            # 扫**整个模型库**（本机 41 个目录，其中一个 27 GB）⇒ ⇒ ⇒ 冷启动
            # 时那一拍要十几秒 ⇒ ⇒ ⇒ 8 轮 × 1.5 s 不够 ⇒ ⇒ ⇒ 给到 30 轮
            # × 2 s（＝ 60 s）。
            $attempt = 0
            $maxAttempts = 30
            while ($true) {
                $attempt++
                try {
                    Invoke-RestMethod -Uri $WarmupUrl -Method Post -Body $body -ContentType "application/json" -Headers $headers -TimeoutSec $TimeoutSec | Out-Null
                    break
                } catch {
                    if ($attempt -ge $maxAttempts) {
                        $warmupOk = $false
                        Write-Warning ("warmup 请求失败（重试 " + $attempt + " 轮仍不成）: " + $_.Exception.Message)
                        break
                    }
                    Start-Sleep -Milliseconds 1500
                }
            }
        }
        # ⚠️⚠️ **给采样器一次「加载之后」的采样**（见 Wait-SamplerTick 的注释）
        # ⇒ ⇒ ⇒ 等它再落两拍再收 ⇒ ⇒ ⇒ 加载快的模型峰值才抓得住。
        $after = 0
        if (Test-Path -LiteralPath $snap) {
            try { $after = [int]((Get-Content -LiteralPath $snap -Raw -Encoding UTF8 | ConvertFrom-Json).samples) } catch { $after = 0 }
        }
        if (-not (Wait-SamplerTick -SnapPath $snap -AfterSamples ($after + 2) -TimeoutSec 60)) {
            Write-Warning "采样器在 60 秒内没再落两拍 ⇒ ⇒ 这一档的峰值可能漏了（内存峰值仍以进程的 PeakWorkingSet64 为准）"
        }
    } finally {
        $sw.Stop()
        $peak = Stop-Sampler -Job $sampler -SnapPath $snap -TargetPid $ServerPid
    }

    # ⚠️⚠️ **没加载成功 ⇒ ⇒ 不记** —— 这一档模型压根没进内存（404／没注册／
    # ⇒ ⇒ 权重没落到位）⇒ ⇒ 这时候记下来的峰值是**服务进程自己的**基线
    # ⇒ ⇒ ⇒ 拿它当「这一档的开销」是**假的** ⇒ ⇒ 宁可这一格空着。
    if (-not $warmupOk) {
        Write-Warning "warmup 没成 ⇒ ⇒ 这一档没有加载 ⇒ ⇒ 不记（记了就是假的）"
        exit 3
    }
    if ($peak.samples -le 0) {
        Write-Warning "采样器一个样本都没抓到 ⇒ ⇒ 不记（不许记 0）"
        exit 4
    }

    $facts = Get-DeviceFacts
    $profile = [ordered]@{
        model_id          = $ModelId
        tier              = $Tier
        backend           = $Backend
        quantization      = if ($Quantization) { $Quantization } else { $null }
        disk_bytes        = $disk
        memory_peak_bytes = $peak.rss
        vram_peak_bytes   = if ($Accel -eq "gpu") { [long]$peak.vram } else { $null }
        measurement       = [ordered]@{
            device_class = $facts.device_class
            device       = $facts.device
            os           = $facts.os
            ram          = $facts.ram
            vram         = $facts.vram
            engine_impl  = $Backend
            quantization = $Quantization
            accel        = $Accel
            measured_at  = (Get-Date -Format "yyyy-MM-dd")
            duration_s   = [math]::Round($sw.Elapsed.TotalSeconds, 3)
            source       = "scripts/measure-model-resources.ps1"
        }
    }
    $json = $profile | ConvertTo-Json -Depth 6
    if ($Out) { Write-JsonFile -Path $Out -Json $json }
    $json
    exit 0
}

# ------------------------------------------------------------------ batch
#
# ⚠️ **每枚模型一个自己的进程**（见文件头那条纪律）⇒ ⇒ 峰值可比。
if (-not $Spec) { throw "-Mode batch 需要 -Spec（规格文件路径）" }
if (-not $ServerExe) { throw "-Mode batch 需要 -ServerExe（neuron_server 的可执行文件）" }

# ⚠️⚠️ **-Encoding UTF8 必须显式给**（2026-12-17 真机读数）—— Windows
# PowerShell 5.1 的 §Get-Content§ 默认按 ANSI（GBK）读 ⇒ ⇒ UTF-8 的中文
# 会被解成乱码 ⇒ ⇒ 而 GBK 的**尾字节可以是 0x5C（反斜杠）** ⇒ ⇒ JSON
# 字符串里凭空多出一个转义符 ⇒ ⇒ §ConvertFrom-Json§ 直接报
# ArgumentException ⇒ ⇒ 读法一改就好。
# ⚠️⚠️ **变量名不许叫 §$spec§**（2026-12-17 真机读数）—— PowerShell 的变量名
# **大小写不敏感** ⇒ ⇒ §$spec§ 与参数 §$Spec§ 是**同一个变量** ⇒ ⇒ 而参数
# 声明成了 [string] ⇒ ⇒ 赋值时整个数组被**强转回字符串**⇒ ⇒
# §foreach ($s in $spec)§ 于是遍历的是**那个字符串的每一个字符**
# ⇒ ⇒ §$s.engine§ 全是空 ⇒ ⇒ 症状是「头一行打印成『测 /  (//)』」。
# ⇒ ⇒ 换个名字（§$rows§）就对了。
$rows = Get-Content -LiteralPath $Spec -Raw -Encoding UTF8 | ConvertFrom-Json
# ⚠️⚠️ **不许叫 $out**（2026-12-17 真机读数打出来的坑）—— PowerShell 的变量名
# **大小写不敏感** ⇒ ⇒ $out 与参数 $Out 是**同一个变量** ⇒ ⇒ 赋值时把
# 参数覆盖成了一个数组 ⇒ ⇒ 落盘时把「整个数组的字符串化」当成了路径 ⇒ ⇒
# 报出来的是 **PathTooLongException**（路径其实是几千个字符的数组字面量）
# ⇒ ⇒ 读起来像「路径太长」，真因是**变量名撞车** ⇒ ⇒ 换个名字（$profiles）就对了。
$profiles = @()

foreach ($s in $rows) {
    Write-Host ("=== 测 " + $s.engine + "/" + $s.model_id + "  (" + $s.backend + "/" + $s.quantization + "/" + $s.accel + ") ===")

    # 每枚模型自己的进程 ⇒ ⇒ 峰值不被上一枚污染。
    $srvEnv = @{}
    if ($s.server_env) {
        foreach ($kv in $s.server_env.PSObject.Properties) { $srvEnv[$kv.Name] = [string]$kv.Value }
    }
    $oldEnv = @{}
    foreach ($k in $srvEnv.Keys) {
        $oldEnv[$k] = [Environment]::GetEnvironmentVariable($k)
        [Environment]::SetEnvironmentVariable($k, $srvEnv[$k])
    }
    # ⚠️⚠️ **每枚模型独占一个空闲端口**（见 Get-FreePort 的注释）—— 端口串档
    # ⇒ ⇒ 采到的进程不是正在服务的那一个 ⇒ ⇒ ⇒ 数字是假的。
    $port = Get-FreePort -Start $ServerPort -Count 200
    $oldPort = [Environment]::GetEnvironmentVariable("NEURON_PORT")
    [Environment]::SetEnvironmentVariable("NEURON_PORT", [string]$port)

    $logPath = Join-Path $env:TEMP ("neuron_measure_srv_" + $s.model_id + ".log")
    $srv = Start-Process -FilePath $ServerExe -PassThru -WindowStyle Hidden -RedirectStandardOutput $logPath -RedirectStandardError ($logPath + ".err")

    try {
        # 等它 READY（起服务要扫模型库，几秒到几十秒）。
        $ready = $false
        $deadline = (Get-Date).AddSeconds($ServerStartupTimeoutSec)
        while ((Get-Date) -lt $deadline) {
            if ($srv.HasExited) { break }
            try {
                # ⚠️ **探针必须打这一条自己起的那个端口**（独占端口那格）——
                # 打旧端口 ⇒ ⇒ 探到的是**别的服务**（或没人）⇒ ⇒ 要么误判
                # 要么永远不就绪 ⇒ ⇒ ⇒ 端口跟着 $port 走。
                $h = Invoke-WebRequest -Uri ("http://127.0.0.1:" + $port + "/health") -UseBasicParsing -TimeoutSec 3
                if ($h.StatusCode -eq 200) { $ready = $true; break }
            } catch { }
            Start-Sleep -Milliseconds 500
        }
        if (-not $ready) {
            Write-Warning ("服务没在 " + $ServerStartupTimeoutSec + "秒内就绪，跳过 " + $s.model_id)
            continue
        }
        # ⚠️ **服务进程必须还活着** —— 它死了就说明端口被**别人**占着 ⇒ ⇒
        # ⇒ 刚才那个 200 是**别人**回的 ⇒ ⇒ ⇒ 这一档不记。
        if ($srv.HasExited) {
            Write-Warning ("服务进程已经退出（端口 " + $port + " 上另有服务在应答）⇒ ⇒ 跳过 " + $s.model_id)
            continue
        }

        $measArgs = @{
            Mode          = "load"
            ModelRoot     = $ModelRoot
            Engine        = $s.engine
            ModelId       = $s.model_id
            ServerPid     = $srv.Id
            Tier          = $Tier
            Backend       = $s.backend
            Quantization  = $s.quantization
            Accel         = $s.accel
            # ⚠️ **加载挂起要快速失败**（2026-12-17 真机读数打出来的坑）——
            # ⚠️ 默认的 900 秒 ⇒ ⇒ 一枚装不下的模型会把**整批**堵住 15 分钟
            # ⚠️ ⇒ ⇒ ⇒ 这里给 180 秒 ⇒ ⇒ ⇒ 挂起 ⇒ ⇒ 快速失败 ⇒ ⇒ ⇒ 下一条。
            TimeoutSec    = 180
        }
        if ($s.warmup_url) {
            # ⚠️ **端口要跟着换** —— warmup 的 URL 里写的是规格文件里的端口 ⇒ ⇒
            # ⇒ 而服务起在**独占端口**上 ⇒ ⇒ ⇒ 这里按实际端口改写。
            $measArgs["WarmupUrl"] = ($s.warmup_url -replace "127\.0\.0\.1:\d+", ("127.0.0.1:" + $port))
            if ($s.warmup_body) {
                $bodyFile = Join-Path $env:TEMP ("neuron_warmup_" + $s.model_id + ".json")
                Set-Content -LiteralPath $bodyFile -Value ($s.warmup_body | ConvertTo-Json -Depth 8 -Compress) -Encoding UTF8
                $measArgs["WarmupBodyFile"] = $bodyFile
            }
        }
        # ⚠️ **子进程的 stderr 落到文件**（2026-12-17 真机读数打出来的坑）——
        # 直接继承的话，子进程的一行错误会在父进程里变成**终止性错误**
        # ⇒ ⇒ 整批实测当场中断（后面几组全测不到）⇒ ⇒ ⇒ 落文件 ⇒ ⇒
        # ⇒ 失败原因照样读得出来。
        $errFile = Join-Path $env:TEMP ("neuron_measure_child_" + $s.model_id + ".err")
        $oldPref = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        $raw = & $PSCommandPath @measArgs 2> $errFile
        $childExit = $LASTEXITCODE
        $ErrorActionPreference = $oldPref
        if ($childExit -ne 0) {
            $why = ""
            if (Test-Path -LiteralPath $errFile) { $why = (Get-Content -LiteralPath $errFile -Raw -Encoding UTF8) }
            Write-Warning ("跳过 " + $s.model_id + "（子进程退出码 " + $childExit + " ⇒ ⇒ 没测到 ⇒ ⇒ 不许记 0）" + $why)
            continue
        }
        # ⚠️⚠️⚠️ **我起的那个服务还活着吗**（2026-12-17 实测打出来的坑）——
        # 它死了 ⇒ ⇒ 说明它**没能绑上那个端口**（上一个服务的端口还在 TIME_WAIT）
        # ⇒ ⇒ 那时 warmup 的 200 是**上一个服务**回的（它把整个模型库都登记了
        # ⇒ ⇒ ⇒ 任何模型都答得上来）⇒ ⇒ ⇒ 而采样器采的是**那个死掉的进程**
        # ⇒ ⇒ ⇒ 数字是**假的**（实测：8 MB 的「峰值」）。
        # ⇒ ⇒ ⇒ 硬判据：**服务进程死了 ⇒ ⇒ 这一档不记**。
        if ($srv.HasExited) {
            Write-Warning ("跳过 " + $s.model_id + "（我起的服务已经死了 ⇒ ⇒ 它没绑上端口 ⇒ ⇒ 刚才那个 200 是**别的服务**回的 ⇒ ⇒ 数字是假的 ⇒ ⇒ 不记）")
            continue
        }
        $profile = ($raw -join [char]10) | ConvertFrom-Json
        $profiles += $profile
        Write-Host ("    disk=" + $profile.disk_bytes + "  rss=" + $profile.memory_peak_bytes + "  vram=" + $profile.vram_peak_bytes + "  t=" + $profile.measurement.duration_s + "s")
    } finally {
        try { if (-not $srv.HasExited) { Stop-Process -Id $srv.Id -Force -ErrorAction SilentlyContinue } } catch { }
        foreach ($k in $srvEnv.Keys) { [Environment]::SetEnvironmentVariable($k, $oldEnv[$k]) }
        [Environment]::SetEnvironmentVariable("NEURON_PORT", $oldPort)
    }
}

$json = $profiles | ConvertTo-Json -Depth 8
if ($Out) { Write-JsonFile -Path $Out -Json $json }
$json
