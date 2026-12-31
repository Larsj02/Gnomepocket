# Builds the core for Game Gear and Master System from the source of Gearsystem, but without its FM chip (see emu2413.h). Needs Visual Studio with C++.
$ErrorActionPreference = "Stop"
$commit = "c7053efaeaa5194eabb02404ff03d4c109a2bfd1"
$vendor = Join-Path $PSScriptRoot "..\..\vendor"
$work = Join-Path $env:TEMP "gearsystem-$($commit.Substring(0, 7))"
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $work, $vendor | Out-Null
Invoke-WebRequest "https://github.com/drhelius/Gearsystem/archive/$commit.zip" -OutFile "$work\source.zip" -UseBasicParsing
Expand-Archive "$work\source.zip" $work
$source = "$work\Gearsystem-$commit"
Remove-Item "$source\src\audio\emu2413\*"
Copy-Item "$PSScriptRoot\emu2413.*" "$source\src\audio\emu2413"

# The list of files is the one of its Makefile.
$files = [regex]::Matches((Get-Content "$source\platforms\libretro\Makefile.common" -Raw), '\$\((\w+)_DIR\)/(\S+\.c(?:pp)?)') | ForEach-Object {
    @{ SOURCE = "src"; CORE = "platforms\libretro"; DEPS = "platforms\shared\dependencies" }[$_.Groups[1].Value] + "\" + $_.Groups[2].Value.Replace("/", "\")
}
$options = '/nologo /c /MP /O2 /MT /EHsc /GL /Brepro /utf-8 /w /DNDEBUG /DNOMINMAX /DGS_DISABLE_DISASSEMBLER /DGS_DISABLE_VGMRECORDER /D__LIBRETRO__ /DMINIZ_NO_TIME', "/DEMULATOR_BUILD=\`"3.9.28-$($commit.Substring(0, 7))-no-fm\`"", '/Isrc /Iplatforms\libretro /Iplatforms\shared\dependencies /Iplatforms\shared\dependencies\miniz'
Set-Content "$source\files.txt" ($options + $files) -Encoding ascii
$studio = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
Set-Content "$source\make.cmd" -Encoding ascii @"
@call "$studio\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
@cd /d "%~dp0"
@cl @files.txt || exit /b 1
@link /nologo /DLL /LTCG /Brepro /OUT:gearsystem_libretro.dll *.obj || exit /b 1
"@
cmd /c "$source\make.cmd"
if ($LASTEXITCODE) { throw "The build failed." }
Copy-Item "$source\gearsystem_libretro.dll" $vendor
Remove-Item $work -Recurse -Force
"vendor\gearsystem_libretro.dll is ready."
