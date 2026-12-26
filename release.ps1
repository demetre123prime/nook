$ErrorActionPreference='Stop'
$env:CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$env:USERPROFILE=/build/home"
cargo build --locked --release -j 5
if ($LASTEXITCODE -ne 0) { throw "Build failed" }
Copy-Item target/release/nook.exe Nook.exe
