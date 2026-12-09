# Gate RAM profil lite: gagal bila proses postren-server melebihi 350 MB.
param(
    [string]$ProcessName = 'postren-server',
    [int]$LimitMb = 350
)

$proc = Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Sort-Object WorkingSet64 -Descending | Select-Object -First 1
if (-not $proc) {
    Write-Host "FAIL: proses $ProcessName tidak berjalan"
    exit 1
}

$workingSetMb = [math]::Round($proc.WorkingSet64 / 1MB, 1)
$privateMb = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
Write-Host "working_set=${workingSetMb}MB private=${privateMb}MB limit=${LimitMb}MB pid=$($proc.Id)"

if ($workingSetMb -gt $LimitMb) {
    Write-Host "FAIL: working set melebihi batas"
    exit 1
}
Write-Host "PASS: profil lite di bawah batas RAM"
exit 0