import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

import { APP_BUNDLE, ROOT, run } from './common.mjs';

const DMG_BACKGROUND = path.join(ROOT, 'packages/desktop/src-tauri/dmg/background.png');
const DMG_VOLUME_ICON = path.join(ROOT, 'packages/desktop/src-tauri/icons/icon.icns');

const layout = {
  iconSize: 96,
  textSize: 13,
  positions: {
    [APP_BUNDLE]: [150, 150],
    Applications: [465, 150],
    '.background': [700, 1000],
    '.VolumeIcon.icns': [800, 1000],
  },
};

function finderDmgLayoutScript() {
  return `on run argv
  set diskName to item 1 of argv
  set mountDir to item 2 of argv
  tell application "Finder"
    tell disk diskName
      open
      set containerWindow to container window
      tell containerWindow
        set current view to icon view
        set toolbar visible to false
        set statusbar visible to false
        set the bounds to {100, 100, 760, 548}
      end tell
      set options to the icon view options of containerWindow
      tell options
        set arrangement to not arranged
        set icon size to ${layout.iconSize}
        set text size to ${layout.textSize}
        set background picture to POSIX file (mountDir & "/.background/background.tiff")
      end tell
      ${Object.entries(layout.positions)
        .map(([name, point]) => `set position of item "${name}" to {${point.join(', ')}}`)
        .join('\n      ')}
      close
      open
      delay 1
    end tell
  end tell
end run
`;
}

function attachedDevice(writable, execute) {
  const plist = execute('hdiutil', ['info', '-plist']);
  const { images } = JSON.parse(
    execute('plutil', ['-convert', 'json', '-o', '-', '-'], {
      input: plist,
      stdio: ['pipe', 'pipe', 'pipe'],
    }),
  );
  const canonical = fs.realpathSync(writable);
  const image = images.find(
    (item) => item['image-path'] === canonical || item['image-path'] === path.resolve(writable),
  );
  if (!image) return;
  const device = image['system-entities'].find((entry) =>
    /^\/dev\/disk\d+$/.test(entry['dev-entry']),
  );
  if (!device) throw new Error(`No whole disk for attached image ${writable}`);
  return device['dev-entry'];
}

/** A volume can disappear while its disk still holds the writable image open. */
export function detachDmg(writable, execute = run, wait = () => spawnSync('sleep', ['1'])) {
  let failure;
  for (let attempt = 0; ; attempt += 1) {
    // Look up the image again after every attempt. Disk numbers can be reassigned.
    const device = attachedDevice(writable, execute);
    if (!device) return;
    if (attempt === 5) throw failure ?? new Error(`Image still attached: ${writable} on ${device}`);
    try {
      execute('hdiutil', ['detach', device]);
      failure = undefined;
    } catch (error) {
      failure = error;
      if (attempt < 4) wait();
    }
  }
}

// Verbose output reports Darwin EAGAIN (35) even when the failure text is localized.
const CONVERT_UNAVAILABLE =
  /hdiutil: convert: result: 35$|hdiutil: convert failed - (?:Resource temporarily unavailable|资源暂时不可用)$/m;

/** Compress the detached writable image into the distribution DMG. */
export function convertDmg(
  writable,
  destination,
  execute = run,
  wait = (seconds) => run('sleep', [String(seconds)]),
) {
  const args = [
    'convert',
    writable,
    '-verbose',
    '-format',
    'UDZO',
    '-imagekey',
    'zlib-level=9',
    '-o',
    destination,
  ];
  // The mount point can disappear before the writable image lock is released.
  for (let attempt = 1; ; attempt += 1) {
    try {
      execute('hdiutil', args);
      return;
    } catch (error) {
      if (attempt >= 5 || error.status !== 1 || !CONVERT_UNAVAILABLE.test(error.stderr))
        throw error;
      console.warn(
        `DMG conversion temporarily unavailable, retrying in ${attempt}s (attempt ${attempt + 1}/5)`,
      );
      fs.rmSync(destination, { force: true });
      wait(attempt);
    }
  }
}

export function createDmg(root, app, destination, { volumeName = 'Ossia' } = {}) {
  const staging = path.join(root, 'dmg-root');
  const work = fs.mkdtempSync(path.join(root, 'dmg-work-'));
  const writable = path.join(work, 'writable.dmg');
  const script = path.join(root, 'dmg-layout.applescript');
  let attached = false;
  try {
    fs.rmSync(staging, { recursive: true, force: true });
    fs.rmSync(destination, { force: true });
    fs.mkdirSync(staging, { recursive: true });
    run('ditto', [app, path.join(staging, APP_BUNDLE)]);
    fs.symlinkSync('/Applications', path.join(staging, 'Applications'));
    const backgroundDirectory = path.join(staging, '.background');
    fs.mkdirSync(backgroundDirectory);
    const background = path.join(backgroundDirectory, 'background.tiff');
    run('sips', [
      '-s',
      'format',
      'tiff',
      '-s',
      'dpiWidth',
      '144',
      '-s',
      'dpiHeight',
      '144',
      DMG_BACKGROUND,
      '--out',
      background,
    ]);
    const volumeIcon = path.join(staging, '.VolumeIcon.icns');
    fs.copyFileSync(DMG_VOLUME_ICON, volumeIcon);
    run('SetFile', ['-c', 'icnC', volumeIcon]);
    run('chflags', ['hidden', volumeIcon]);
    run('hdiutil', [
      'create',
      '-volname',
      volumeName,
      '-srcfolder',
      staging,
      '-ov',
      '-format',
      'UDRW',
      '-fs',
      'HFS+',
      writable,
    ]);
    try {
      attached = true;
      const output = run('hdiutil', [
        'attach',
        '-mountrandom',
        '/Volumes',
        '-readwrite',
        '-noverify',
        '-noautoopen',
        '-nobrowse',
        writable,
      ]);
      const mounted = output
        .split(/\r?\n/)
        .flatMap((line) => line.split('\t'))
        .map((part) => part.trim())
        .find((part) => part.startsWith('/Volumes/'));
      if (!mounted) throw new Error('hdiutil did not report a DMG mount point');
      run('SetFile', ['-a', 'C', mounted]);
      if (process.env.OSSIA_DMG_PYTHON) {
        run(process.env.OSSIA_DMG_PYTHON, [
          'scripts/package/dmg-layout.py',
          mounted,
          JSON.stringify(layout),
        ]);
      } else {
        fs.writeFileSync(script, finderDmgLayoutScript());
        run('osascript', [script, path.basename(mounted), mounted]);
        for (let attempt = 0; attempt < 50; attempt += 1) {
          if (fs.existsSync(path.join(mounted, '.DS_Store'))) break;
          spawnSync('sleep', ['0.1']);
        }
      }
      if (!fs.existsSync(path.join(mounted, '.DS_Store'))) {
        throw new Error('Finder did not persist the DMG window layout');
      }
    } finally {
      detachDmg(writable);
      attached = false;
    }
    convertDmg(writable, destination);
  } finally {
    fs.rmSync(staging, { recursive: true, force: true });
    if (!attached) fs.rmSync(work, { recursive: true, force: true });
    fs.rmSync(script, { force: true });
  }
}
