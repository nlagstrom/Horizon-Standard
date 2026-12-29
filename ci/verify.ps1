param([string]$Folder, [string[]]$Files, [switch]$Signed)
$ErrorActionPreference = 'Stop'
$version = (Get-Content Cargo.toml | Select-String '^version = "([^"]+)"$').Matches[0].Groups[1].Value
foreach ($file in $Files) {
    $item = Get-Item -LiteralPath (Join-Path $Folder $file)
    $info = $item.VersionInfo
    if ($info.ProductName -cne 'Horizon Standard' -or $info.ProductVersion -cne $version -or $info.FileVersion -cne $version) {
        throw "Unexpected metadata in $file"
    }
    if ($Signed) {
        $sig = Get-AuthenticodeSignature -LiteralPath $item.FullName
        if ($sig.Status -ne 'Valid' -or !$sig.TimeStamperCertificate -or
            $sig.SignerCertificate.GetNameInfo('SimpleName', $false) -cne 'SignPath Foundation') {
            throw "Missing or unexpected timestamped SignPath signature on $file"
        }
    }
    Write-Host "$file $version verified"
}
