# Firma digital de Ascua (certificado propio 'CN=Ryu', guardado en el almacen del usuario de este equipo).
#   firma.ps1 -Crear             crea el certificado una sola vez y deja su parte publica en ryu.cer
#   firma.ps1 -Archivos a,b      firma esos ejecutables
# Demuestra que el archivo salio de este equipo y no cambio despues. Al ser propio y no de una entidad reconocida, Windows
# sigue mostrando 'editor desconocido': para quitar ese aviso hace falta un certificado comprado.
param([switch]$Crear, [string[]]$Archivos = @())
$ErrorActionPreference = 'Stop'
$c = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert | Where-Object { $_.Subject -eq 'CN=Ryu' -and $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date) } | Sort-Object NotAfter -Descending | Select-Object -First 1
if ($Crear) {
    if (-not $c) { $c = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=Ryu' -FriendlyName 'Firma de Ascua' -CertStoreLocation Cert:\CurrentUser\My -KeyAlgorithm RSA -KeyLength 3072 -HashAlgorithm SHA256 -NotAfter (Get-Date).AddYears(10) }
    [IO.File]::WriteAllBytes("$PSScriptRoot\ryu.cer", $c.RawData) # solo la parte publica
    "Certificado $($c.Subject), huella $($c.Thumbprint), vence $($c.NotAfter.ToString('yyyy-MM-dd'))"
}
if ($Archivos.Count -gt 0) {
    if (-not $c) { Write-Host 'Aviso: sin certificado 'CN=Ryu'. Los ejecutables quedan sin firma digital (firma.ps1 -Crear).'; return }
    foreach ($a in $Archivos) {
        $null = Set-AuthenticodeSignature -FilePath $a -Certificate $c -HashAlgorithm SHA256
        $f = Get-AuthenticodeSignature -FilePath $a
        if ($f.SignerCertificate.Thumbprint -ne $c.Thumbprint -or $f.Status -in 'HashMismatch', 'NotSigned') { throw "No se pudo firmar $a ($($f.Status))" }
        "Firmado por Ryu: $(Split-Path $a -Leaf)"
    }
}
