# Architecture

```
React UI ──/api──▶ Vite proxy ──▶ jarvis-api ──▶ ModelProvider ──▶ Ollama
(5173)                            (127.0.0.1:3000)  (jarvis-core)   (11434)
                                      │
                                      ├──▶ Tools ──▶ Platform ──▶ Hyprland, D-Bus,
                                      │    (jarvis-agent)         PipeWire, sysfs
                                      └──▶ Store ──▶ SQLite
                                           (jarvis-memory)
```

| Path | Role |
| --- | --- |
| `crates/jarvis-core` | Domain types, the `ModelProvider` trait and `OllamaProvider` |
| `crates/jarvis-api` | HTTP: validation, access control, streaming, error mapping |
| `crates/jarvis-memory` | SQLite storage for chats, paired devices and the audit log: migrations and every query |
| `crates/jarvis-agent` | Tools with their rules, and the `Platform` trait with its Linux adapter |
| `apps/jarvis-ui` | React interface |

## API

Everything except `/health` and `/api/auth/pair` needs a paired device. See
[SECURITY.md](SECURITY.md).

| Route | Purpose |
| --- | --- |
| `GET /health` | The API process is up |
| `POST /api/auth/pair` | `{code, name, delivery}` → access for a new device |
| `POST /api/auth/unpair` | Ends the access of the device that asks |
| `GET /api/status` | Provider, model, whether it is installed and loaded, GPU share |
| `POST /api/chat` | `{message}` → `{response, model}`, one message, no history |
| `POST /api/chat/stream` | `{messages: [{role, content}]}` → reply stream, stores nothing |
| `GET /api/conversations` | `{conversations}`, most recently used first, without messages |
| `POST /api/conversations` | `{id?, title}` → the conversation. Repeating an `id` is harmless. |
| `GET /api/conversations/{id}` | The conversation and its `messages`, oldest first |
| `PATCH /api/conversations/{id}` | `{title}` → the conversation |
| `DELETE /api/conversations/{id}` | 204, and its messages go too |
| `POST /api/conversations/{id}/messages` | `{id?, reply_id?, content}` → reply stream, storing both messages |
| `POST /api/conversations/import` | A whole conversation → `{imported}` |
| `GET /api/system/{section}` | Live state of `hardware`, `apps`, `desktop`, `audio`, `network` or `services`. 503 `unavailable` if this computer lacks it. |
| `POST /api/tools/{name}` | The tool's arguments → a run, which is over or `pending` |
| `GET /api/tools/runs` | `{access, runs}`, the last 100, newest first |
| `POST /api/tools/runs/{id}` | `{approve}` → the run, once it is over |

`GET /api/conversations/{id}` also has `tool_runs`, tied to replies by
`message_id`.

A reply stream is newline-delimited JSON. Its lines are `{"type":"thinking","text"}`, `{"type":"content","text"}`,
`{"type":"tool","run"}`, which is sent again when the run gets further, and
finally either `{"type":"done","reason","output_tokens","tokens_per_second"}` or
`{"type":"error","code","message"}`. A stream that ends without one of those two
was interrupted, and clients must treat it as a failure.

Other errors are `{"error":{"code","message"}}` with a 4xx or 5xx status.

## Tools

```
model or button → Call::parse → authorize → examine → approval → execute → result
                  types, limits  JARVIS_TOOLS exists?   if needed  timeout   audit log
```

`call.rs` defines every tool as a Rust type, its JSON schema and its risk.
`tools.rs` is the only caller of `Platform::act`, for the model and for the
interface alike. In a chat, `replies.rs` runs what the model asks for, gives it
the results and lets it continue, for at most 6 rounds and 12 calls.

To add a tool: a variant in `call.rs` and an entry in `TOOLS`, its risk, a
summary in `tools.rs`, and the adapter's part. A test compares schemas and types.

To add a system: implement `Platform`. Methods that are left out report
themselves as unavailable. Nothing outside `linux/` knows about Linux.

| Linux feature | Interface |
| --- | --- |
| CPU, memory, disks, temperatures, AMD GPU | procfs and sysfs |
| NVIDIA GPU | `nvidia-smi`, as the driver has nothing in sysfs |
| Battery, network, services, notifications | D-Bus: UPower, NetworkManager, systemd, Notifications |
| Windows, workspaces, monitors | Hyprland's socket, in Lua or the older syntax |
| Volume and mute | `wpctl` |
| Apps | Desktop entries, started as transient systemd units |
| Trash | `gio trash` |

## Decisions

**Nothing polls in the background.** The interface asks while it is visible, and
readings are shared between clients. A GPU that sleeps is not woken up, and an
idle one is asked every 15 seconds at most, so that it can fall asleep.

**Tool results stay on this computer.** Tools are only offered to a provider
that `is_local()`. That includes Ollama on another machine, which gets none.

**The audit log is written before the action.** If that fails, nothing is done.

**Providers sit behind a trait.** The API never mentions Ollama, so another
provider is one new implementation. `is_local()` lets the interface say when
prompts leave the machine. Cloud providers must be opt-in.

**Dropping a stream cancels generation.** Pressing Stop closes the request,
which drops the stream, which closes the connection to Ollama. There is no
separate cancel call to lose.

**Reasoning is always on.** The current `qwen3:4b` is a thinking-only build.
With `think: false`, Ollama puts the reasoning into the answer. It is therefore
streamed separately, collapsed in the interface, and never sent back as history.

**8192-token context.** Ollama's default of 4096 can be used up by reasoning
alone. Qwen3 4B still runs fully on an 8 GB GPU at this size.

**No CORS.** The browser only talks to its own origin, which proxies to the API.
The API also rejects unknown `Host` headers (DNS rebinding) and unknown `Origin`
headers (other websites). Requests that pass must still come from a paired
device.

**The proxy passes on disconnections.** Vite's default leaves the browser
waiting forever if the API dies mid-reply. `vite.config.ts` handles it.

**Model output is untrusted.** Raw HTML is not rendered. Images become links,
because loading one would contact a server the model chose.

**The server stores messages, not the client.** The user's message is committed
before the response starts, and the reply before the `done` line is sent. The
reply is generated in its own task, so when the connection drops it still saves
what it has. It also saves every second, which is the most a crash can lose.

**Clients choose message IDs.** Sending the latest user message again replaces
its reply. Retrying, resending after a lost response, and "Try again" are thus
the same request, and none of them can create duplicates.

**`position` orders messages,** because timestamps can tie or go backwards.

**`streaming` in the database is not proof of a running reply.** After a crash it
is left behind. The API knows which replies are running and reports the others
as stopped.

**Migrations are embedded** from `crates/jarvis-memory/migrations` and run at
startup. SQLx refuses to start if one that has been applied was later edited, so
always add a new file. A database that cannot be opened stops the API with an
explanation and is never replaced.

**Tabs stay in step** by telling each other to reload the list through a
`BroadcastChannel`. A reply running in another tab is polled.
