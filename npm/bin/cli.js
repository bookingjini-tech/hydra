#!/usr/bin/env node

const { spawn } = require('child_process');
const path = require('path');
const fs = require('fs');

const BINARY_NAME = process.platform === 'win32' ? 'hydra.exe' : 'hydra';
const binaryPath = path.join(__dirname, '..', 'bin', BINARY_NAME);

if (!fs.existsSync(binaryPath)) {
    console.error('Hydra binary not found. Try reinstalling: npm install -g @hotelkite/hydra');
    process.exit(1);
}

const args = process.argv.slice(2);
const child = spawn(binaryPath, args, {
    stdio: 'inherit',
    env: process.env
});

child.on('error', (err) => {
    console.error('Failed to start Hydra:', err.message);
    process.exit(1);
});

child.on('exit', (code) => {
    process.exit(code || 0);
});

// Forward signals
['SIGINT', 'SIGTERM'].forEach(signal => {
    process.on(signal, () => {
        child.kill(signal);
    });
});
