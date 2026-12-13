# 运行时契约三件的**真机探针**（2026-12-13）。
#
# 用法（在 neuron 仓根目录）：
#   scripts\probe-runtime-contract.ps1 -ModelPath C:\...\models\llm\qwen3-0.6b\hf-bf16
#
# 它做四件事，并把**读数**逐条打出来：
#   (1) 真起服务、真发请求 => 打 /v1/readiness（三层就绪读数）；
#   (2) **冷**请求 => 量显存/内存 => 再发**二次**请求 => 看**命中复用**没有；
#   (3) POST /v1/runtime/release => 量**释放前后**的显存差；
#   (4) POST /v1/jobs => 轮询 => 取结果 => 再验幂等（异步作业契约）。
#
# ⚠️ 显存读数有**两路**：一路是 neuron **进程内**的 CUDA driver 口径
#    （/v1/runtime/residency => memory.vram_used_bytes），一路是**外部**
#    nvidia-smi（第三方视角，用来对账）=> ⇒ 两路都打出来，别只信一路。

param(
    [string]$Port = '18083',
    [string]$Model = 'qwen3-0.6b',
    [string]$ModelPath = $env:NEURON_LLM_MODEL_PATH,
    [string]$Prompt = 'Reply with exactly one short sentence about memory release.',
    [string]$ServerDir = '.',
    [int]$MaxTokens = 24
)

$ErrorActionPreference = 'Stop'

function Say([string]$msg) { Write-Host $msg }

function VramMiB {
    $line = & nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits -i 0
    if ($null -eq $line) { return $null }
    return [int](($line | Select-Object -First 1).Trim())
}

function Get-Json([string]$uri) {
    try { return Invoke-RestMethod -Uri ('http://127.0.0.1:{0}{1}' -f $Port, $uri) -TimeoutSec 30 }
    catch { return $null }
}

# 非 2xx 也要把**正文**取回来：PS7 的 -SkipHttpErrorCheck 不抛异常，
# 409「作业还没成功」这类口径必须能看到服务端原话，不能只看到一个 null。
function Get-JsonRaw([string]$uri) {
    $code = 0
    try {
        $body = Invoke-RestMethod -Uri ('http://127.0.0.1:{0}{1}' -f $Port, $uri) -TimeoutSec 30 -SkipHttpErrorCheck -StatusCodeVariable 'code'
        return @{ status = $code; body = $body }
    }
    catch { return @{ status = -1; body = $null } }
}

function Post-JsonRaw([string]$uri, $body) {
    $code = 0
    $json = $body | ConvertTo-Json -Depth 12 -Compress
    try {
        $resp = Invoke-RestMethod -Method Post -Uri ('http://127.0.0.1:{0}{1}' -f $Port, $uri) -ContentType 'application/json' -Body $json -TimeoutSec 600 -SkipHttpErrorCheck -StatusCodeVariable 'code'
        return @{ status = $code; body = $resp }
    }
    catch { return @{ status = -1; body = $null } }
}

function Post-Json([string]$uri, $body) {
    $json = $body | ConvertTo-Json -Depth 12 -Compress
    try {
        return Invoke-RestMethod -Method Post -Uri ('http://127.0.0.1:{0}{1}' -f $Port, $uri) -ContentType 'application/json' -Body $json -TimeoutSec 600
    }
    catch { return $null }
}

if ([string]::IsNullOrWhiteSpace($ModelPath)) {
    Say '[probe] FAILED: -ModelPath is required (a dir with config.json + tokenizer.json + *.safetensors)'
    exit 2
}

# ---- 起服务 --------------------------------------------------------------
Set-Location $ServerDir
$log = Join-Path $env:TEMP ('neuron-runtime-contract-{0}.log' -f $Port)
Say ('[probe] server log => {0}' -f $log)

$env:NEURON_LLM_RUNTIME = 'candle'
$env:NEURON_LLM_MODEL_PATH = $ModelPath
$env:NEURON_DEVICE = 'nvidia'
$env:NEURON_PORT = $Port
$env:NEURON_HOST = '127.0.0.1'

# ⚠️ **CUDA 档必须走 scripts\cuda-build.bat** —— nvcc 需要 MSVC 的 cl.exe 在 PATH 上
#    （裸跑 cargo 会死在 "nvcc fatal : Cannot find compiler 'cl.exe'"）。
$cmd = 'scripts\cuda-build.bat cargo run --release --example neuron_server --features candle,cuda'
$proc = Start-Process -FilePath 'cmd.exe' -ArgumentList @('/c', $cmd) -RedirectStandardOutput $log -RedirectStandardError ($log + '.err') -PassThru -NoNewWindow

Say ('[probe] waiting for the server (pid {0})...' -f $proc.Id)
$isReady = $false
for ($i = 0; $i -lt 900; $i++) {
    Start-Sleep -Seconds 2
    if (Test-Path $log) {
        if (Select-String -Path $log -Pattern 'NEURON_SERVER_READY' -Quiet) { $isReady = $true; break }
    }
    if ($proc.HasExited) { break }
}
if (-not $isReady) {
    Say '[probe] FAILED: the server did not report ready'
    Say (Get-Content ($log + '.err') -Tail 40 | Out-String)
    try { $proc | Stop-Process -Force } catch { }
    exit 2
}
Say '[probe] server is up'

