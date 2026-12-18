# Prepare an unpacked Windows development package. No registration or installation.
[CmdletBinding()]
param([string]$Executable = "$PSScriptRoot\..\target\release\ember.exe")

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath "$PSScriptRoot\..").Path
$stage = Join-Path $root 'target\package'
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Copy-Item -LiteralPath $Executable -Destination "$stage\ember.exe" -Force
Copy-Item -LiteralPath "$root\packaging\AppxManifest.xml" -Destination $stage -Force
Add-Type -AssemblyName System.Drawing
$image = [System.Drawing.Image]::FromFile("$root\assets\ember-spirit.png")
try {
    foreach ($entry in @{Store=50; Tile=150; Icon=44}.GetEnumerator()) {
        $bitmap = [System.Drawing.Bitmap]::new($image, $entry.Value, $entry.Value)
        try {
            $bitmap.Save("$stage\$($entry.Key).png", [System.Drawing.Imaging.ImageFormat]::Png)
        } finally { $bitmap.Dispose() }
    }
} finally { $image.Dispose() }
Write-Output $stage
