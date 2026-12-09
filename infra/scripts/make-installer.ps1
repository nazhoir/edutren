# Membuat bundel pemasang offline: image API + web, Compose, dan install.ps1 dalam satu zip.
# Jalankan dari root repo:  .\infra\scripts\make-installer.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$infra = Join-Path $root 'infra'
$stage = Join-Path $root 'dist\postren-installer'
$zip = Join-Path $root 'dist\postren-installer.zip'

function Ensure-Image([string]$tag, [string]$dockerfile) {
    & podman image exists $tag
    if ($LASTEXITCODE -eq 0) { return }
    podman build --format docker -t $tag -f (Join-Path $infra $dockerfile) $root
    if ($LASTEXITCODE -ne 0) { throw "Build $tag gagal." }
}

Ensure-Image 'postren-selfhosted-api:latest' 'Dockerfile.backend'
Ensure-Image 'postren-selfhosted-web:latest' 'Dockerfile.web'

if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
podman save -o (Join-Path $stage 'postren-image.tar') postren-selfhosted-api:latest postren-selfhosted-web:latest
if ($LASTEXITCODE -ne 0) { throw 'podman save gagal.' }

Copy-Item "$infra\install.ps1" $stage
Copy-Item "$infra\docker-compose.selfhosted.yml" $stage
@'
POSTREN - PEMASANG OFFLINE
1. Pasang Podman Desktop: https://podman-desktop.io/
2. Ekstrak zip ini ke folder mana pun.
3. Klik kanan install.ps1 -> Run with PowerShell.
4. Buka http://localhost:3000, daftar akun admin, buat Yayasan/Lembaga.
5. Menu Apps: pasang/lepas modul kapan saja tanpa akses server.

Butuh: Windows 10/11 64-bit, RAM >= 4 GB, disk >= 8 GB.
Database, JWT, dan port diatur otomatis di .env (rahasia acak dibuat sekali).
API tetap tersedia di http://localhost:8080 (dokumentasi: /docs).
'@ | Set-Content (Join-Path $stage 'BACA-SAYA.txt') -Encoding ASCII

if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
$mb = [math]::Round((Get-Item $zip).Length / 1MB, 1)
Write-Host "Bundel siap: $zip ($mb MB)"
