param([string]$Target='x86_64-pc-windows-msvc', [string]$MakeNsis)
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $root
try {
    & cargo build --locked --release --target $Target --features sdk-material --bin daozai --bin daozai-codex-adapter
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed.' }
    $meta=(& cargo metadata --no-deps --format-version 1 | ConvertFrom-Json)
    $compiled=Join-Path $meta.target_directory "$Target/release"
    $out=Join-Path $root 'dist/大白的岛-灵动胶囊'
    [void](New-Item -Path $out -ItemType Directory -Force)
    Copy-Item -LiteralPath (Join-Path $compiled 'daozai.exe') -Destination (Join-Path $out '大白的岛-灵动胶囊.exe')
    Copy-Item -LiteralPath (Join-Path $compiled 'daozai-codex-adapter.exe') -Destination $out
    foreach($file in @('LICENSE','THIRD_PARTY_NOTICES.txt','使用说明.md','会话与消息.md','CHANGELOG.md','PRIVACY.md')){
        Copy-Item -LiteralPath (Join-Path $root $file) -Destination $out -Recurse -Force
    }
    $iconLicense=Join-Path $out 'assets/desk-lucide'
    [void](New-Item -Path (Join-Path $out 'integrations') -ItemType Directory -Force)
    Copy-Item -LiteralPath (Join-Path $root 'integrations/doubao') -Destination (Join-Path $out 'integrations') -Recurse -Force
    [void](New-Item -Path $iconLicense -ItemType Directory -Force)
    Copy-Item -LiteralPath (Join-Path $root 'assets/desk-lucide/LICENSE') -Destination $iconLicense
    foreach($asset in @('dabai-mark.png','dabai.ico')){
        Copy-Item -LiteralPath (Join-Path (Join-Path $root 'assets') $asset) -Destination (Join-Path $out 'assets')
    }
    Write-Output $out
    if ($MakeNsis) {
        $packageVersion = ($meta.packages | Where-Object { $_.name -eq 'daozai' }).version
        $download = Join-Path $root "dist/Dabai-Island-v$packageVersion-windows-x64.exe"
        & $MakeNsis /V2 /INPUTCHARSET UTF8 "/DPAYLOAD_DIR=$out" "/DOUTPUT_EXE=$download" (Join-Path $root 'installer/portable.nsi')
        if ($LASTEXITCODE -ne 0) { throw 'Could not create the self-extracting Windows download.' }
        Write-Output $download
    }
} finally {Pop-Location}
