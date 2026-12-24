#===============================================================================
# scripts/gen_dev_tls.ps1
#
# Erzeugt ein selbstsigniertes TLS 1.3 Zertifikat + privaten Key für lokale
# Entwicklung (Yggdrasil.exe <-> Rust-Server Schannel/tokio-rustls).
#
# Das Zertifikat wird in CurrentUser\Root installiert (opt-in via
# clientinfo.xml <tls_allow_self_signed>1</tls_allow_self_signed> nur für Dev),
# damit Schannel lokal nicht blockiert.
#
# Ausgabe:
#   conf/dev_tls/cert.pem   (Server-Zertifikat, PEM)
#   conf/dev_tls/key.pem    (Privater Key, PKCS#8 PEM)
#===============================================================================
[CmdletBinding()]
param(
  [string]$CertName = "Yggdrasil Dev TLS",
  [string]$DnsName  = "localhost",
  [string]$OutDir   = "conf/dev_tls"
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$scriptDir = Resolve-Path $PSScriptRoot
$root      = Resolve-Path (Join-Path $scriptDir "..")
$outDir    = Resolve-Path (Join-Path $root $OutDir)

if (-not (Test-Path $outDir)) {
  New-Item -ItemType Directory -Path $outDir -Force | Out-Null
}

$certPathPem = Join-Path $outDir "cert.pem"
$keyPathPem  = Join-Path $outDir "key.pem"
$pfxPath     = Join-Path $outDir "dev_tls.pfx"

Write-Host "=== Yggdrasil Dev TLS Zertifikat-Generator ===" -ForegroundColor Cyan
Write-Host "Ausgabe-Verzeichnis: $outDir" -ForegroundColor Gray

#-------------------------------------------------------------------------------
# 1. Selbstsigniertes Zertifikat erzeugen (CurrentUser\Root, opt-in für Dev)
#-------------------------------------------------------------------------------
Write-Host "`n[1/4] Erstelle selbstsigniertes Zertifikat (CN=$DnsName) ..." -ForegroundColor Yellow

$certProps = @{
  DnsName               = @($DnsName, "127.0.0.1")
  CertStoreLocation     = "Cert:\CurrentUser\Root"
  KeyExportPolicy       = "Exportable"
  KeyLength             = 2048
  KeyAlgorithm          = "RSA"
  HashAlgorithm         = "SHA256"
  NotAfter              = (Get-Date).AddYears(10)
  TextExtension         = @("2.5.29.19={text}ca=1", "2.5.29.37={text}1.3.6.1.5.5.7.3.1")
  FriendlyName          = $CertName
  Subject               = "CN=$DnsName"
}

$cert = New-SelfSignedCertificate @certProps

if (-not $cert) {
  Write-Error "Konnte kein selbstsigniertes Zertifikat erstellen."
}

Write-Host "  Zertifikat erstellt: $($cert.Thumbprint)" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 2. Zertifikat + Key als PFX exportieren
#-------------------------------------------------------------------------------
Write-Host "`n[2/4] Exportiere PFX (Zertifikat + Key) ..." -ForegroundColor Yellow

$pfxPassword = ConvertTo-SecureString -String "yggdrasil-dev" -Force -AsPlainText

$exportResult = $cert | Export-PfxCertificate -FilePath $pfxPath -Password $pfxPassword
if (-not $exportResult) {
  Write-Error "PFX-Export fehlgeschlagen."
}

Write-Host "  PFX geschrieben: $pfxPath" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 3. PFX in PEM (cert.pem + key.pem) konvertieren via openssl
#-------------------------------------------------------------------------------
Write-Host "`n[3/4] Konvertiere PFX zu PEM (cert.pem + key.pem) ..." -ForegroundColor Yellow

if (-not (Get-Command openssl -ErrorAction SilentlyContinue)) {
  Write-Error "openssl nicht auf PATH. Bitte OpenSSL installieren (Git for Windows enthält openssl.exe)."
}

# Zertifikat extrahieren
& openssl pkcs12 -in $pfxPath -nocerts -nodes -passin pass:yggdrasil-dev -out $keyPathPem 2>$null
if ($LASTEXITCODE -ne 0) {
  Write-Error "Konnte privaten Key nicht extrahieren."
}

# Key in PKCS#8 konvertieren (Schannel/tokio-rustls kompatibel)
& openssl pkcs8 -topk8 -nocrypt -in $keyPathPem -out "${keyPathPem}.tmp" 2>$null
if ($LASTEXITCODE -ne 0) {
  Write-Error "PKCS#8 Konvertierung fehlgeschlagen."
}
Move-Item -Path "${keyPathPem}.tmp" -Destination $keyPathPem -Force

# Zertifikat extrahieren
& openssl pkcs12 -in $pfxPath -clcerts -nokeys -passin pass:yggdrasil-dev -out $certPathPem 2>$null
if ($LASTEXITCODE -ne 0) {
  Write-Error "Konnte Zertifikat nicht extrahieren."
}

Write-Host "  cert.pem: $certPathPem" -ForegroundColor Green
Write-Host "  key.pem:  $keyPathPem" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 4. Aufräumen (PFX löschen, Passwort nicht im Klartext lassen)
#-------------------------------------------------------------------------------
Write-Host "`n[4/4] Aufraeumen ..." -ForegroundColor Yellow
Remove-Item -Path $pfxPath -Force

Write-Host "`n=========================================" -ForegroundColor Green
Write-Host "DEV TLS ZERTIFIKAT FERTIG" -ForegroundColor Green
Write-Host "  cert.pem: $certPathPem" -ForegroundColor Gray
Write-Host "  key.pem:  $keyPathPem" -ForegroundColor Gray
Write-Host "  Hinweis: Zertifikat wurde in CurrentUser\Root installiert." -ForegroundColor Gray
Write-Host "  In clientinfo.xml: <tls>1</tls> + <tls_allow_self_signed>1</tls_allow_self_signed>" -ForegroundColor Gray
Write-Host "=========================================" -ForegroundColor Green

exit 0
