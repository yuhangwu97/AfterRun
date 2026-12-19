# Security and recovery

AfterRun runs with the current user's permissions. It never needs root or a privileged helper. Do not grant broader access just to make a warning disappear. A skipped file or a partial inventory is preferable to acting on an unknown path.

## What the application trusts

- The desktop ships bundled local assets. The webview has event and window-drag permissions. It has no generic filesystem, shell or remote-content plugin. The backend accepts scan and item identifiers for moves, validates each stored candidate against the current built-in roots, then checks ownership, links, file identity, modification time and observable usage.
- A directory name, YAML entry, file age, or amount of storage used never grants cleanup authority by itself. Per-tool logs have compiled path restrictions. Only task folders created through the registry and explicitly finished may become eligible.
- System usage checks are limited to processes the OS permits AfterRun to observe. A file can change after a check. Keep live work and important data outside scratch folders. Age and name filtering cannot identify all valuable files.
- The scanner reads file metadata. The process view uses executable identity and parentage without collecting command-line arguments. Labels are estimates. A termination request needs a current ticket and a matching audit identity. It sends SIGTERM to one eligible helper. If the system cannot prove identity, no signal is sent.
- A malicious program with write access as the same user can already change that user's files and preferences. The private SQLite stores are not an encrypted vault. Use disk encryption and normal account separation where needed.

## Recovery

Stop automatic moves before investigating a problem. Do not empty Trash, delete the journal, or remove the original parent directory. In **History → Files**, note the batch, exact item and any error. A batch can include moved, skipped and interrupted items.

Restore uses exclusive, same-volume moves. If another file now exists at the destination, first preserve it elsewhere. Recreate any missing original directory only after confirming its correct path and ownership. Use AfterRun's Restore action to retry. If macOS denies access, use the recorded Trash name to locate the exact item in Finder. Because recovery operations use private staging names, Finder's Put Back action may point at the staging directory. Prefer the in-app action. Emptying Trash or modifying an item may make recovery impossible.

If a crash occurs during a move, the application can recognize matching items still in its private staging directory or Trash. Open History and recover the batch before attempting a new cleanup.

## Reporting

Please use a private security report on GitHub when available. Otherwise ask the maintainer for a private contact channel without publishing exploit details. Share only a minimal description and version information. Do not attach real histories, passwords, raw process listings, database files or credentials.
