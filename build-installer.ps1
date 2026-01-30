# ArcVyn Studio Build & Installer Script

Write-Host "🔨 Building ArcVyn Studio..." -ForegroundColor Cyan
cargo build --release

if ($LASTEXITCODE -ne 0) {
    Write-Host "❌ Build failed!" -ForegroundColor Red
    exit 1
}

Write-Host "✅ Build successful!" -ForegroundColor Green

# Check if NSIS is installed
$nsisPath = "C:\Program Files (x86)\NSIS\makensis.exe"
$nsisPath64 = "C:\Program Files\NSIS\makensis.exe"

if (Test-Path $nsisPath) {
    $nsis = $nsisPath
} elseif (Test-Path $nsisPath64) {
    $nsis = $nsisPath64
} else {
    Write-Host "⚠️  NSIS not found. Installing NSIS..." -ForegroundColor Yellow
    Write-Host "Please download and install NSIS from: https://nsis.sourceforge.io/Download" -ForegroundColor Yellow
    Write-Host "Then run this script again." -ForegroundColor Yellow
    exit 1
}

Write-Host "📦 Creating installer with NSIS..." -ForegroundColor Cyan
& $nsis installer.nsi

if ($LASTEXITCODE -eq 0) {
    Write-Host "✅ Installer created: ArcVyn-Studio-Setup.exe" -ForegroundColor Green
    Write-Host "📍 Location: $(Get-Location)\ArcVyn-Studio-Setup.exe" -ForegroundColor Green
} else {
    Write-Host "❌ Installer creation failed!" -ForegroundColor Red
    exit 1
}
