# Pone el logotipo (recursos\ascua.ico), el nombre y la version dentro de un ejecutable. El kit GNU no trae windres, asi que
# se usa la funcion de Windows UpdateResource despues de compilar. Se puede repetir sobre el mismo archivo.
# -Manifiesto declara que no pide permisos al abrirse y para que versiones de Windows esta hecho. -Archivos guarda esos
# archivos dentro, numerados desde 1 (los lee src\instalacion.rs).
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Ico, [Parameter(Mandatory)][string]$Version, [Parameter(Mandatory)][string]$Descripcion, [switch]$Manifiesto, [string[]]$Archivos = @())
$ErrorActionPreference = 'Stop'
Add-Type -Namespace Ascua -Name Recursos -MemberDefinition @'
[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern IntPtr BeginUpdateResourceW(string f, bool borrar);
[DllImport("kernel32.dll", SetLastError = true)] public static extern bool UpdateResourceW(IntPtr h, IntPtr tipo, IntPtr nombre, ushort idioma, byte[] d, uint n);
[DllImport("kernel32.dll", SetLastError = true)] public static extern bool EndUpdateResourceW(IntPtr h, bool descartar);
'@
$u16 = [Text.Encoding]::Unicode

# Bloque de VERSIONINFO: longitud, longitud del valor, tipo, clave, valor e hijos, todo alineado a 4 bytes.
function New-Bloque([string]$clave, [byte[]]$valor, [int]$largo, [int]$tipo, [object[]]$hijos) {
    $b = New-Object Collections.Generic.List[byte]
    $b.AddRange([byte[]](0, 0)); $b.AddRange([BitConverter]::GetBytes([uint16]$largo)); $b.AddRange([BitConverter]::GetBytes([uint16]$tipo))
    $b.AddRange($u16.GetBytes($clave + [char]0))
    while ($b.Count % 4) { $b.Add(0) }
    if ($valor) { $b.AddRange($valor) }
    foreach ($h in $hijos) { while ($b.Count % 4) { $b.Add(0) }; $b.AddRange([byte[]]$h) }
    $n = [BitConverter]::GetBytes([uint16]$b.Count); $b[0] = $n[0]; $b[1] = $n[1]
    return , $b.ToArray()
}
function New-Texto([string]$clave, [string]$t) { return , (New-Bloque $clave ($u16.GetBytes($t + [char]0)) ($t.Length + 1) 1 @()) }

$v = [version]$Version
$fijo = New-Object Collections.Generic.List[byte]
$ms = [uint32]($v.Major * 65536 + $v.Minor); $ls = [uint32]($v.Build * 65536)
foreach ($x in 4277077181, 65536, $ms, $ls, $ms, $ls, 63, 0, 0x40004, 1, 0, 0, 0) { $fijo.AddRange([BitConverter]::GetBytes([uint32]$x)) }
$nombre = Split-Path $Exe -Leaf
$tabla = New-Bloque '0c0a04b0' $null 0 1 @((New-Texto 'FileDescription' $Descripcion), (New-Texto 'FileVersion' $Version), (New-Texto 'CompanyName' 'Ryu'), (New-Texto 'LegalCopyright' "$([char]0xA9) 2026 Ryu. Todos los derechos reservados."), (New-Texto 'InternalName' $nombre), (New-Texto 'OriginalFilename' $nombre), (New-Texto 'ProductName' 'Ascua'), (New-Texto 'ProductVersion' $Version))
$textos = New-Bloque 'StringFileInfo' $null 0 1 @(, $tabla)
$idioma = New-Bloque 'VarFileInfo' $null 0 1 @(, (New-Bloque 'Translation' ([byte[]](0x0A, 0x0C, 0xB0, 0x04)) 4 0 @()))
$info = New-Bloque 'VS_VERSION_INFO' $fijo.ToArray() 52 0 @($textos, $idioma)

# Del .ico (indice de 16 bytes por imagen) al grupo de iconos (14 bytes: un identificador en lugar de la posicion).
$i = [IO.File]::ReadAllBytes($Ico)
$n = [BitConverter]::ToUInt16($i, 4)
if ([BitConverter]::ToUInt32($i, 0) -ne 65536 -or $n -lt 1 -or $n -gt 20) { throw "No es un icono valido: $Ico" }
$grupo = New-Object Collections.Generic.List[byte]; $grupo.AddRange([byte[]]$i[0..5]); $imagenes = @()
for ($k = 0; $k -lt $n; $k++) {
    $o = 6 + 16 * $k; $tam = [BitConverter]::ToUInt32($i, $o + 8); $pos = [BitConverter]::ToUInt32($i, $o + 12)
    $d = New-Object byte[] $tam; [Array]::Copy($i, $pos, $d, 0, $tam); $imagenes += , $d
    $grupo.AddRange([byte[]]$i[$o..($o + 11)]); $grupo.AddRange([BitConverter]::GetBytes([uint16]($k + 1)))
}

$h = [Ascua.Recursos]::BeginUpdateResourceW($Exe, $false)
if ($h -eq [IntPtr]::Zero) { throw "No se pudo abrir $Exe ($([Runtime.InteropServices.Marshal]::GetLastWin32Error()))" }
$bien = $true
for ($k = 0; $k -lt $n; $k++) { $bien = $bien -and [Ascua.Recursos]::UpdateResourceW($h, [IntPtr]3, [IntPtr]($k + 1), 0x0C0A, $imagenes[$k], $imagenes[$k].Length) }
$bien = $bien -and [Ascua.Recursos]::UpdateResourceW($h, [IntPtr]14, [IntPtr]1, 0x0C0A, $grupo.ToArray(), $grupo.Count)
$bien = $bien -and [Ascua.Recursos]::UpdateResourceW($h, [IntPtr]16, [IntPtr]1, 0x0C0A, $info, $info.Length)
if ($Manifiesto) {
    $m = [Text.Encoding]::UTF8.GetBytes('<?xml version="1.0" encoding="UTF-8" standalone="yes"?><assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"><trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo><compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility></assembly>')
    $bien = $bien -and [Ascua.Recursos]::UpdateResourceW($h, [IntPtr]24, [IntPtr]1, 0x0409, $m, $m.Length)
}
for ($k = 0; $k -lt $Archivos.Count; $k++) {
    $d = [IO.File]::ReadAllBytes($Archivos[$k])
    $bien = $bien -and [Ascua.Recursos]::UpdateResourceW($h, [IntPtr]10, [IntPtr]($k + 1), 0, $d, $d.Length)
}
if (-not [Ascua.Recursos]::EndUpdateResourceW($h, -not $bien) -or -not $bien) { throw "No se pudo escribir en $Exe ($([Runtime.InteropServices.Marshal]::GetLastWin32Error()))" }
