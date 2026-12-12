import { mockManagement } from './management.ts';

export async function openSkills(page: import('@playwright/test').Page, reorder = false) {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate((reorderGroups) => {
    const internals = (
      window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
      }
    ).__TAURI_INTERNALS__;
    const original = internals.invoke;
    const titles: Record<string, { 'zh-CN': string; 'en-US': string }> = {
      'create-score': { 'zh-CN': '查找公开乐谱', 'en-US': 'Find publicly available scores' },
      'import-musicxml': { 'zh-CN': '导入 MusicXML 文件', 'en-US': 'Import a MusicXML file' },
      'import-midi': { 'zh-CN': '导入 MIDI 文件', 'en-US': 'Import a MIDI file' },
      'transcribe-audio': { 'zh-CN': '音频转谱', 'en-US': 'Transcribe audio' },
      'transcribe-video': { 'zh-CN': '从演奏视频扒谱', 'en-US': 'Transcribe a performance video' },
    };
    const existingScores: Record<string, string> = {
      'read-passage': 'read-passage',
      'analyze-key-transpose': 'analyze-key-transpose',
      'analyze-harmony': 'analyze-harmony',
      'arrange-four-hands': 'analyze-key',
      'arrange-guitar': 'arrange-guitar',
      'arrange-jianpu': 'arrange-jianpu',
      'compose-melody': 'export-musicxml',
      'make-score-handout': 'read-passage',
      'export-pdf': 'export-musicxml',
      'export-svg': 'export-musicxml',
    };
    const attachments: Record<string, string> = {
      'import-image': '校园晨曲-倾斜照片.jpg',
      'import-pdf': 'input.pdf',
      'import-musicxml': '校园晨曲-带歌词.musicxml',
      'import-midi': '黄昏练习-合奏.mid',
      'transcribe-audio': 'The Farewell.wav',
      'transcribe-video': 'Silksong-Sea-of-Sorrow-Piano-720p.mp4',
    };
    const attachmentPreviews: Record<string, string[]> = {
      'import-pdf': ['import-pdf/assets/source-pdf-1.webp'],
      'transcribe-video': ['transcribe-video/assets/frame.webp'],
    };
    const groups = [
      {
        category: 'create',
        skills: ['create-score', 'import-image', 'import-pdf', 'import-musicxml', 'import-midi'],
      },
      { category: 'transcribe', skills: ['transcribe-audio', 'transcribe-video'] },
      { category: 'learn', skills: ['read-passage', 'analyze-key-transpose', 'analyze-harmony'] },
      { category: 'arrange', skills: ['arrange-four-hands', 'arrange-guitar'] },
      { category: 'convert', skills: ['arrange-jianpu'] },
      { category: 'compose', skills: ['compose-melody', 'compose-piano'] },
      { category: 'teach', skills: ['make-score-handout'] },
      { category: 'export', skills: ['export-pdf', 'export-svg'] },
    ].map((group) => ({
      category: group.category,
      skills: group.skills.map((id) => ({
        id,
        title: titles[id] ?? { 'zh-CN': id, 'en-US': id },
        description: { 'zh-CN': '技能描述', 'en-US': 'Skill description' },
        turns: [
          {
            prompt: {
              'zh-CN': id === 'create-score' ? '创建乐谱：《羊儿可以安静地吃草》，BWV 208。' : id,
              'en-US': id,
            },
            reply: { 'zh-CN': '已创建乐谱并检查谱面。', 'en-US': 'Score created.' },
            promptImage: id === 'import-image' ? 'import-image/assets/photo.webp' : null,
            scoreImage:
              id === 'read-passage' || id === 'make-score-handout' || id.startsWith('export-')
                ? null
                : `${id}/assets/${id === 'analyze-harmony' ? 'first.webp' : 'result.webp'}`,
            scoreTitle:
              id === 'read-passage' || id === 'make-score-handout' || id.startsWith('export-')
                ? null
                : '示例乐谱',
            image: id === 'make-score-handout' ? 'make-score-handout/assets/crop.webp' : null,
            files:
              id === 'export-pdf'
                ? ['校园晨曲-第二页.pdf']
                : id === 'export-svg'
                  ? ['校园晨曲-示例原稿-第一页.svg']
                  : [],
            filePreviews:
              id === 'export-pdf'
                ? [
                    {
                      name: '校园晨曲-第二页.pdf',
                      pages: ['export-pdf/assets/page-two-pdf-1.webp'],
                    },
                  ]
                : [],
          },
          {
            prompt: { 'zh-CN': '请再检查一下。', 'en-US': 'Please check again.' },
            reply: { 'zh-CN': '确认是 K.1a；第 5 小节改为 2/4。', 'en-US': 'Checked.' },
            promptImage:
              id === 'import-image' ? 'jianpu-to-staff/assets/handwritten-input.webp' : null,
            scoreImage: id === 'analyze-harmony' ? 'analyze-harmony/assets/result.webp' : null,
            scoreTitle: id === 'analyze-harmony' ? '示例乐谱' : null,
            image:
              id === 'make-score-handout' ? 'make-score-handout/assets/vector-render.webp' : null,
            files: id === 'export-pdf' ? ['校园晨曲-完整乐谱.pdf'] : [],
            filePreviews:
              id === 'export-pdf'
                ? [
                    {
                      name: '校园晨曲-完整乐谱.pdf',
                      pages: [
                        'export-pdf/assets/full-pdf-1.webp',
                        'export-pdf/assets/full-pdf-2.webp',
                      ],
                    },
                  ]
                : [],
          },
        ],
        attachment: attachments[id] ?? null,
        attachmentPreview: attachmentPreviews[id] ?? [],
        initialScore: existingScores[id]
          ? `${existingScores[id]}/assets/${id === 'analyze-harmony' ? 'input.webp' : 'result.webp'}`
          : null,
      })),
    }));
    if (reorderGroups) {
      groups.reverse();
      for (const group of groups) group.skills.reverse();
    }
    const state: {
      added: string[];
      builtin: {
        name: string;
        title: string | null;
        description: string;
        defaultDescription: string | null;
        content: string;
        enabled: boolean;
      }[];
      custom: {
        name: string;
        title: string | null;
        description: string;
        defaultDescription: string | null;
        content: string;
        enabled: boolean;
      }[];
      groups: typeof groups;
    } = {
      added: [],
      builtin: [],
      custom: [],
      groups,
    };
    internals.invoke = async (command, args) => {
      if (command === 'management_skills_state') return structuredClone(state);
      if (command === 'management_skills_change') {
        const change = (
          args as {
            change: {
              action: string;
              name?: string;
              title?: string | null;
              description?: string;
              body?: string;
              enabled?: boolean;
            };
          }
        ).change;
        if (change.action === 'add') {
          state.added.push(change.name!);
          state.builtin.push({
            name: change.name!,
            title: null,
            description: 'Built-in description',
            defaultDescription: 'Built-in description',
            content: `---\nname: ${change.name!}\ndescription: Built-in description\n---\n\nBuilt-in instructions`,
            enabled: true,
          });
        }
        if (change.action === 'remove') {
          state.added = state.added.filter((name) => name !== change.name);
          state.builtin = state.builtin.filter((skill) => skill.name !== change.name);
        }
        if (change.action === 'create-managed') {
          if (change.title === 'bad') throw new Error('Storage failure');
          state.custom.push({
            name: 'custom-123',
            title: change.title!,
            description: change.description!,
            defaultDescription: null,
            content: `---\nname: custom-123\n---\n\n${change.body!}`,
            enabled: true,
          });
        }
        if (change.action === 'update-managed') {
          const skill = [...state.custom, ...state.builtin].find(
            (item) => item.name === change.name,
          )!;
          skill.content = `---\nname: ${skill.name}\n---\n\n${change.body!}`;
          skill.description = change.description!;
          skill.title = change.title ?? skill.title;
        }
        if (change.action === 'set-enabled')
          [...state.custom, ...state.builtin].find((skill) => skill.name === change.name)!.enabled =
            !!change.enabled;
        if (change.action === 'delete')
          state.custom = state.custom.filter((skill) => skill.name !== change.name);
        return structuredClone(state);
      }
      return original(command, args);
    };
  }, reorder);
  await page.getByRole('button', { name: '技能', exact: true }).click();
}
