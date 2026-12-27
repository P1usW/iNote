import { execFileSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync } from 'node:fs'
import process from 'node:process'
import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'
import { parseEnv } from 'node:util'

const args = process.argv.slice(2)
const command = args[0]

function buildMcp(target, debug) {
  const suffix = target.includes('windows') ? '.exe' : ''
  const output = join(
    'src-tauri',
    'target',
    target,
    debug ? 'debug' : 'release',
    'inote-mcp' + suffix,
  )
  const binary = 'src-tauri/binaries/inote-mcp-' + target + suffix

  execFileSync(
    'cargo',
    [
      'build',
      '--locked',
      '--manifest-path',
      'src-tauri/mcp/Cargo.toml',
      '--target',
      target,
      '--target-dir',
      'src-tauri/target',
      ...(debug ? [] : ['--release']),
    ],
    { stdio: 'inherit' },
  )
  copyFileSync(output, binary)

  return binary
}

if (['dev', 'build', 'bundle'].includes(command)) {
  const debug = command === 'dev' ? !args.includes('--release') : args.includes('--debug')
  const targetArg = args.findIndex((a) => a === '--target' || a === '-t')
  const triple =
    targetArg >= 0
      ? args[targetArg + 1]
      : args.find((a) => a.startsWith('--target='))?.slice(9) ||
        execFileSync('rustc', ['--print', 'host-tuple'], { encoding: 'utf8' }).trim()

  if (!/^[a-zA-Z0-9_]+(-[a-zA-Z0-9_]+)+$/.test(triple)) {
    throw Error('A Rust target triple is required for the iNote MCP server')
  }

  mkdirSync('src-tauri/binaries', { recursive: true })

  if (triple.endsWith('-apple-darwin')) {
    const config = JSON.parse(readFileSync('src-tauri/tauri.macos.conf.json', 'utf8'))

    process.env.MACOSX_DEPLOYMENT_TARGET ??= config.bundle.macOS.minimumSystemVersion
  }

  if (triple === 'universal-apple-darwin') {
    // tauri-build needs each native sidecar. The bundler needs the combined one.
    const arm = buildMcp('aarch64-apple-darwin', debug)
    const intel = buildMcp('x86_64-apple-darwin', debug)

    execFileSync(
      'lipo',
      ['-create', arm, intel, '-output', 'src-tauri/binaries/inote-mcp-' + triple],
      { stdio: 'inherit' },
    )
  } else {
    buildMcp(triple, debug)
  }

  args.splice(
    1,
    0,
    '--config',
    JSON.stringify({ bundle: { externalBin: ['binaries/inote-mcp'] } }),
  )
}

if (command === 'dev' && existsSync('.env')) {
  const local = parseEnv(readFileSync('.env', 'utf8'))

  for (const name of ['INOTE_GITHUB_CLIENT_ID', 'INOTE_GITHUB_APP_SLUG']) {
    if (local[name] !== undefined) {
      process.env[name] ??= local[name]
    }
  }
}

const cli = join(
  dirname(createRequire(import.meta.url).resolve('@tauri-apps/cli/package.json')),
  'tauri.js',
)

execFileSync(process.execPath, [cli, ...args], { stdio: 'inherit' })
