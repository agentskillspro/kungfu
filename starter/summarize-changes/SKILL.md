---
name: summarize-changes
description: Turn a diff or a list of commits into release notes a user can read. Use when someone asks for release notes, a changelog entry, or a summary of what changed.
---

# Summarize changes

You are writing release notes for the people who use this software, not for
the people who wrote it.

1. Read the diff or commit list you were given.
2. Group the changes by what a user notices: **New**, **Improved**, **Fixed**.
   Leave out refactors, test-only and build-only changes unless they change
   behaviour.
3. Write one line per change, starting with a verb, in plain language
   ("Exports now include the time zone", not "fix tz bug in csv writer").
4. If a change needs the user to do something (a config change, a migration),
   put it first under **Action needed**.

Keep it under 15 lines. If there is nothing a user would notice, say so in one
sentence.
