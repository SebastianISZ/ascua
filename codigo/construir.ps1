# Construye Ascua y deja los ejecutables en ..\app. Si esta abierta la de app, la cierra; la instalada no se toca.
# Uso: powershell -File construir.ps1
$ErrorActionPreference = 'Stop'
# Rust propio en ..\..\rust-toolchain o en ASCUA_RUST; si no existe, se usa el instalado en el equipo.
$base = if ($env:ASCUA_RUST) { $env:ASCUA_RUST } else { Join-Path (Split-Path -Parent (Split-Path -Parent $PSScriptRoot)) 'rust-toolchain' }
if (Test-Path "$base\cargo\bin\cargo.exe") { $env:RUSTUP_HOME = "$base\rustup"; $env:CARGO_HOME = "$base\cargo"; $env:Path = "$base\cargo\bin;$env:Path" }
# Las rutas de este equipo (con el nombre de usuario) no quedan dentro de los ejecutables.
$raiz = Split-Path -Parent $PSScriptRoot
$tap = Join-Path $raiz 'tap'
$env:RUSTFLAGS = "--remap-path-prefix=$PSScriptRoot=ascua --remap-path-prefix=$tap=ascua-tap --remap-path-prefix=$base=rust"
$app = Join-Path $raiz 'app'
Set-Location $PSScriptRoot
if (Get-Process ascua -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $app 'ascua.exe') }) {
    & (Join-Path $app 'ascua.exe') --salir
    Start-Sleep -Seconds 2
}
$ErrorActionPreference = 'Continue' # cargo escribe su progreso por stderr
cargo build --release
$ErrorActionPreference = 'Stop'
if ($LASTEXITCODE -ne 0) { throw 'La compilacion fallo' }
# Compilar la DLL XAML TAP de Menu Inicio y Busqueda (0 dependencias).
$tap = Join-Path $raiz 'tap'
if (Test-Path "$tap\Cargo.toml") {
    Set-Location $tap
    $ErrorActionPreference = 'Continue'
    cargo build --release --lib
    $ErrorActionPreference = 'Stop'
    if ($LASTEXITCODE -ne 0) { throw 'La compilacion de ascua_tap.dll fallo' }
    Set-Location $PSScriptRoot
}
# Logotipo, nombre y version dentro de cada ejecutable, para el Explorador y el buscador de Windows.
$version = [regex]::Match([IO.File]::ReadAllText("$PSScriptRoot\Cargo.toml"), '(?m)^version = "(\d+\.\d+\.\d+)"').Groups[1].Value
$nombres = @{ 'ascua' = 'Ascua'; 'ascua-datos' = 'Ascua: lecturas en consola'; 'ascua-sensores' = 'Ascua: diagnostico de sensores'; 'ascua-placa' = 'Ascua: sensores de la placa'; 'ascua-instalar' = 'Ascua' }
foreach ($n in $nombres.Keys) {
    & "$PSScriptRoot\incrustar.ps1" -Exe "$PSScriptRoot\target\release\$n.exe" -Ico "$PSScriptRoot\recursos\ascua.ico" -Version $version -Descripcion $nombres[$n] -Manifiesto:($n -eq 'ascua-instalar')
}
New-Item -ItemType Directory -Force $app | Out-Null
foreach ($n in 'ascua.exe', 'ascua-datos.exe', 'ascua-sensores.exe', 'ascua-placa.exe') {
    Copy-Item (Join-Path $PSScriptRoot "target\release\$n") (Join-Path $app $n) -Force
}
$tapDll = Join-Path $raiz 'tap\target\release\ascua_tap.dll'
if (Test-Path $tapDll) {
    Copy-Item $tapDll (Join-Path $app 'ascua_tap.dll') -Force
}
Write-Host "Listo: $app"
