$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$root = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Control Panel\NotifyIconSettings')
if ($null -eq $root) { 'null'; return }

$icons = @(foreach ($key in $root.GetSubKeyNames()) {
    if ($key -notmatch '^[0-9]+$') { continue }
    $item = $root.OpenSubKey($key)
    if ($null -eq $item) { continue }
    try {
        $exe = $item.GetValue('ExecutablePath')
        if (!$exe) { continue }
        $value = $item.GetValue('IsPromoted')
        if ($null -ne $value -and $value -isnot [int]) { continue }
        [pscustomobject]@{ key = $key; exe = $exe; promoted = $value }
    } finally {
        $item.Dispose()
    }
})
ConvertTo-Json -Compress -InputObject $icons
