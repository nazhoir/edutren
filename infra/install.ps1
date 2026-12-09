# Pemasang satu perintah untuk Postren self-hosted (Windows + Podman).
# Jalankan dari PowerShell:  .\infra\install.ps1
$ErrorActionPreference = 'Stop'
$infra = $PSScriptRoot
$envFile = Join-Path $infra '.env'

if (-not (Get-Command podman -ErrorAction SilentlyContinue)) {
    throw 'Podman belum terpasang. Unduh dari https://podman-desktop.io/ lalu jalankan skrip ini lagi.'
}
if (-not (podman machine list --format '{{.Running}}' | Select-String 'true')) {
    podman machine start | Out-Null
}

$provider = Get-Command docker-compose -ErrorAction SilentlyContinue
if (-not $provider) {
    $tools = Join-Path $infra 'tools'
    New-Item -ItemType Directory -Force -Path $tools | Out-Null
    $exe = Join-Path $tools 'docker-compose.exe'
    if (-not (Test-Path $exe)) {
        Write-Host 'Mengunduh Compose provider...'
        curl.exe -sL -o $exe 'https://github.com/docker/compose/releases/latest/download/docker-compose-windows-x86_64.exe'
    }
    $env:PATH = "$tools;$env:PATH"
}

if (-not (Test-Path $envFile)) {
    function New-Secret { [guid]::NewGuid().ToString('N') + [guid]::NewGuid().ToString('N') }
    @(
        'POSTGRES_USER=postren'
        'POSTGRES_PASSWORD=' + (New-Secret)
        'POSTGRES_DB=postren'
        'POSTGRES_PORT=5434'
        'APP_PORT=8080'
        'WEB_PORT=3000'
        'DATABASE_MAX_CONNECTIONS=20'
        'JWT_ACCESS_SECRET=' + (New-Secret)
        'JWT_REFRESH_SECRET=' + (New-Secret)
        'CORS_ALLOWED_ORIGINS=http://localhost:3000'
    ) | Set-Content -Path $envFile -Encoding ASCII
    Write-Host "Rahasia acak dibuat di $envFile"
}

$port = (Select-String -Path $envFile -Pattern '^APP_PORT=(.+)$').Matches.Groups[1].Value.Trim()
$webPort = '3000'
$webLine = Select-String -Path $envFile -Pattern '^WEB_PORT=(.+)$'
if ($webLine) { $webPort = $webLine.Matches.Groups[1].Value.Trim() }

# Bundel offline: image sudah ikut di zip, tidak perlu build dari sumber.
$bundle = Join-Path $infra 'postren-image.tar'
$offline = Test-Path $bundle
if ($offline) {
    & podman image exists postren-selfhosted-api:latest
    if ($LASTEXITCODE -ne 0) {
        Write-Host 'Memuat image Postren...'
        podman load -i $bundle | Out-Null
    }
}

Push-Location $infra
try {
    if ($offline) {
        podman compose -f docker-compose.selfhosted.yml --env-file .env up -d
    } else {
        podman compose -f docker-compose.selfhosted.yml --env-file .env up -d --build
    }
} finally {
    Pop-Location
}

Write-Host 'Menunggu API siap (maksimal 5 menit)...'
$ready = $false
for ($i = 0; $i -lt 60; $i++) {
    try {
        $code = curl.exe -s -o NUL -w '%{http_code}' "http://127.0.0.1:$port/health/ready"
        if ($code -eq '200') { $ready = $true; break }
    } catch {}
    Start-Sleep -Seconds 5
}
if (-not $ready) { throw "API belum siap. Periksa: podman compose -f infra/docker-compose.selfhosted.yml logs api" }

Write-Host 'Menunggu web siap (maksimal 3 menit)...'
$webReady = $false
for ($i = 0; $i -lt 36; $i++) {
    $code = curl.exe -s -o NUL -w '%{http_code}' "http://127.0.0.1:$webPort/login"
    if ($code -eq '200') { $webReady = $true; break }
    Start-Sleep -Seconds 5
}
if (-not $webReady) { throw "Web belum siap. Periksa: podman compose -f infra/docker-compose.selfhosted.yml logs web" }

Write-Host ''
Write-Host 'Postren siap dipakai.'
Write-Host "1. Buka   http://localhost:$webPort"
Write-Host '2. Daftar akun admin, buat Yayasan/Lembaga.'
Write-Host '3. Buka menu Apps untuk memasang atau melepas modul (tanpa akses server).'
