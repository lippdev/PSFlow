param(
    [Parameter(Mandatory)][string]$Destination,
    [string]$SourceArchive,
    [string]$ControllerArchive
)
$ErrorActionPreference = 'Stop'
$Destination = [IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $Destination) { throw 'Choose a new directory for the engine.' }
New-Item -ItemType Directory -Path $Destination | Out-Null
function Get-VerifiedArchive($Version, $Archive, $Sha256) {
    $fileName = "Veyra-$Version-source.zip"
    if (!$Archive) {
        $Archive = Join-Path $Destination $fileName
        Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/Likely7/Veyra-NRVideo/releases/download/v$Version-sources/$fileName" -OutFile $Archive
    }
    if ((Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash -ne $Sha256) {
        throw "SHA-256 mismatch: $fileName"
    }
    (Resolve-Path -LiteralPath $Archive).Path
}
$SourceArchive = Get-VerifiedArchive '2.2.2' $SourceArchive '0d805ca93d919e580ac31dd6c8ff1a30a8c0db764913690354dc603b7ae77ef9'
$ControllerArchive = Get-VerifiedArchive '2.2.1' $ControllerArchive '463e2b2d4e7c986ebe429c95e24b933aca6d0c09fc17c76cb0d275b800948e58'
Expand-Archive -LiteralPath $SourceArchive -DestinationPath $Destination
$engine = Join-Path $Destination 'Veyra-2.2.2-source'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead($ControllerArchive)
try {
    foreach ($file in 'src/remoteplay/ControllerInput.cpp', 'include/veyra/remoteplay/ControllerInput.h') {
        $entry = $zip.GetEntry("Veyra-2.2.1-source/$file")
        if (!$entry) { throw "Missing controller file: $file" }
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $engine $file), $true)
    }
} finally {
    $zip.Dispose()
}
foreach ($patch in 'remote-vfg.patch', 'remote-sr.patch', 'remoteplay-portability.patch', 'amd-anti-lag.patch', 'native-aa.patch') {
    git -C $engine apply --whitespace=error (Join-Path $PSScriptRoot $patch)
    if ($LASTEXITCODE) { throw "Could not apply $patch to the engine." }
}
$engine
