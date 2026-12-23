<#
.SYNOPSIS
  Mengukur RAM dan CPU Ikhova Notch, termasuk proses WebView2 miliknya.

.DESCRIPTION
  Angka "Private WS" sama dengan kolom Memory di Task Manager.
  Jalankan setelah Ikhova Notch diam minimal 10 menit untuk angka "RAM saat diam".
  Target PRD: < 60 MB (batas 80 MB), CPU diam < 0,5%.

.EXAMPLE
  .\scripts\measure-ram.ps1
  .\scripts\measure-ram.ps1 -Samples 10 -IntervalSec 30
#>
param(
  [string]$ProcessName = 'ikhova-notch',
  [int]$Samples = 1,
  [int]$IntervalSec = 5
)

function Get-ProcessTree([int]$RootId) {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
  $ids = [System.Collections.Generic.List[int]]::new()
  $ids.Add($RootId)
  $i = 0
  while ($i -lt $ids.Count) {
    $parent = $ids[$i]
    foreach ($p in $all) {
      if ($p.ParentProcessId -eq $parent -and -not $ids.Contains([int]$p.ProcessId)) { $ids.Add([int]$p.ProcessId) }
    }
    $i++
  }
  return $ids
}

$root = Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $root) {
  Write-Error "Proses '$ProcessName' tidak berjalan. Jalankan Ikhova Notch dulu."
  exit 1
}

$cores = [Environment]::ProcessorCount
for ($n = 1; $n -le $Samples; $n++) {
  $ids = Get-ProcessTree $root.Id
  $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process |
    Where-Object { $ids -contains [int]$_.IDProcess }

  $rows = $perf | ForEach-Object {
    [pscustomobject]@{
      PID          = $_.IDProcess
      Proses       = $_.Name
      'Private WS' = '{0:N1} MB' -f ($_.WorkingSetPrivate / 1MB)
      'CPU %'      = '{0:N2}' -f ($_.PercentProcessorTime / $cores)
    }
  }
  $totalMb = ($perf | Measure-Object -Property WorkingSetPrivate -Sum).Sum / 1MB
  $totalCpu = ($perf | Measure-Object -Property PercentProcessorTime -Sum).Sum / $cores

  Write-Host ("`nSampel {0}/{1}  {2:HH:mm:ss}" -f $n, $Samples, (Get-Date))
  $rows | Format-Table -AutoSize | Out-String | Write-Host
  $verdict = if ($totalMb -lt 60) { 'LOLOS target (< 60 MB)' } elseif ($totalMb -lt 80) { 'di atas target, masih di bawah batas 80 MB' } else { 'MELEBIHI batas 80 MB' }
  Write-Host ("Total: {0:N1} MB, CPU {1:N2}%  ->  {2}" -f $totalMb, $totalCpu, $verdict)

  if ($n -lt $Samples) { Start-Sleep -Seconds $IntervalSec }
}
