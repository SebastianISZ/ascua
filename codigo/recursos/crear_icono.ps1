# Vuelve a crear ascua.ico si cambia la marca. Uso: powershell -File recursos\crear_icono.ps1
$ErrorActionPreference = 'Stop'
$base = if ($env:ASCUA_RUST) { $env:ASCUA_RUST } else { Join-Path (Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $PSScriptRoot))) 'rust-toolchain' }
if (Test-Path "$base\cargo\bin\cargo.exe") { $env:RUSTUP_HOME = "$base\rustup"; $env:CARGO_HOME = "$base\cargo"; $env:Path = "$base\cargo\bin;$env:Path" }
$codigo = Split-Path -Parent $PSScriptRoot; Set-Location $codigo
cmd /c "cargo test --release --bin ascua -- --ignored exporta_icono 2>&1" | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'No se pudieron generar los tamanos' }
Add-Type -AssemblyName System.Drawing
$medidas = 16, 20, 24, 32, 40, 48, 64, 256; $png = @()
foreach ($n in $medidas) {
    $d = [IO.File]::ReadAllBytes("$codigo\target\icono-$n.raw")
    $b = New-Object Drawing.Bitmap $n, $n, ([Drawing.Imaging.PixelFormat]::Format32bppPArgb)
    $r = $b.LockBits((New-Object Drawing.Rectangle 0, 0, $n, $n), 'WriteOnly', $b.PixelFormat)
    [Runtime.InteropServices.Marshal]::Copy($d, 0, $r.Scan0, $d.Length); $b.UnlockBits($r)
    $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Png); $png += , $m.ToArray(); $b.Dispose()
}
$f = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $f
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$medidas.Count); $pos = 6 + 16 * $medidas.Count
for ($k = 0; $k -lt $medidas.Count; $k++) {
    $n = [byte]($medidas[$k] % 256) # 0 significa 256
    $w.Write($n); $w.Write($n); $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$png[$k].Length); $w.Write([uint32]$pos); $pos += $png[$k].Length
}
foreach ($p in $png) { $w.Write([byte[]]$p) }
[IO.File]::WriteAllBytes("$PSScriptRoot\ascua.ico", $f.ToArray())
"ascua.ico: $($f.Length) bytes"
