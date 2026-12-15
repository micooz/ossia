import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

import { APP_BUNDLE, ROOT, run } from './common.mjs';

const DMG_BACKGROUND = path.join(ROOT, 'packages/desktop/src-tauri/dmg/background.png');
const DMG_VOLUME_ICON = path.join(ROOT, 'packages/desktop/src-tauri/icons/icon.icns');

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
        set icon size to 96
        set text size to 13
        set background picture to POSIX file (mountDir & "/.background/background.tiff")
      end tell
      set position of item "${APP_BUNDLE}" to {150, 150}
      set position of item "Applications" to {465, 150}
      set position of item ".background" to {700, 1000}
      set position of item ".VolumeIcon.icns" to {800, 1000}
      close
      open
      delay 1
    end tell
  end tell
end run
`;
}

/** Detach the Finder volume before converting the writable image. */
export function detachDmg(mount, execute = run, wait = () => spawnSync('sleep', ['1'])) {
  for (let attempt = 0; attempt < 5; attempt += 1) {
    try {
      execute('hdiutil', ['detach', mount]);
      return;
    } catch (error) {
      // A previous detach can finish while hdiutil is reporting a failure.
      if (error.status === 1 && !fs.statSync(mount, { throwIfNoEntry: false })) return;
      if (attempt === 4) throw error;
      wait();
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
  const writable = path.join(root, 'dmg-writable.dmg');
  const script = path.join(root, 'dmg-layout.applescript');
  let mounted;
  try {
    fs.rmSync(staging, { recursive: true, force: true });
    fs.rmSync(writable, { force: true });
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
    const attached = run('hdiutil', [
      'attach',
      '-mountrandom',
      '/Volumes',
      '-readwrite',
      '-noverify',
      '-noautoopen',
      '-nobrowse',
      writable,
    ]);
    mounted = attached
      .split(/\r?\n/)
      .flatMap((line) => line.split('\t'))
      .map((part) => part.trim())
      .find((part) => part.startsWith('/Volumes/'));
    if (!mounted) throw new Error('hdiutil did not report a DMG mount point');
    run('SetFile', ['-a', 'C', mounted]);
    fs.writeFileSync(script, finderDmgLayoutScript());
    run('osascript', [script, path.basename(mounted), mounted]);
    for (let attempt = 0; attempt < 50; attempt += 1) {
      if (fs.existsSync(path.join(mounted, '.DS_Store'))) break;
      spawnSync('sleep', ['0.1']);
    }
    if (!fs.existsSync(path.join(mounted, '.DS_Store'))) {
      throw new Error('Finder did not persist the DMG window layout');
    }
    detachDmg(mounted);
    mounted = undefined;
    convertDmg(writable, destination);
  } finally {
    if (mounted) {
      try {
        run('hdiutil', ['detach', mounted, '-quiet', '-force']);
      } catch {}
    }
    fs.rmSync(staging, { recursive: true, force: true });
    fs.rmSync(writable, { force: true });
    fs.rmSync(script, { force: true });
  }
}