try {
    # ---- (1) 就绪三层 -----------------------------------------------------
    $readiness = Get-Json '/v1/readiness'
    Say ('[readiness] {0}' -f ($readiness | ConvertTo-Json -Depth 8 -Compress))

    $vram0 = VramMiB
    Say ('[vram] before any request: {0} MiB' -f $vram0)

    # ---- (2) 冷请求 + 二次请求（复用命中）----------------------------------
    $cold = [System.Diagnostics.Stopwatch]::StartNew()
    $r1 = Post-Json '/v1/chat/completions' @{ model = $Model; messages = @(@{ role = 'user'; content = $Prompt }); max_tokens = $MaxTokens; stream = $false }
    $cold.Stop()
    $vram1 = VramMiB
    Say ('[cold] elapsed_ms={0} vram_mib={1} text={2}' -f $cold.ElapsedMilliseconds, $vram1, $r1.choices[0].message.content)

    $warm = [System.Diagnostics.Stopwatch]::StartNew()
    $r2 = Post-Json '/v1/chat/completions' @{ model = $Model; messages = @(@{ role = 'user'; content = $Prompt }); max_tokens = $MaxTokens; stream = $false }
    $warm.Stop()
    $vram2 = VramMiB
    Say ('[warm] elapsed_ms={0} vram_mib={1} text={2}' -f $warm.ElapsedMilliseconds, $vram2, $r2.choices[0].message.content)

    $ledger = Get-Json '/v1/runtime/residency'
    Say ('[ledger] {0}' -f ($ledger | ConvertTo-Json -Depth 8 -Compress))

    # ---- (3) 主动释放 -----------------------------------------------------
    $vram3 = VramMiB
    $report = Post-Json '/v1/runtime/release' @{ slot = 'llm'; model = $Model }
    $vram4 = VramMiB
    Say ('[release] nvidia_smi_before={0} nvidia_smi_after={1}' -f $vram3, $vram4)
    Say ('[release] report={0}' -f ($report | ConvertTo-Json -Depth 8 -Compress))

    # ---- (4) 释放之后再发一次（应当是**冷**的：没有复用）-------------------
    $after = [System.Diagnostics.Stopwatch]::StartNew()
    $r3 = Post-Json '/v1/chat/completions' @{ model = $Model; messages = @(@{ role = 'user'; content = $Prompt }); max_tokens = $MaxTokens; stream = $false }
    $after.Stop()
    $vram5 = VramMiB
    Say ('[after-release] elapsed_ms={0} vram_mib={1}' -f $after.ElapsedMilliseconds, $vram5)

    $ledger2 = Get-Json '/v1/runtime/residency'
    Say ('[ledger-after] {0}' -f ($ledger2 | ConvertTo-Json -Depth 8 -Compress))

    # ---- (5) 异步作业契约 -------------------------------------------------
    $jobRaw = Post-JsonRaw '/v1/jobs' @{ kind = 'image'; request = @{ model = 'moss-image'; prompt = 'a red square' }; idempotency_key = 'probe-key-1' }
    Say ('[job-submit] status={0}' -f $jobRaw.status)
    $job = $jobRaw.body
    if ($null -ne $job) {
        $id = $job.job.id
        Say ('[job] submitted id={0} created={1}' -f $id, $job.created)
        for ($i = 0; $i -lt 120; $i++) {
            Start-Sleep -Milliseconds 500
            $st = Get-Json ('/v1/jobs/{0}' -f $id)
            if ($null -eq $st) { break }
            $s = $st.job.state
            if ($s -in @('succeeded', 'failed', 'cancelled', 'timed_out')) {
                Say ('[job] state={0}' -f $s)
                break
            }
        }
        $res = Get-JsonRaw ('/v1/jobs/{0}/result' -f $id)
        Say ('[job-result] status={0} body={1}' -f $res.status, ($res.body | ConvertTo-Json -Depth 6 -Compress))
        $job2Raw = Post-JsonRaw '/v1/jobs' @{ kind = 'image'; request = @{ model = 'moss-image'; prompt = 'a red square' }; idempotency_key = 'probe-key-1' }
        Say ('[job-idem] status={0} body={1}' -f $job2Raw.status, ($job2Raw.body | ConvertTo-Json -Depth 4 -Compress))
    }
}
finally {
    # ⚠️ cmd.exe 只是包装器：真正的服务是它拉起的 neuron_server.exe。
    #    只杀包装器会把服务留在后台占着端口（下一趟就 bind 10048 失败）
    #    ⇒ 从日志里的 READY 行读出真实 pid，一起收掉。
    try { $proc | Stop-Process -Force } catch { }
    try {
        $ready = Select-String -Path $log -Pattern 'NEURON_SERVER_READY.*pid=(\d+)' | Select-Object -First 1
        if ($ready) {
            $serverPid = [int]$ready.Matches[0].Groups[1].Value
            Stop-Process -Id $serverPid -Force -ErrorAction SilentlyContinue
            Say ('[probe] stopped the server pid {0}' -f $serverPid)
        }
    } catch { }
    Say '[probe] server stopped'
}
