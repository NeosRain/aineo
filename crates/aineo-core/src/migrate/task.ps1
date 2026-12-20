$step = ConvertFrom-Json -InputObject $env:AINEO_STEP
$d = $step.data
$service = New-Object -ComObject Schedule.Service
$service.Connect()

function CheckedPath([string]$path, [string]$root) {
    $full = [IO.Path]::GetFullPath([Environment]::ExpandEnvironmentVariables($path.Trim('"')))
    if (!$full.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw "计划任务动作越界 $full"
    }
    return $full
}
function ReadAction($xml, $root) {
    $doc = New-Object System.Xml.XmlDocument
    $doc.XmlResolver = $null
    $doc.LoadXml($xml)
    $actions = $doc.Task.Actions
    if ($actions.ChildNodes.Count -ne 1 -or !$actions.Exec.Command) { throw '计划任务必须只有一个程序动作' }
    $null = CheckedPath $actions.Exec.Command $root
    return $doc
}
if ($step.op -eq 'Delete') {
    $folder = $service.GetFolder([IO.Path]::GetDirectoryName($d.name))
    $task = $folder.GetTask([IO.Path]::GetFileName($d.name))
    if ($task.Path -ne $d.name) { throw "计划任务名称不符 $($d.name)" }
    if ($d.action) {
        $actions = $task.Definition.Actions
        if ($actions.Count -ne 1 -or $actions.Item(1).Type -ne 0 -or
            $actions.Item(1).Path -ne $d.action.exe -or $actions.Item(1).Arguments -cne $d.action.args) {
            throw "计划任务已被替换 $($task.Path)"
        }
    } else {
        $null = ReadAction $task.Xml $d.root
        if ($d.xml -and $task.Xml -cne $d.xml) { throw "计划任务已改变 $($task.Path)" }
    }
    $folder.DeleteTask($task.Name,0)
    return
}

$t = $d.task
$doc = ReadAction $t.old_xml $d.from
$exec = $doc.Task.Actions.Exec
$name = $t.old_name
if ($d.forward) {
    $oldFolder = $service.GetFolder([IO.Path]::GetDirectoryName($t.old_name))
    $oldTask = $oldFolder.GetTask([IO.Path]::GetFileName($t.old_name))
    if ($oldTask.Xml -cne $t.old_xml) { throw "计划任务已改变 $($t.old_name)" }
    $name = $t.new_name
    if ($d.action) {
        if (!(Test-Path -LiteralPath $d.action.exe -PathType Leaf)) { throw "找不到 $($d.action.exe)" }
        $exec.Command = $d.action.exe
        if ($null -eq $exec.Arguments) {
            $null = $exec.AppendChild($doc.CreateElement('Arguments',$exec.NamespaceURI))
        }
        $exec.Arguments = $d.action.args
        $cwd = $exec.SelectSingleNode("*[local-name()='WorkingDirectory']")
        if ($cwd) { $null = $exec.RemoveChild($cwd) }
        if ($null -ne $doc.Task.Settings.Enabled) { $doc.Task.Settings.Enabled = 'true' }
    } else {
        $command = CheckedPath $exec.Command $d.from
        $exec.Command = $d.to + $command.Substring($d.from.Length)
        if ($exec.WorkingDirectory) {
            $cwd = [IO.Path]::GetFullPath([Environment]::ExpandEnvironmentVariables($exec.WorkingDirectory))
            if ($cwd -eq $d.from -or $cwd.StartsWith($d.from + '\', [StringComparison]::OrdinalIgnoreCase)) {
                $exec.WorkingDirectory = $d.to + $cwd.Substring($d.from.Length)
            }
        }
    }
    if ($doc.Task.RegistrationInfo.URI) { $doc.Task.RegistrationInfo.URI = $name }
}
# 只接管本用户交互登录任务。禁止从记录引入其他账户、服务账户或额外动作。
$principal = $doc.Task.Principals.Principal
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
if ($principal.UserId -notin @($identity.User.Value, $identity.Name) -or
    ($principal.LogonType -and $principal.LogonType -ne 'InteractiveToken')) {
    throw "无法安全接管其他账户或非交互任务 $name"
}
$root = $service.GetFolder('\')
if ($d.forward -and '\aineo' -notin @($root.GetFolders(0) | ForEach-Object { $_.Path })) {
    $null = $root.CreateFolder('aineo')
}
$folder = $service.GetFolder([IO.Path]::GetDirectoryName($name))
# TASK_CREATE | TASK_IGNORE_REGISTRATION_TRIGGERS，名称冲突即失败，绝不覆盖。
$null = $folder.RegisterTask([IO.Path]::GetFileName($name),$doc.OuterXml,34,$null,$null,3,$null)
