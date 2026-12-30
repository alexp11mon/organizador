# Instala (o actualiza) el Organizador para tu usuario: menú Inicio, atajo Ctrl+Alt+O y acceso directo del Escritorio si existe.
# Para desinstalar: borra el acceso directo del menú Inicio y la carpeta %LOCALAPPDATA%\Programs\Organizador.
$ErrorActionPreference = 'Stop'
$destino = "$env:LOCALAPPDATA\Programs\Organizador"
New-Item -ItemType Directory -Force $destino | Out-Null
# En el paquete descargado, el programa está junto a este script; en el proyecto, en target\release.
$programa = "$PSScriptRoot\organizador.exe", "$PSScriptRoot\target\release\organizador.exe" | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $programa) { throw 'No se encuentra organizador.exe. Compílalo con: cargo build --release' }
Copy-Item $programa $destino -Force
# Las reglas y el historial de una instalación anterior no se tocan.
if (-not (Test-Path "$destino\reglas.json")) { Copy-Item "$PSScriptRoot\reglas.json" $destino }

$shell = New-Object -ComObject WScript.Shell
$inicio = Join-Path ([Environment]::GetFolderPath('Programs')) 'Organizador.lnk'
$escritorio = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Organizador.lnk'
foreach ($ruta in @($inicio) + @($escritorio | Where-Object { Test-Path $_ })) {
    $a = $shell.CreateShortcut($ruta)
    $a.TargetPath = "$destino\organizador.exe"
    $a.Arguments = ''
    $a.WorkingDirectory = $destino
    $a.IconLocation = "$destino\organizador.exe,0"
    $a.Description = 'Ordena los archivos sueltos de una carpeta'
    if ($ruta -eq $inicio) { $a.Hotkey = 'CTRL+ALT+O' }
    $a.Save()
}
Write-Host "Instalado en $destino"
