import { execFileSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync } from 'node:fs'
import process from 'node:process'
import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'
import { parseEnv } from 'node:util'

const args = process.argv.slice(2)
const command = args[0]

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

  const suffix = triple.includes('windows') ? '.exe' : ''
  const output = join(
    'src-tauri',
    'target',
    triple,
    debug ? 'debug' : 'release',
    'inote-mcp' + suffix,
  )

  execFileSync(
    'cargo',
    [
      'build',
      '--locked',
      '--manifest-path',
      'src-tauri/mcp/Cargo.toml',
      '--target',
      triple,
      '--target-dir',
      'src-tauri/target',
      ...(debug ? [] : ['--release']),
    ],
    { stdio: 'inherit' },
  )
  mkdirSync('src-tauri/binaries', { recursive: true })
  copyFileSync(output, 'src-tauri/binaries/inote-mcp-' + triple + suffix)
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
