/**
 * Test script - copies local Rust binary to npm/bin for local testing
 * 
 * Usage:
 *   1. Build Rust: cargo build --release
 *   2. Run this: node npm/scripts/test-local.js
 *   3. Test CLI: node npm/bin/cli.js
 */

const fs = require('fs');
const path = require('path');

const isWindows = process.platform === 'win32';
const binaryName = isWindows ? 'hydra.exe' : 'hydra';

const sourcePath = path.join(__dirname, '..', '..', 'target', 'release', binaryName);
const destDir = path.join(__dirname, '..', 'bin');
const destPath = path.join(destDir, binaryName);

if (!fs.existsSync(sourcePath)) {
    console.error('Binary not found. Run: cargo build --release');
    process.exit(1);
}

if (!fs.existsSync(destDir)) {
    fs.mkdirSync(destDir, { recursive: true });
}

fs.copyFileSync(sourcePath, destPath);

if (!isWindows) {
    fs.chmodSync(destPath, 0o755);
}

console.log(`Copied ${sourcePath} -> ${destPath}`);
console.log('');
console.log('Test with:');
console.log('  node npm/bin/cli.js');
console.log('');
console.log('Or link globally:');
console.log('  cd npm && npm link');
console.log('  hydra-dev');
