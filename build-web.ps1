$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
cargo build --locked --release -p client --target wasm32-unknown-unknown
if ($LASTEXITCODE) { throw "Client build failed" }
$bindgen = if (Test-Path target/webtools/wasm-bindgen.exe) { "target/webtools/wasm-bindgen.exe" } else { "wasm-bindgen" }
& $bindgen --target web --no-typescript --out-dir client/dist target/wasm32-unknown-unknown/release/client.wasm
if ($LASTEXITCODE) { throw "Packaging failed" }
Copy-Item client/index.html client/dist/index.html
$raw = [IO.File]::OpenRead("$PSScriptRoot/client/dist/client_bg.wasm")
$output = [IO.File]::Create("$PSScriptRoot/client/dist/client_bg.wasm.gz")
$gzip = [IO.Compression.GzipStream]::new($output, [IO.Compression.CompressionLevel]::Optimal)
try { $raw.CopyTo($gzip) } finally { $gzip.Dispose(); $output.Dispose(); $raw.Dispose() }
cargo build --locked -p server
if ($LASTEXITCODE) { throw "Server build failed" }
