# Security

Please report a vulnerability privately rather than in a public issue: through
[a private advisory](https://github.com/hexmoss-dev/frame/security/advisories/new) on
GitHub, or by mail to sachesi <xsachesi@pm.me>. Say what you found, how to reproduce it,
and which version you ran; a fix is worked out with you before anything is published.

Only the latest release gets fixes.

## What counts

Frame opens pictures that anyone may have created and edits orientation metadata in place
when you rotate or flip a file. The parts where a mistake matters most:

- Picture decoding, which runs inside the sandboxed `meridian-picture-loader` helper. A
  crafted image that escapes that helper, crashes Frame itself, or causes unbounded memory
  use outside the helper is a vulnerability.
- Orientation writes and file actions, which must modify or trash only the picture the
  user chose, preserve symlinks without clobbering unrelated targets, and leave the
  original file intact if writing fails.
- External actions such as Open With and Set as Wallpaper, which must not pass crafted
  filenames in a way that executes unintended commands.

A picture that renders with wrong colors or orientation is a bug; please file it as an
ordinary issue.
