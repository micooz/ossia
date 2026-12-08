param(
    [switch]$FunctionsOnly,
    [string]$Executable
)

$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class OssiaCommandLine {
    [DllImport("shell32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern IntPtr CommandLineToArgvW(string commandLine, out int count);
    [DllImport("kernel32.dll")]
    public static extern IntPtr LocalFree(IntPtr memory);
}
'@

function Test-McpCommand([string]$CommandLine) {
    if (-not $CommandLine) { return $false }
    $count = 0
    $argv = [OssiaCommandLine]::CommandLineToArgvW($CommandLine, [ref]$count)
    if ($argv -eq [IntPtr]::Zero) { throw 'Cannot parse process command line' }
    try {
        for ($i = 1; $i -lt $count; $i++) {
            $arg = [Runtime.InteropServices.Marshal]::PtrToStringUni([Runtime.InteropServices.Marshal]::ReadIntPtr($argv, $i * [IntPtr]::Size))
            if ($arg -eq 'mcp') { return $true }
            if ($arg -eq '--no-main-window') { continue }
            if ($arg -match '^--(home|port|engine-root|static-dir|docs-root|dev-origin|listen|public-url|startup-log|parent-pid)=') { continue }
            if ($arg -match '^--(home|port|engine-root|static-dir|docs-root|dev-origin|listen|public-url|startup-log|parent-pid)$') { $i++; continue }
            return $false
        }
        return $false
    } finally {
        [void][OssiaCommandLine]::LocalFree($argv)
    }
}

if ($FunctionsOnly) { return }
if (-not $Executable) { throw 'Missing target executable' }
$target = [IO.Path]::GetFullPath($Executable)
foreach ($item in Get-CimInstance Win32_Process -Filter "Name = 'ossia-desktop.exe'") {
    if ($item.ExecutablePath -and [string]::Equals([IO.Path]::GetFullPath($item.ExecutablePath), $target, [StringComparison]::OrdinalIgnoreCase) -and (Test-McpCommand $item.CommandLine)) {
        Write-Host "[desktop] stopping MCP process $($item.ProcessId) before rebuilding"
        $process = Get-Process -Id $item.ProcessId -ErrorAction SilentlyContinue
        if ($process) {
            Stop-Process -InputObject $process -Force -ErrorAction Stop
            if (-not $process.WaitForExit(10000)) { throw "MCP process $($item.ProcessId) did not exit" }
        }
    }
}
