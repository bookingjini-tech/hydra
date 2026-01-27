const https = require('https');
const fs = require('fs');
const path = require('path');

const VERSION = require('../package.json').version;
const REPO = 'bookingjini-tech/hydra'; // TODO: Update with actual repo

const PLATFORMS = {
    'darwin-x64': 'hydra-darwin-x64',
    'darwin-arm64': 'hydra-darwin-arm64',
    'linux-x64': 'hydra-linux-x64',
    'linux-arm64': 'hydra-linux-arm64',
    'win32-x64': 'hydra-windows-x64.exe',
};

function getPlatformKey() {
    return `${process.platform}-${process.arch}`;
}

function getBinaryName() {
    const key = getPlatformKey();
    const name = PLATFORMS[key];
    if (!name) {
        console.error(`Unsupported platform: ${key}`);
        console.error(`Supported platforms: ${Object.keys(PLATFORMS).join(', ')}`);
        process.exit(1);
    }
    return name;
}

function getDownloadUrl() {
    const binaryName = getBinaryName();
    return `https://github.com/${REPO}/releases/download/v${VERSION}/${binaryName}`;
}

function download(url, dest) {
    return new Promise((resolve, reject) => {
        const file = fs.createWriteStream(dest);
        
        const request = (url) => {
            https.get(url, (response) => {
                if (response.statusCode === 302 || response.statusCode === 301) {
                    request(response.headers.location);
                    return;
                }
                
                if (response.statusCode !== 200) {
                    reject(new Error(`Download failed: ${response.statusCode}`));
                    return;
                }
                
                response.pipe(file);
                file.on('finish', () => {
                    file.close();
                    resolve();
                });
            }).on('error', (err) => {
                fs.unlink(dest, () => {});
                reject(err);
            });
        };
        
        request(url);
    });
}

async function install() {
    const binDir = path.join(__dirname, '..', 'bin');
    const binaryName = process.platform === 'win32' ? 'hydra.exe' : 'hydra';
    const binaryPath = path.join(binDir, binaryName);
    
    if (!fs.existsSync(binDir)) {
        fs.mkdirSync(binDir, { recursive: true });
    }
    
    if (fs.existsSync(binaryPath)) {
        console.log('Hydra binary already exists, skipping download.');
        return;
    }
    
    const url = getDownloadUrl();
    console.log(`Downloading Hydra for ${getPlatformKey()}...`);
    
    try {
        await download(url, binaryPath);
        
        if (process.platform !== 'win32') {
            fs.chmodSync(binaryPath, 0o755);
        }
        
        console.log('Hydra installed successfully!');
        console.log('Run: npx @hotelkite/hydra');
    } catch (err) {
        console.error('Failed to download Hydra binary:', err.message);
        console.error('');
        console.error('You can build from source instead:');
        console.error('  git clone https://github.com/' + REPO);
        console.error('  cd hydra && cargo build --release');
        process.exit(1);
    }
}

install();
