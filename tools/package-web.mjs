// Keep Render builds small by packaging the matching wasm-bindgen pair.
import { readFileSync, mkdirSync, writeFileSync, copyFileSync } from 'node:fs'
import { gzipSync } from 'node:zlib'
import { homedir } from 'node:os'

const wasm = readFileSync('client/dist/client_bg.wasm')
// Hide local Cargo paths in panic messages without changing byte offsets.
const home = Buffer.from(homedir())
if (home.length > 3) {
  for (let i = wasm.indexOf(home); i !== -1; i = wasm.indexOf(home, i + home.length)) {
    wasm.fill(95, i, i + home.length)
  }
}
if (!WebAssembly.validate(wasm)) throw new Error('Invalid browser build')
mkdirSync('web', { recursive: true })
copyFileSync('client/dist/client.js', 'web/client.js')
writeFileSync('web/client_bg.wasm.gz', gzipSync(wasm, { level: 9 }))
