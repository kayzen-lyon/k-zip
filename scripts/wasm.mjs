// Compile le moteur en WebAssembly vers packages/moteur/pkg.
// Demande : rustup target add wasm32-unknown-unknown ; wasm-bindgen de la même version
// que Cargo.lock, dans le PATH ou dans WASM_BINDGEN.
import { spawnSync } from 'node:child_process'
import { existsSync, statSync } from 'node:fs'
import { resolve } from 'node:path'

const ROOT = resolve(import.meta.dirname, '..')
const run = (cmd, args) => {
  const done = spawnSync(cmd, args, { cwd: ROOT, stdio: 'inherit' })
  if (done.status !== 0) {
    process.stderr.write(`${cmd} a échoué${done.error ? ` : ${done.error.message}` : ''}\n`)
    process.exit(1)
  }
}

run('cargo', ['build', '--profile', 'wasm', '-p', 'kzip-wasm', '--target', 'wasm32-unknown-unknown'])
const target = process.env.CARGO_TARGET_DIR ?? resolve(ROOT, 'target')
const out = resolve(ROOT, 'packages/moteur/pkg')
run(process.env.WASM_BINDGEN ?? 'wasm-bindgen', [
  '--target', 'web', '--out-dir', out, resolve(target, 'wasm32-unknown-unknown/wasm/kzip_wasm.wasm'),
])
const file = resolve(out, 'kzip_wasm_bg.wasm')
if (!existsSync(file)) process.exit(1)
process.stdout.write(`Moteur : ${(statSync(file).size / 1024 / 1024).toFixed(2)} Mo\n`)
