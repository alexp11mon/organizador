# Compila y crea dist\organizador.zip y su SHA256, los dos archivos que necesita cada versión en GitHub.
# windows-11-auto-setup descarga siempre la última versión y no la instala si falta el SHA256.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
# Sin esto, el programa llevaría dentro la ruta de tu carpeta de usuario.
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$HOME=~"
Push-Location $PSScriptRoot
try {
    cargo test --locked
    cargo build --release --locked
    $compilado = $env:CARGO_TARGET_DIR ?? 'target'
    New-Item -ItemType Directory -Force dist | Out-Null
    Compress-Archive "$compilado\release\organizador.exe", reglas.json, instalar.ps1 dist\organizador.zip -Force
    $sha = (Get-FileHash dist\organizador.zip).Hash.ToLower()
    "$sha  organizador.zip" | Set-Content dist\organizador.zip.sha256
} finally {
    Pop-Location
}
Write-Host 'Para publicarla: gh release create vX.Y.Z dist\organizador.zip dist\organizador.zip.sha256'