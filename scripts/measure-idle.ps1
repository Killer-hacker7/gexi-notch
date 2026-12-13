param(
    [string]$ExePath = "c:\gexi\src-tauri\target\release\gexi.exe",
    [int]$WarmupSeconds = 8,
    [int]$SampleSeconds = 10
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $ExePath)) {
    Write-Error "Release binary not found at $ExePath. Run 'npm run tauri build' first."
    exit 1
}

Add-Type -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

public static class ProcTree {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Auto)]
    private struct PROCESSENTRY32 {
        public uint dwSize;
        public uint cntUsage;
        public uint th32ProcessID;
        public IntPtr th32DefaultHeapID;
        public uint th32ModuleID;
        public uint cntThreads;
        public uint th32ParentProcessID;
        public int pcPriClassBase;
        public uint dwFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)]
        public string szExeFile;
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern IntPtr CreateToolhelp32Snapshot(uint dwFlags, uint th32ProcessID);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Auto)]
    private static extern bool Process32First(IntPtr hSnapshot, ref PROCESSENTRY32 lppe);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Auto)]
    private static extern bool Process32Next(IntPtr hSnapshot, ref PROCESSENTRY32 lppe);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool CloseHandle(IntPtr hObject);

    public static HashSet<int> GetTree(int rootPid) {
        var pairs = new List<KeyValuePair<int, int>>();
        IntPtr snap = CreateToolhelp32Snapshot(0x00000002, 0);
        if (snap != IntPtr.Zero && snap != new IntPtr(-1)) {
            try {
                var entry = new PROCESSENTRY32 { dwSize = (uint)Marshal.SizeOf(typeof(PROCESSENTRY32)) };
                if (Process32First(snap, ref entry)) {
                    do {
                        pairs.Add(new KeyValuePair<int, int>((int)entry.th32ProcessID, (int)entry.th32ParentProcessID));
                    } while (Process32Next(snap, ref entry));
                }
            } finally {
                CloseHandle(snap);
            }
        }

        var ids = new HashSet<int> { rootPid };
        bool added = true;
        while (added) {
            added = false;
            foreach (var kv in pairs) {
                if (ids.Contains(kv.Value) && !ids.Contains(kv.Key)) {
                    ids.Add(kv.Key);
                    added = true;
                }
            }
        }
        return ids;
    }
}
"@

# Clean up any leftover gexi instance from an interrupted run
Get-Process -Name "gexi" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

Write-Host "Starting $ExePath ..."
$proc = Start-Process -FilePath $ExePath -PassThru
try {
    Write-Host "Waiting ${WarmupSeconds}s for idle stabilization..."
    Start-Sleep -Seconds $WarmupSeconds

    $treeIds = [ProcTree]::GetTree($proc.Id)
    $startProcs = Get-Process | Where-Object { $treeIds.Contains($_.Id) }
    $cpuStart = @{}
    foreach ($p in $startProcs) {
        $cpuStart[$p.Id] = $p.TotalProcessorTime.TotalSeconds
    }

    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $SampleSeconds
    $sw.Stop()
    $elapsed = $sw.Elapsed.TotalSeconds

    $treeIds = [ProcTree]::GetTree($proc.Id)
    $endProcs = Get-Process | Where-Object { $treeIds.Contains($_.Id) }

    $cpuDelta = 0.0
    $totalPrivateBytes = 0L
    $totalThreads = 0
    $totalHandles = 0

    Write-Host ""
    Write-Host "Process breakdown:"
    foreach ($p in $endProcs) {
        $prevCpu = if ($cpuStart.ContainsKey($p.Id)) { $cpuStart[$p.Id] } else { 0.0 }
        $delta = [Math]::Max(0.0, $p.TotalProcessorTime.TotalSeconds - $prevCpu)
        $cpuDelta += $delta
        $privMb = [Math]::Round($p.PrivateMemorySize64 / 1MB, 2)
        $totalPrivateBytes += $p.PrivateMemorySize64
        $totalThreads += $p.Threads.Count
        $totalHandles += $p.HandleCount
        Write-Host ("  {0,-20} PID={1,-7} Private={2,8} MB  Threads={3,3}  Handles={4,4}" -f $p.ProcessName, $p.Id, $privMb, $p.Threads.Count, $p.HandleCount)
    }

    $cpuPercent = [Math]::Round(($cpuDelta / ($elapsed * [Environment]::ProcessorCount)) * 100.0, 3)
    $totalPrivateMb = [Math]::Round($totalPrivateBytes / 1MB, 2)

    Write-Host ""
    Write-Host "=== Idle Summary (${SampleSeconds}s window) ==="
    Write-Host "Processes:      $($endProcs.Count)"
    Write-Host "Idle CPU:       $cpuPercent % (target: < 0.5 %)"
    Write-Host "Private Memory: $totalPrivateMb MB (target: < 200 MB)"
    Write-Host "Total Threads:  $totalThreads"
    Write-Host "Total Handles:  $totalHandles"
}
finally {
    if ($proc -and -not $proc.HasExited) {
        $treeIds = [ProcTree]::GetTree($proc.Id)
        foreach ($id in $treeIds) {
            Stop-Process -Id $id -Force -ErrorAction SilentlyContinue
        }
    }
}
