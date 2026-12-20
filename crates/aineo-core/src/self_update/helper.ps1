$ErrorActionPreference = 'Stop'
$desktop = Join-Path $Dir 'aineo-desktop.exe'
$targets = @($desktop, (Join-Path $Dir 'aineo.exe'))
$result = @{ok = $false}
$errors = [IO.StringWriter]::new()
try {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while (Get-Process | Where-Object { $_.ProcessName -in 'aineo','aineo-desktop' -and $_.Path -in $targets }) {
        if ($timer.Elapsed.TotalSeconds -ge 60) { throw "等待「$Dir」中的 aineo 退出超时，请先退出托盘和 MCP 服务" }
        Start-Sleep -Milliseconds 250
    }

    # 固定到同一次发布的压缩包，避免版本号和实际安装的包不一致。
    if ($Source) {
        $asset = @(Get-ChildItem -LiteralPath $Source -File -Filter 'aineo-*-x86_64-windows.zip')
    } else {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        $release = Invoke-RestMethod -Uri 'https://api.github.com/repos/NeosRain/aineo/releases/latest'
        $asset = @($release.assets | Where-Object { $_.name -like 'aineo-*-x86_64-windows.zip' })
        $Source = $asset[0].browser_download_url
        if ($Source -notlike 'https://github.com/NeosRain/aineo/releases/download/*.zip') {
            throw 'aineo 发布包地址无效'
        }
    }
    if ($asset.Count -ne 1 -or $asset[0].Name -notmatch '^aineo-v?([0-9]+(?:\.[0-9]+)*)-x86_64-windows\.zip$') {
        throw '找不到唯一的 aineo Windows 版本'
    }
    $version = $Matches[1]
    # install.ps1 在抛出汇总异常前把校验、回滚等具体原因写到标准错误。
    [Console]::SetError($errors)
    Install-Aineo -Dir $Dir -Source $Source -SkipSetup
    $result.ok = $true
    $result.version = $version
} catch {
    $result.error = ($errors.ToString() + $_.Exception.Message).Trim()
}

try {
    $result.time = [DateTimeOffset]::Now.ToString('o')
    $path = Join-Path $PSScriptRoot 'self-update.json'
    $tmp = "$PSCommandPath.json"
    $stream = [IO.File]::Open($tmp, [IO.FileMode]::CreateNew)
    try {
        $bytes = [Text.Encoding]::UTF8.GetBytes(($result | ConvertTo-Json -Compress))
        $stream.Write($bytes, 0, $bytes.Length)
    } finally { $stream.Dispose() }
    # Windows PowerShell 5.1 的 File.Replace 会把空备份名绑定为空路径。
    # 新结果写完并关闭后才移除上次提示，移动时不跟随目标链接。
    [IO.File]::Delete($path)
    [IO.File]::Move($tmp, $path)
} finally {
    try { [IO.File]::Delete($PSCommandPath) }
    finally { if ($Relaunch) { Start-Process -FilePath $desktop -WorkingDirectory $Dir } }
}
