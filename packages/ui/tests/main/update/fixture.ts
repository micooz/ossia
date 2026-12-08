import type { UpdateSnapshot } from '../../../src/generated/protocol.ts';

export const found: UpdateSnapshot = {
  state: 'found',
  isDebugBuild: false,
  current: 'v0.1.0',
  source: 'ossia',
  channel: 'stable',
  latest: '0.2.0',
  error: null,
  done: null,
  total: null,
  staged: false,
  notes: {
    from: '0.1.0',
    to: '0.2.0',
    maintenanceOnly: false,
    releases: [
      {
        version: '0.2.0',
        body: [
          '<!-- lang:zh -->',
          '## 新功能',
          '- 支持新的更新流程 [说明](https://example.com/notes)',
          '- ![截图](/tmp/screenshot.png)',
          '<script>window.bad = true</script>',
          '### 安装说明',
          '- ignored',
        ].join('\n'),
      },
    ],
  },
};
