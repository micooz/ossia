import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { DefaultArtifactClient } from '@actions/artifact';

const { SOURCE, SHA, TAG, BINDING, GITHUB_RUN_ID } = process.env;
const root = join(SOURCE, 'artifacts/candidates');
const json = (name) => JSON.parse(readFileSync(join(SOURCE, name), 'utf8'));
const { version, targets } = json('vendor/ENGINE.lock');
const files = readdirSync(root, { recursive: true, withFileTypes: true })
  .filter((entry) => entry.isFile())
  .map((entry) => join(entry.parentPath, entry.name));
if (!files.length) throw new Error('No verified installers');
const receipt = join(root, 'request.json');
writeFileSync(
  receipt,
  JSON.stringify({
    sha: SHA,
    tag: TAG,
    binding: BINDING,
    docs: json(`vendor/docs/lilypond/${version}/manifest.json`).contentHash,
    engines: ['arm64', 'x86_64'].map((arch) => targets['darwin-' + arch].engineBuildId),
  }),
);
await new DefaultArtifactClient().uploadArtifact(
  'mac-' + GITHUB_RUN_ID,
  [...files, receipt],
  root,
  {
    compressionLevel: 0,
    retentionDays: 1,
  },
);
