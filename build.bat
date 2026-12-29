@echo off
echo [RustCode] Build RustCode.exe (release)...
cargo build --release
if %errorlevel% neq 0 (
    echo Build failed! Install Rust: https://rustup.rs
    pause
    exit /b 1
)
copy /Y target\release\RustCode.exe RustCode.exe
echo Done! Run RustCode.exe
pause