# =====================================================================
# 下载链实跑探针（空间判据 ＋ 真下载 ＋ 落盘摘要 ＋ 失败原因分类）
# =====================================================================
#
# ⚠️ **为什么要有这个脚本**（2026-12-17）—— 契约文档说「下载前查目标卷的
# 可用空间，不够就拒绝并报三个数」⇒ ⇒ 那这句话**有没有兑现**，只能靠
# **真起一次服务、真发一次请求**来看 ⇒ ⇒ ⇒ 这个脚本就是把那条链**逐格**
# 跑一遍：
#
#   ❶ 空间不足 ⇒ HTTP 400（正文里要有「需要多少／现在多少／缺多少」）；
#   ❷ 空间充足 ⇒ HTTP 202（回包带 space_precheck：够／需要多少／哪个卷）；
#   ❸ 真下载 ⇒ 终态（字节数／耗时／用了哪个源）＋ **落盘清单逐份 sha256**
#      ＋ **本地实算 sha256 对读**（两份要逐字一致）；
#   ❹ 下完能不能服务 ⇒ POST /v1/chat/completions 出答案。
#
# 用法（Windows）：
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/probe-model-download.ps1 <neuron_server.exe> [输出 json]
#
# ⚠️ **它会真的下载**（默认 qwen3-0.6b，约 1.5 GB，落在 %TEMP% 下，
# ⇒ ⇒ ⇒ 跑完自己删掉）⇒ ⇒ ⇒ 别在别人的机器上随手跑。
# ===== 最终二进制上的下载链实跑（空间不足正文 ＋ 真下载 ＋ 摘要清单）=====
$ErrorActionPreference = "Stop"
$Exe = $args[0]
$Out = $args[1]
$Ref = "modelscope:Qwen/Qwen3-0.6B"
$Id = "qwen3-0.6b"
$port = 18980
$env:NEURON_PORT = [string]$port

