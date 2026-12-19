$data = (ConvertFrom-Json -InputObject $env:AINEO_STEP).data
$s = $data.link
$folders = if ($s.public) { 'CommonDesktopDirectory','CommonPrograms' } else { 'DesktopDirectory','Programs' }
$allowed = $false
foreach ($folder in $folders) {
    $dir = [Environment]::GetFolderPath($folder)
    if ($dir -and $s.path.StartsWith($dir + '\',[StringComparison]::OrdinalIgnoreCase)) { $allowed = $true }
}
if (!$allowed -or [IO.Path]::GetExtension($s.path) -ne '.lnk') { throw "快捷方式路径越界 $($s.path)" }
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($s.path)
if ($link.TargetPath -ne $data.previous -or $link.Arguments -cne $s.args) { throw "快捷方式目标或参数已改变 $($s.path)" }
$link.TargetPath = $s.target
$link.WorkingDirectory = $s.workdir
$link.Save()
