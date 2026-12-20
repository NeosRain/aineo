# PowerShell 5.1。使用 Task Scheduler 和注册表的类型化接口，不依赖系统语言。
$from = $env:AINEO_FROM
$prefix = $from + '\'
function Inside([string]$p) {
    if (!$p) { return $false }
    $p = [Environment]::ExpandEnvironmentVariables($p.Trim('"')).Replace('/', '\')
    return $p.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) -and
        [IO.Path]::GetFullPath($p).StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)
}
function Installed {
    foreach ($root in @('HKLM:\SOFTWARE', 'HKLM:\SOFTWARE\WOW6432Node', 'HKCU:\SOFTWARE')) {
        $key = "$root\Microsoft\Windows\CurrentVersion\Uninstall"
        if (!(Test-Path -LiteralPath $key)) { continue }
        foreach ($entry in Get-ChildItem -LiteralPath $key) {
            $dir = ([string]$entry.GetValue('InstallLocation')).Trim().Trim('"').Replace('/', '\').TrimEnd('\')
            $cmd = ([string]$entry.GetValue('UninstallString')).TrimStart().TrimStart('"').Replace('/', '\')
            if ($dir -eq $from -or $dir.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) -or
                $cmd.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) { return $true }
        }
    }
    return $false
}
$result = @{ installed = Installed; shortcuts = @(); tasks = @(); run_keys = @() }
if (!$result.installed) {
    $shell = New-Object -ComObject WScript.Shell
    function Links($dir, $public) {
        foreach ($f in Get-ChildItem -LiteralPath $dir) {
            if ($f.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
            if ($f.PSIsContainer) { Links $f.FullName $public }
            elseif ($f.Extension -eq '.lnk') {
                $link = $shell.CreateShortcut($f.FullName)
                if (Inside $link.TargetPath) {
                    $result.shortcuts += @{
                        path=$f.FullName; target=$from + $link.TargetPath.Substring($from.Length)
                        workdir=[string]$link.WorkingDirectory; args=[string]$link.Arguments; public=$public
                    }
                }
            }
        }
    }
    foreach ($folder in 'DesktopDirectory','CommonDesktopDirectory','Programs','CommonPrograms') {
        $dir = [Environment]::GetFolderPath($folder)
        if ($dir -and (Test-Path -LiteralPath $dir)) { Links $dir ($folder.StartsWith('Common')) }
    }
    $service = New-Object -ComObject Schedule.Service
    $service.Connect()
    function Tasks($dir) {
        foreach ($task in $dir.GetTasks(1)) {
            $actions = $task.Definition.Actions
            foreach ($action in $actions) {
                if ($action.Type -ne 0 -or !(Inside $action.Path)) { continue }
                if ($actions.Count -ne 1) { throw "计划任务含多个动作，无法安全迁移 $($task.Path)" }
                $number = $result.tasks.Count + 1
                $name = '\aineo\' + $env:AINEO_ID
                if ($number -gt 1) { $name += "-$number" }
                $result.tasks += @{
                    old_name=$task.Path; old_xml=$task.Xml; new_name=$name
                    admin=($task.Definition.Principal.RunLevel -eq 1)
                    enabled=$(if ($number -eq 1) { $task.Enabled })
                }
            }
        }
        foreach ($sub in $dir.GetFolders(0)) { Tasks $sub }
    }
    Tasks $service.GetFolder('\')
    $run = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Microsoft\Windows\CurrentVersion\Run')
    if ($run) {
        foreach ($name in $run.GetValueNames()) {
            $raw = [string]$run.GetValue($name, '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            $line = $raw.TrimStart().TrimStart('"')
            if ([Environment]::ExpandEnvironmentVariables($line).Replace('/', '\').StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
                $kind = if ($run.GetValueKind($name) -eq 'ExpandString') { 'REG_EXPAND_SZ' } else { 'REG_SZ' }
                $result.run_keys += @{name=$name;old=$raw;kind=$kind}
            }
        }
    }
}
ConvertTo-Json -InputObject $result -Depth 6 -Compress
