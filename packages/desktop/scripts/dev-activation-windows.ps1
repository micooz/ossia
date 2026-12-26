# This process owns the registration while dev.mjs holds its stdin open.
# EOF also handles the launcher being terminated without an exit callback.
$ErrorActionPreference = 'Stop'
$command = $env:OSSIA_DEV_OPEN_COMMAND
$base = $env:OSSIA_DEV_CLASSES
$scheme = 'ossia-dev'
$marker = 'OssiaDevHandlerV1'
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$mutex = [Threading.Mutex]::new($false, "Global\OssiaDev-$sid-$($base.Replace('\', '-'))")
$owned = $false
$registered = $false

function Read-Command($key) {
    $open = $key.OpenSubKey('shell\open\command')
    if ($null -eq $open) { return $null }
    try { return $open.GetValue('') } finally { $open.Dispose() }
}

try {
    try { $owned = $mutex.WaitOne(0) }
    catch [Threading.AbandonedMutexException] { $owned = $true }
    if (!$owned) { throw 'Another dev:desktop owns ossia-dev links.' }

    $classes = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($base)
    $key = $classes.OpenSubKey($scheme, $true)
    if ($null -ne $key) {
        # With the mutex held, a matching entry can only be a stale helper.
        $previous = $key.GetValue($marker)
        $actual = Read-Command $key
        if (!$previous -or ($null -ne $actual -and $actual -cne $previous)) {
            throw 'An existing ossia-dev handler was left unchanged.'
        }
    } else {
        $key = $classes.CreateSubKey($scheme)
    }
    $key.SetValue($marker, $command)
    $registered = $true
    $key.SetValue('', 'URL:Ossia Dev')
    $key.SetValue('URL Protocol', '')
    $open = $key.CreateSubKey('shell\open\command')
    try { $open.SetValue('', $command) } finally { $open.Dispose() }
    [Console]::WriteLine('Ossia Dev registered ossia-dev://')
    [void][Console]::In.ReadToEnd()
} finally {
    if ($registered -and $key.GetValue($marker) -ceq $command) {
        $actual = Read-Command $key
        if ($null -eq $actual -or $actual -ceq $command) {
            $classes.DeleteSubKeyTree($scheme, $false)
        }
    }
    if ($key) { $key.Dispose() }
    if ($classes) { $classes.Dispose() }
    if ($owned) { $mutex.ReleaseMutex() }
    $mutex.Dispose()
}
