# Loads the emulator core melonDS DS (GPL-3.0, https://github.com/JesseTG/melonds-ds) and checks it.
$ErrorActionPreference = "Stop"
$version = "v1.4.0"
$sum = "f03af0318fee91a83880f438b369a1368fea6b5c1524a09dde849ca8fa68603f"
$vendor = Join-Path $PSScriptRoot "..\vendor"
$zip = Join-Path $env:TEMP "melondsds-$version.zip"
Invoke-WebRequest "https://github.com/JesseTG/melonds-ds/releases/download/$version/melondsds_libretro-win32-x86_64-Release.zip" -OutFile $zip -UseBasicParsing
if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $sum) { throw "The download is not the file we know." }
$out = Join-Path $env:TEMP "melondsds-$version"
Expand-Archive $zip $out -Force
New-Item -ItemType Directory -Force $vendor | Out-Null
Copy-Item (Get-ChildItem $out -Recurse -Include melondsds_libretro.dll, melondsds-LICENSE.txt).FullName $vendor
"vendor\melondsds_libretro.dll is ready."

# The free game Delve by Michal Pandyra (MIT, https://github.com/pandymic/delve-nds). It comes with the app.
$games = New-Item -ItemType Directory -Force (Join-Path $vendor "games")
Invoke-WebRequest "https://github.com/pandymic/delve-nds/releases/download/v2.5.1/delve-v2.5.1.nds" -OutFile "$games\Delve.nds" -UseBasicParsing
if ((Get-FileHash "$games\Delve.nds" -Algorithm SHA256).Hash -ne "4957cf1c4094c66fbf898c1da2fe15a016a7ce2fa84840545340c185ba386815") { throw "This is not the Delve we know." }
Invoke-WebRequest "https://raw.githubusercontent.com/pandymic/delve-nds/v2.5.1/LICENSE" -OutFile "$games\Delve-LICENSE.txt" -UseBasicParsing
"vendor\games\Delve.nds is ready."
