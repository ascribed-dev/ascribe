---
title: Install Quill
---

Install {product} from the installer on the download page now.

![The installer's first window, with the Install button at the bottom](installer.png) Open the installer and choose Install.

Read [the release notes for this version and every earlier one](notes.md) before you upgrade.

- Choose a folder for Quill, then wait for the installer to finish copying.

  When it's done, the installer opens Quill and asks you to sign in with your account.

> Quill keeps your settings in a file in your home folder, so a new version keeps them.

| Step | What happens when you choose Install in the installer's first window |
|---|---|
| 1 | The installer copies Quill into the folder you chose and opens it. |

```sh
quill install --folder ~/Applications --sign-in --check-for-updates --quiet
```

@note:
Quill checks for a new version each time it starts, and tells you when one is out.
@end
