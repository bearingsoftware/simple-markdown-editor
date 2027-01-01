# Privacy policy

Last updated: 1 January 2027

This policy covers Simple Markdown Editor for Windows, published by Bearing Software. It applies to
every released version, installed or portable. Where an older version differs, the policy says so.

## In short

- The editor does not send your documents, file names, settings or any usage data to Bearing Software
  or anyone else. It has no account, advertising, analytics, crash reporting of its own or automatic
  updates.
- It keeps some information on your own PC so that it can reopen your files and bring back unsaved
  work. That includes **a full copy of documents with unsaved changes**.
- Uninstalling the editor does not delete that information. You can delete it yourself at any time, as
  described [below](#how-to-delete-it).

## What is stored on your PC

In `%LOCALAPPDATA%\SimpleMarkdownEditor`:

| File | What it holds |
| --- | --- |
| `session.json` | The full path of each file open in a tab, the cursor position in each, which tab was active, the window's size and position, and whether the editor closed normally. It does not hold document text. |
| `recovery` folder | The full text of every document with unsaved changes, including documents never saved to a file, with the file's path, size and modified time if it has one. |
| `recent.json` | The full paths of up to 10 recently opened files. |
| `mdedit.log`, `mdedit.log.old` | Times, the editor's version, errors and crash details. These can include file names and paths, and image addresses written in a document. The log is not meant to hold document text, but the details of a crash could include a fragment of it. |

In `%APPDATA%\SimpleMarkdownEditor`:

| File | What it holds |
| --- | --- |
| `config.json` | Your settings: line numbers, which bars are shown, theme, zoom and the width of the file pane. |

While saving, the editor writes a temporary file beside your document, named after it and ending in
`.mdedit-tmp`, and then puts it in the document's place. It uses temporary files in the two folders
above in the same way. They are normally gone at once, but a crash or a failed save can leave one
behind, and it can hold the document's text.

The installer, or running the editor with `--register`, adds entries to your user account's part of the
Windows registry so that Windows can open Markdown files with the editor. They hold the program's
location and no information about your documents.

## How long it is kept

- **Unsaved text** in a tab is stored shortly after you stop typing, and when you close the window.
  Closing the editor does not ask you to save, because the stored text normally comes back next time.
  The copy is removed when you save the document, undo back to the saved version, or close its tab.
  There is no time limit, so text you never save or close stays stored.
- **Some copies can outlast that.** Unsaved changes to a file opened through a network path, such as
  `\\server\...` or `\\wsl.localhost\...`, are stored but not brought back, and any copy
  that cannot be restored stays until you delete it. In versions before 0.7.0, a copy could also remain
  after restored work was saved or closed.
- **Text typed when no file or tab is open** is not stored, and is lost when the editor closes.
- **The session file** is rewritten when the editor starts and closes. If you close every tab before
  closing the editor, it is not rewritten, and the previous list stays.
- **The recent files list** keeps up to 10 entries. The oldest goes when a new one needs its place.
  Closing a tab does not remove its entry, and the entry for a deleted file can stay until you try to
  open it, or restart the editor and open another file.
- **The log** starts again at the next launch after it reaches about 1 MB, and one old copy is kept.
- **Settings** are kept until you change or delete them.

There is currently no setting that turns off session restore, recovery, recent files or the log.

## What is sent or shared

The editor sends nothing over the internet. It does not download images that a document links to, and
it does not open links.

Some things you do can pass information on through Windows:

- Opening or saving a file on a network share or in a synced folder uses the network, because that is
  where the file is. The same applies to a document that shows a picture from a mapped network drive.
- Text you copy or cut goes to the Windows clipboard. If you use clipboard history or sync, Windows may
  keep or sync it.
- Windows may add files you open to its own lists of recent files.
- If the editor crashes, Windows may create its own crash report, which can include document text. Your
  Windows settings decide whether it is sent to Microsoft.
- If you back up or sync your user profile, the folders above may be included.

If you choose to report a problem, for example on GitHub, you decide what to include. Check the log for
file paths before you attach it. Downloading the editor from GitHub or through another service is covered
by that service's own privacy policy.

## How it is protected

The files are ordinary files in your Windows user profile, and Windows' own permissions control who can
read them. The editor does not encrypt them or add protection of its own, so anyone who can use your
Windows account, any program running under it, and any administrator of the PC can read them, unsaved
text included. If you edit sensitive documents, we recommend turning on device encryption or BitLocker.

## How to delete it

1. Close the editor. First save anything you want to keep, because **this deletes unsaved work**.
2. Delete the folders `%LOCALAPPDATA%\SimpleMarkdownEditor` and `%APPDATA%\SimpleMarkdownEditor`. You can
   paste each path into the address bar of File Explorer to find it.
3. If a save failed, or the editor crashed while saving, look beside your documents for files
   ending in `.mdedit-tmp` and delete those too.

Uninstalling removes the program, its shortcuts and its registration with Windows, but leaves these two
folders. The portable version uses the same two folders, so deleting the program does not delete them
either.

## Changes and questions

Changes to this policy are made on this page, and its
[history](https://github.com/bearingsoftware/simple-markdown-editor/commits/main/docs/privacy-policy.md)
shows each one. For questions, open an issue on
[GitHub](https://github.com/bearingsoftware/simple-markdown-editor/issues). Issues are public, so please
don't include anything private.
