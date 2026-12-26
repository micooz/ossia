// Forward development activations to the running checkout without starting another app.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const script = fileURLToPath(import.meta.url);
const root = path.resolve(path.dirname(script), '../../..');
const register =
  '/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister';

/** Only explicit local files and the development import scheme can be forwarded. */
export function activationUrl(value) {
  if (path.isAbsolute(value) && path.extname(value).toLowerCase() === '.ossia') {
    return pathToFileURL(value).href;
  }
  if (value.startsWith('ossia-dev://import/')) return value.replace('ossia-dev:', 'ossia:');
  throw new Error('Expected a local .ossia file or an ossia-dev import link');
}

/** Resolve the checkout's desktop socket, including Windows named pipes. */
export function desktopEndpoint(home, { runtime, endpoint }, platform = process.platform) {
  if (platform === 'win32') {
    if (
      !path.win32.isAbsolute(runtime.home) ||
      path.win32.relative(home, runtime.home) !== '' ||
      !/^\\\\\.\\pipe\\ossia-[0-9a-f]{64}$/.test(endpoint)
    ) {
      throw new Error('Unexpected Windows development library or pipe');
    }
  } else if (runtime.home !== home) throw new Error('Unexpected development library');
  return endpoint + '.desktop';
}

/** Send the same length-prefixed open request as the native single-instance client. */
async function forward(value) {
  const bytes = Buffer.from(activationUrl(value));
  if (bytes.length > 65536) throw new Error('Invalid activation length');
  const home = path.join(fs.realpathSync.native(root), '.ossia');
  if (fs.lstatSync(home).isSymbolicLink()) throw new Error('Unexpected development library link');
  const discovery = JSON.parse(fs.readFileSync(path.join(home, 'run/runtime.json'), 'utf8'));
  // Use the existing desktop activation socket, never launch a second backend.
  const client = net.createConnection(desktopEndpoint(home, discovery));
  client.setTimeout(5000, () => client.destroy(new Error('Ossia Dev did not respond')));
  const header = Buffer.alloc(9);
  header.write('open\n');
  header.writeUInt32BE(bytes.length, 5);
  client.write(Buffer.concat([header, bytes]));
  let reply = '';
  for await (const block of client) reply += block;
  if (reply !== 'ok') throw new Error('Start pnpm dev:desktop first');
}

/** Keep registration in a separate process so launcher crashes close its input. */
export function windowsHandlerCommand() {
  const source = fs.readFileSync(new URL('./dev-activation-windows.ps1', import.meta.url), 'utf8');
  return [
    'powershell.exe',
    ['-NoProfile', '-NonInteractive', '-Command', source],
    {
      windowsHide: true,
      stdio: ['pipe', 'pipe', 'pipe'],
      env: {
        ...process.env,
        OSSIA_DEV_CLASSES: 'Software\\Classes',
        // Windows Shell substitutes the URL directly. Never pass it through cmd or PowerShell.
        OSSIA_DEV_OPEN_COMMAND: `"${process.execPath}" "${script}" --url "%1"`,
      },
    },
  ];
}

/** Register only ossia-dev for the lifetime of this development command. */
export function registerDevelopmentHandler() {
  const parent = path.join(root, 'target');
  fs.mkdirSync(parent, { recursive: true });
  const temp = fs.mkdtempSync(path.join(parent, 'dev-open-'));
  const app = path.join(temp, 'Ossia Dev.app');
  const cleanup = () => {
    if (fs.existsSync(app)) {
      try {
        execFileSync(register, ['-u', app], { stdio: 'ignore' });
      } catch {
        /* Removing the temporary app also invalidates its registration. */
      }
    }
    fs.rmSync(temp, { recursive: true, force: true });
  };
  process.once('exit', cleanup);
  const relay = `
    on forwardValue(v)
      do shell script (quoted form of ${JSON.stringify(process.execPath)} & " " & quoted form of ${JSON.stringify(script)} & " " & quoted form of v)
    end forwardValue
    on open location u
      if u starts with "ossia-dev://import/" then my forwardValue(u)
    end open location
    on open itemsToOpen
      repeat with f in itemsToOpen
        my forwardValue(POSIX path of f)
      end repeat
    end open
  `;
  execFileSync('/usr/bin/osacompile', ['-o', app, '-e', relay]);
  const plist = path.join(app, 'Contents/Info.plist');
  const set = (key, value) =>
    execFileSync('/usr/bin/plutil', ['-replace', key, '-json', JSON.stringify(value), plist]);
  set('CFBundleIdentifier', 'dev.ossia.desktop.activation');
  set('CFBundleDocumentTypes', []);
  set('LSUIElement', true);
  set('CFBundleURLTypes', [{ CFBundleURLName: 'Ossia Dev', CFBundleURLSchemes: ['ossia-dev'] }]);
  execFileSync('/usr/bin/codesign', ['--force', '--sign', '-', app], { stdio: 'pipe' });
  execFileSync(register, ['-f', app]);
  console.log('Open a file in the running development app: open -a "' + app + '" <file.ossia>');
}

if (process.argv[1] === script) {
  const args = process.argv.slice(2);
  if (process.platform === 'win32') {
    if (args.length !== 2 || args[0] !== '--url' || !args[1].startsWith('ossia-dev://import/')) {
      throw new Error('Expected one development import link');
    }
    await forward(args[1]);
  } else {
    await forward(args[0]);
  }
}
