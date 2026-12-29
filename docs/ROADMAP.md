# Roadmap

## Done: desktop chat

Streaming chat, conversations, model status, themes, responsive layout.

## Done: persistence

Conversations in SQLite, rename and delete, moving chats out of the browser.

## Done: authentication

Pairing, revocation and expiry for every private route.

## Done: Linux integration

Tools with approval and an audit log, the Linux adapter, tools in chat, and the
command center.

## Next: memory

- [ ] User preferences
- [ ] Long-term memory, with a memory manager
- [ ] Search across conversations

## Then

- [ ] Settings and model selection
- [ ] Tauri 2 desktop shell: add its origin to the allowlist, and start the API
- [ ] Voice: push-to-talk with Faster-Whisper and Piper, then openWakeWord
- [ ] Windows integration, as another `Platform`
- [ ] Android companion in Kotlin, after TLS for the local network (SECURITY.md)
- [ ] Agents, browser automation, GitHub, smart home

## Known gaps

- [ ] Window control needs Hyprland
- [ ] Volume applies to the default devices, which cannot be switched
- [ ] Files can be found and organised, but not read
- [ ] A model knows tool results only within the reply that used them
- [ ] Quitting an app that lives in the tray only closes its windows
- [ ] Devices can only be listed and revoked from the command line
- [ ] Long conversations are trimmed to fit the context window without telling
      the user
- [ ] One reply at a time across all conversations
- [ ] A message that could not be sent is kept only until the page is reloaded
- [ ] The database is not encrypted, and there is no export or backup command
- [ ] Remove the import from localStorage once it is no longer needed
- [ ] Code blocks have no syntax highlighting
- [ ] Browser tests were run by hand and are not in the repository
- [ ] No CI
