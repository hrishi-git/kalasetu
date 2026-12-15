# Run in PowerShell 7 after building the Windows MSI from a trusted checkout.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$version = (Get-Content "$root\src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json).version
$dir = Join-Path $root 'src-tauri\target\release\bundle\msi'
$name = "KalaSetu_$($version)_x64_en-US.msi"
$msi = (Resolve-Path (Join-Path $dir $name)).Path
$sealed = Join-Path $env:LOCALAPPDATA 'TPlusPlus\KalaSetu-Release\updater.dpapi'
$secret = ConvertTo-SecureString (Get-Content -LiteralPath $sealed -Raw)
try {
    $env:TAURI_SIGNING_PRIVATE_KEY = ConvertFrom-SecureString -SecureString $secret -AsPlainText
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
    node.exe "$root\node_modules\@tauri-apps\cli\tauri.js" signer sign --app-version $version $msi | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'MSI signing failed' }
} finally {
    $secret.Dispose()
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
}
@{
    version = $version
    notes = "KalaSetu by TPlusPlus $version"
    pub_date = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = @{
        'windows-x86_64' = @{
            url = "https://github.com/hrishi-git/kalasetu/releases/download/v$version/$name"
            signature = (Get-Content "$msi.sig" -Raw).Trim()
        }
    }
} | ConvertTo-Json -Depth 5 | Set-Content "$dir\latest.json" -Encoding utf8NoBOM
"$((Get-FileHash $msi -Algorithm SHA256).Hash.ToLowerInvariant())  $name" | Set-Content "$dir\SHA256SUMS.txt" -Encoding ascii
cargo test --locked --manifest-path "$root\src-tauri\Cargo.toml" verify_release_bundle -- --ignored
if ($LASTEXITCODE -ne 0) { throw 'Signature verification failed' }
