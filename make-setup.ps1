# Makes the setup file: the fast build under the name that starts the setup.
# Run it in this folder.  It's written to installer\PDM-Setup.exe
cargo build --release
if ($LASTEXITCODE -eq 0) {
    New-Item -ItemType Directory -Force installer | Out-Null
    Copy-Item target\release\parallel-download-manager.exe installer\PDM-Setup.exe -Force
}
