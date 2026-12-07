# Managing skills

Only change skills when the user requests it. To update or delete, read the skill
first and use its `contentHash` as `expectedContentHash`; if it changes, read the
skill again before deciding what to do. Deletion removes the entire managed
directory, including attached files. These tools edit SKILL.md but do not manage
auxiliary files or external skill directories.
