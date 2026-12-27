# Arma en distribucion\build\<version> lo que se publica:
#   Ascua-Setup.exe     un solo archivo que instala, actualiza y quita
#   Ascua-portable.zip  los archivos sueltos del programa, para usarla sin instalar
#   SHA256SUMS.txt      huellas de los dos
# No publica nada. Antes hay que ejecutar ..\codigo\construir.ps1.
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
$codigo = "$raiz\codigo"
$version = [regex]::Match([IO.File]::ReadAllText("$codigo\Cargo.toml"), '(?m)^version = "(\d+\.\d+\.\d+)"').Groups[1].Value
if (-not $version) { throw 'No se encontro la version en Cargo.toml' }
$sal = "$PSScriptRoot\build\$version"; $dir = "$sal\Ascua"
if (Test-Path $sal) { Remove-Item $sal -Recurse -Force }
New-Item -ItemType Directory -Force $dir | Out-Null

foreach ($n in 'ascua.exe', 'ascua-placa.exe') {
    # El ejecutable de app debe ser el ultimo compilado, no uno viejo.
    if ((Get-FileHash "$raiz\app\$n").Hash -ne (Get-FileHash "$codigo\target\release\$n").Hash) { throw "$n de app no coincide con el compilado: ejecuta construir.ps1" }
    Copy-Item "$raiz\app\$n" $dir
}
if ((Get-FileHash "$raiz\app\ascua_tap.dll").Hash -ne (Get-FileHash "$raiz\tap\target\release\ascua_tap.dll").Hash) { throw "ascua_tap.dll de app no coincide con la compilada: ejecuta construir.ps1" }
Copy-Item "$raiz\app\ascua_tap.dll" $dir
# El instalador sin archivos dentro es el desinstalador.
$base = "$codigo\target\release\ascua-instalar.exe"
Copy-Item $base "$dir\desinstalar.exe"
# Con marca BOM y saltos de Windows, para que cualquier editor lea bien las tildes.
$textos = @{ 'LEEME.txt' = "$PSScriptRoot\LEEME.txt"; 'LICENCIA.txt' = "$raiz\LICENSE"; 'LICENCIAS-DE-TERCEROS.txt' = "$PSScriptRoot\LICENCIAS-DE-TERCEROS.txt" }
foreach ($n in $textos.Keys) {
    [IO.File]::WriteAllText("$dir\$n", [IO.File]::ReadAllText($textos[$n]).Replace("`r`n", "`n").Replace("`n", "`r`n"), (New-Object Text.UTF8Encoding $true))
}
& "$PSScriptRoot\firma.ps1" -Archivos "$dir\ascua.exe", "$dir\ascua-placa.exe", "$dir\ascua_tap.dll", "$dir\desinstalar.exe"

# Mismo orden que ARCHIVOS en codigo\src\instalacion.rs.
$lista = 'ascua.exe', 'ascua-placa.exe', 'ascua_tap.dll', 'desinstalar.exe', 'LEEME.txt', 'LICENCIA.txt', 'LICENCIAS-DE-TERCEROS.txt'
$setup = "$sal\Ascua-Setup.exe"
Copy-Item $base $setup
& "$codigo\incrustar.ps1" -Exe $setup -Ico "$codigo\recursos\ascua.ico" -Version $version -Descripcion 'Ascua' -Manifiesto -Archivos ($lista | ForEach-Object { "$dir\$_" })
& "$PSScriptRoot\firma.ps1" -Archivos $setup

# Para usarla sin instalar no hace falta el desinstalador.
$zip = "$sal\Ascua-portable.zip"
Remove-Item "$dir\desinstalar.exe"
Compress-Archive -Path $dir -DestinationPath $zip -Force
Remove-Item $dir -Recurse -Force
[IO.File]::WriteAllLines("$sal\SHA256SUMS.txt", [string[]]($setup, $zip | ForEach-Object { "$((Get-FileHash $_ -Algorithm SHA256).Hash.ToLower())  $(Split-Path $_ -Leaf)" }))
Get-ChildItem $sal | ForEach-Object { "$($_.Name)  $([math]::Round($_.Length / 1KB)) KB" }
