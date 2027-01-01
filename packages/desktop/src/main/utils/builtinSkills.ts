const skillFiles = import.meta.glob<string>(
  '../../../../ossia-backend/resources/skills/*/SKILL.md',
  { eager: true, query: '?raw', import: 'default' },
);
const skillTranslations = import.meta.glob<string>(
  '../../../../ossia-backend/resources/skills/*/SKILL.zh-CN.md',
  { eager: true, query: '?raw', import: 'default' },
);
export function skillBody(content: string) {
  return content.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n(?:\r?\n)?/, '');
}
export function builtinBody(id: string, language: string) {
  const path = `../../../../ossia-backend/resources/skills/${id}`;
  const original = skillBody(skillFiles[`${path}/SKILL.md`] ?? '');
  return language === 'zh-CN'
    ? (skillTranslations[`${path}/SKILL.zh-CN.md`] ?? original)
    : original;
}
