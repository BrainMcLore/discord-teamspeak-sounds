param([string]$Destination=$PSScriptRoot)
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    & cargo build --locked --release --bins
    if($LASTEXITCODE -ne 0){throw 'Rust build failed.'}
    New-Item -ItemType Directory -Force -Path $Destination | Out-Null
    $target=if($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{'target'}
    foreach($name in 'Discord-Sound-Launcher.exe','SoundSpace-Phoenix.exe'){
        Copy-Item -LiteralPath (Join-Path $target "release\$name") -Destination $Destination -Force
    }
} finally { Pop-Location }
