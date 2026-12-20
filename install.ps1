param(
    [string]$Dir = (Join-Path $env:LOCALAPPDATA 'Programs\aineo'),
    [string]$Source = 'https://api.github.com/repos/NeosRain/aineo/releases/latest',
    [switch]$SkipSetup
)

# 限制变量作用域，避免 irm | iex 改变调用者的错误处理方式。
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    # Windows PowerShell 5.1 默认可能不启用 TLS 1.2，访问 GitHub 会失败。
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $encoding = [Console]::OutputEncoding
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    $names = 'aineo.exe','aineo-desktop.exe'
    $nonce = [Guid]::NewGuid().ToString('N')
    $temp = Join-Path ([IO.Path]::GetTempPath()) "aineo-$nonce"
    $staged = @()
    $changed = @()
    $targets = @()
    $target = $null
    $backups = @{}
    $created = $false
    $success = $false
    try {
        $Dir = [IO.Path]::GetFullPath($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Dir))
        for ($folder = [IO.DirectoryInfo]::new($Dir); $folder; $folder = $folder.Parent) {
            if ($folder.Exists -and ($folder.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw "根目录路径包含目录联接或符号链接：$folder"
            }
        }
        if ($Dir.Contains(';')) { throw "根目录不能包含 PATH 分隔符：$Dir" }
        [void][IO.Directory]::CreateDirectory($temp)
        $zip = Join-Path $temp 'aineo.zip'
        $sum = "$zip.sha256"
        if ($Source -match '^https?://') {
            if ($Source -match '\.zip$') {
                $url = $Source
            } else {
                $release = Invoke-RestMethod -Uri $Source
                $assets = @($release.assets | Where-Object { $_.name -like 'aineo-*-x86_64-windows.zip' })
                if ($assets.Count -ne 1) { throw 'Release 中找不到唯一的 Windows 压缩包' }
                $url = $assets[0].browser_download_url
            }
            Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip
            Invoke-WebRequest -UseBasicParsing -Uri "$url.sha256" -OutFile $sum
        } else {
            $files = @(Get-ChildItem -LiteralPath $Source -File -Filter 'aineo-*-x86_64-windows.zip')
            if ($files.Count -ne 1) { throw "「$Source」中找不到唯一的 Windows 压缩包" }
            [IO.File]::Copy($files[0].FullName, $zip)
            [IO.File]::Copy($files[0].FullName + '.sha256', $sum)
        }
        $expected = ([IO.File]::ReadAllText($sum).Trim() -split '\s+')[0]
        if ($expected -notmatch '^[0-9a-f]{64}$' -or (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $expected) {
            throw 'aineo 压缩包 SHA256 校验不符'
        }

        $targets = @($names | ForEach-Object { Join-Path $Dir $_ })
        foreach ($process in (Get-Process | Where-Object { $_.ProcessName -in 'aineo','aineo-desktop' })) {
            if ($process.Path -in $targets) { throw '先从托盘退出 aineo 再运行' }
        }

        # 只提取两个固定名称，压缩包里的路径不参与构造目标路径。
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $archive = [IO.Compression.ZipFile]::OpenRead($zip)
        try {
            if ($archive.Entries.Count -ne 2) { throw 'aineo 压缩包内容不符' }
            foreach ($name in $names) {
                $entry = $archive.GetEntry($name)
                if (!$entry -or !$entry.Length) { throw "aineo 压缩包缺少 $name" }
                [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $temp $name))
            }
        } finally { $archive.Dispose() }

        $created = ![IO.Directory]::Exists($Dir)
        [void][IO.Directory]::CreateDirectory($Dir)
        foreach ($target in $targets) {
            if ([IO.File]::Exists($target) -and ([IO.File]::GetAttributes($target) -band [IO.FileAttributes]::ReparsePoint)) {
                throw "不能替换链接文件：$target"
            }
            $new = "$target.new"
            # 独占创建，失败时只清理本次创建的文件。
            $output = [IO.File]::Open($new, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
            $staged += $new
            try {
                $sourceFile = [IO.File]::OpenRead((Join-Path $temp ([IO.Path]::GetFileName($target))))
                try { $sourceFile.CopyTo($output) } finally { $sourceFile.Dispose() }
            } finally { $output.Dispose() }
        }
        foreach ($target in $targets) {
            if ([IO.File]::Exists($target)) {
                $backup = "$target.$nonce.bak"
                [IO.File]::Move($target, $backup)
                $backups[$target] = $backup
            }
            [IO.File]::Move("$target.new", $target)
            $changed += $target
            $staged = @($staged -ne "$target.new")
        }
        if (!$SkipSetup) {
            & $targets[0] setup
            if ($LASTEXITCODE -ne 0) { throw "aineo setup 失败：$Dir" }
        }
        $success = $true
    } catch {
        [Console]::Error.WriteLine("安装 aineo 失败「$Dir」$target：$($_.Exception.Message)")
        foreach ($target in $targets) {
            try {
                if ($target -in $changed) { [IO.File]::Delete($target) }
                if ($backups.ContainsKey($target)) { [IO.File]::Move($backups[$target], $target) }
            } catch { [Console]::Error.WriteLine("恢复 $target 失败，备份 $($backups[$target])：$_") }
        }
    } finally {
        if ($success) { $staged += $backups.Values }
        foreach ($file in $staged) {
            try { [IO.File]::Delete($file) } catch { [Console]::Error.WriteLine("清理 $file 失败：$_") }
        }
        if ($created -and !$success -and [IO.Directory]::Exists($Dir)) {
            try { [IO.Directory]::Delete($Dir) } catch { [Console]::Error.WriteLine("清理 $Dir 失败：$_") }
        }
        try {
            if ([IO.Directory]::Exists($temp)) { [IO.Directory]::Delete($temp, $true) }
            if ($success) { Write-Output "aineo 已安装到 $Dir" }
        } finally { [Console]::OutputEncoding = $encoding }
    }
    # 不用 exit：经 irm | iex 运行时 exit 会关掉用户的终端窗口。
    if (!$success) { throw 'aineo 未安装，原有文件保持不变' }
}