$small = Get-CimInstance Win32_Volume | Where-Object { $_.DriveLetter -eq $null -and $_.Capacity -gt 0 } | Sort-Object FreeSpace | Select-Object -First 1
$root = Join-Path $env:TEMP ("neuron-finalprobe-" + (Get-Date -Format "yyyyMMdd-HHmmss"))
New-Item -ItemType Directory -Path $root -Force | Out-Null
$env:NEURON_MODELS_DIR = $root
$res = [ordered]@{ models_root = $root; port = $port; small_volume = $small.DeviceID; small_free_bytes = [long]$small.FreeSpace }
$log = Join-Path $env:TEMP "neuron_final_probe.log"
$srv = Start-Process -FilePath $Exe -PassThru -WindowStyle Hidden -RedirectStandardOutput $log -RedirectStandardError ($log + ".err")
try {
  $deadline = (Get-Date).AddSeconds(180)
  while ((Get-Date) -lt $deadline) {
    if ($srv.HasExited) { break }
    try { $h = Invoke-WebRequest -Uri ("http://127.0.0.1:" + $port + "/health") -UseBasicParsing -TimeoutSec 3; if ($h.StatusCode -eq 200) { break } } catch { }
    Start-Sleep -Milliseconds 500
  }
  $base = "http://127.0.0.1:" + $port

  # ---- ❶ 空间不足：400 的正文（三个数）用 curl 逐字抓 ----
  $payload = (@{ reference = $Ref; engine = "llm"; id = $Id; target_dir = $small.DeviceID } | ConvertTo-Json -Compress)
  $pf = Join-Path $env:TEMP "neuron_final_payload.json"
  [System.IO.File]::WriteAllText($pf, $payload, (New-Object System.Text.UTF8Encoding($false)))
  $raw = & curl.exe -s -i -X POST ($base + "/v1/models/pull") -H "Content-Type: application/json" --data-binary ("@" + $pf) 2>&1
  $rawText = ($raw -join [char]10)
  $parts = $rawText -split ([char]10 + [char]10), 2
  $res.insufficient_status = $parts[0]
  $res.insufficient_body = if ($parts.Count -gt 1) { $parts[1] } else { "" }
  Write-Host ("❶ 空间不足 ⇒ " + ($parts[0] -replace "[\r\n]+", " "))
  Write-Host ("   " + $res.insufficient_body)

  # ---- ❷ 真下载（魔搭）→ 终态 → 落盘清单 → 本地 sha256 对读 ----
  $body = @{ reference = $Ref; engine = "llm"; id = $Id; target_dir = $root } | ConvertTo-Json
  $r = Invoke-RestMethod -Uri ($base + "/v1/models/pull") -Method Post -Body $body -ContentType "application/json" -TimeoutSec 60
  $job = $r.job_id
  $res.job_id = $job
  $res.space_precheck = $r.space_precheck
  $res.candidates = $r.source_candidates
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  $final = $null
  $samples = @()
  while ($true) {
    $st = Invoke-RestMethod -Uri ($base + "/v1/models/pull/" + $job) -Method Get
    $samples += [ordered]@{ t_s = [math]::Round($sw.Elapsed.TotalSeconds,2); status = $st.status; bytes = $st.bytes_downloaded; total = $st.total_bytes; pct = $st.percent; speed = $st.speed_bps; file = $st.current_file; free = $st.space.free_bytes }
    if ($st.terminal) { $final = $st; break }
    if ($sw.Elapsed.TotalSeconds -gt 1800) { break }
    Start-Sleep -Seconds 2
  }
  $res.duration_s = [math]::Round($sw.Elapsed.TotalSeconds,3)
  $res.status = $final.status
  $res.source_used = $final.source_used
  $res.failure_kind = $final.failure_kind
  $res.error = $final.error
  $res.bytes_downloaded = $final.bytes_downloaded
  $res.total_bytes = $final.total_bytes
  $res.server_files = $final.files
  $res.samples = $samples
  Write-Host ("❷ 真下载 ⇒ status=" + $final.status + "  source_used=" + $final.source_used + "  bytes=" + $final.bytes_downloaded + "/" + $final.total_bytes + "  t=" + $res.duration_s + "s")
  Write-Host ("   落盘清单 " + @($final.files).Count + " 条:")
  foreach ($f in @($final.files)) { Write-Host ("     " + $f.path + "  bytes=" + $f.bytes + "  sha256=" + $f.sha256 + "  verified=" + $f.verified) }

  $dir = Join-Path (Join-Path $root "llm") $Id
  $local = @()
  if (Test-Path -LiteralPath $dir) {
    foreach ($f in Get-ChildItem -LiteralPath $dir -File) {
      $local += [ordered]@{ name = $f.Name; size = $f.Length; sha256 = (Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLower() }
    }
  }
  $res.local_files = $local
  $res.sha_match = @()
  foreach ($sf in @($final.files)) {
    $lf = $local | Where-Object { $_.name -eq $sf.path } | Select-Object -First 1
    $res.sha_match += [ordered]@{ path = $sf.path; server = $sf.sha256; local = $(if ($lf) { $lf.sha256 } else { $null }); same = $(if ($lf -and $sf.sha256) { ($lf.sha256 -eq $sf.sha256) } else { $null }) }
  }
  Write-Host ("   本地实算 vs 服务端: " + (($res.sha_match | ForEach-Object { $_.path + "=" + $_.same }) -join ", "))

  # ---- ❸ 空间充足那一格：预判（够）＋ 目标路径 ----
  $res.sufficient_precheck = $r.space_precheck
  Write-Host ("❸ 空间预判: verdict=" + $r.space_precheck.verdict + "  need=" + $r.space_precheck.required_bytes + "  free=" + $r.space_precheck.free_bytes_at_check + "  vol=" + $r.space_precheck.volume + "  target=" + $r.target_path)

  # ---- ❹ 下载完能不能服务 ----
  try {
    $cb = @{ model = $Id; messages = @(@{ role = "user"; content = "只回复两个字：你好" }); max_tokens = 8 } | ConvertTo-Json -Depth 6
    $c = Invoke-RestMethod -Uri ($base + "/v1/chat/completions") -Method Post -Body $cb -ContentType "application/json" -TimeoutSec 300
    $res.chat_status = 200
    $res.chat_text = $c.choices[0].message.content
    Write-Host ("❹ 说了一句: " + ($res.chat_text -replace "[\r\n]+", " "))
  } catch {
    $res.chat_status = "error"; $res.chat_error = $_.Exception.Message
    Write-Host ("❹ 说不了: " + $_.Exception.Message)
  }
} finally {
  try { if (-not $srv.HasExited) { Stop-Process -Id $srv.Id -Force -ErrorAction SilentlyContinue } } catch { }
  $json = $res | ConvertTo-Json -Depth 12
  $full = if ([System.IO.Path]::IsPathRooted($Out)) { $Out } else { Join-Path (Split-Path -Parent $PSScriptRoot) $Out }
  [System.IO.File]::WriteAllText($full, $json, (New-Object System.Text.UTF8Encoding($false)))
  Write-Host ("写出: " + $full)
  try { if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue } } catch { }
}
